use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, FontdbResolver, fontdb};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::config::services::ShareImages;
use crate::models::behaviours::{Content, HasPublishing, HasSeo, HasTranslations, strip_tags};
use crate::models::{Page, Record, RecordType};
use crate::services::breadcrumbs::Crumbable;
use crate::services::image_service;
use crate::services::site_settings::SiteSettings;

pub const WIDTH: u32 = 1200;
pub const HEIGHT: u32 = 630;
const PADDING: f32 = 72.0;
const ACCENT_HEIGHT: f32 = 10.0;
const FOOT_SIZE: f32 = 28.0;
const TITLE_LIMIT: usize = 110;
const RENDERER: &str = "resvg-1";
const SANS_SERIF_FAMILIES: [&str; 8] = [
    "Inter",
    "Helvetica Neue",
    "Helvetica",
    "Arial",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Ubuntu",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    pub title: String,
    pub title_size: u32,
    pub brand: String,
    pub background: String,
    pub foreground: String,
    pub accent: String,
    pub font: String,
}

struct Fonts {
    resolver: FontdbResolver,
    available: bool,
}

static FONTS: LazyLock<Fonts> = LazyLock::new(|| {
    let mut database = fontdb::Database::new();
    database.load_system_fonts();

    let families: Vec<String> = database
        .faces()
        .flat_map(|face| face.families.iter().map(|(family, _)| family.clone()))
        .collect();
    let sans_serif = SANS_SERIF_FAMILIES
        .iter()
        .find(|wanted| families.iter().any(|family| family == *wanted))
        .map(|family| (*family).to_owned())
        .or_else(|| families.first().cloned());
    if let Some(family) = sans_serif {
        database.set_sans_serif_family(family);
    }

    let available = !database.is_empty();
    let database = Arc::new(database);

    Fonts {
        resolver: FontdbResolver::new(move || database),
        available,
    }
});

pub fn enabled() -> bool {
    laravel::config().section::<ShareImages>().enabled.unwrap_or(true)
}

pub fn card(title: &str, settings: &SiteSettings) -> Card {
    let font = settings.font_for("heading").stack;

    Card {
        title: limit(title, TITLE_LIMIT),
        title_size: if title.chars().count() > 60 { 64 } else { 84 },
        brand: settings.brand_name(),
        background: color(settings, "body_bg", "#ffffff"),
        foreground: color(settings, "body_text", "#18181b"),
        accent: color(settings, "accent", "#18181b"),
        font: if font.is_empty() {
            "system-ui, sans-serif".to_owned()
        } else {
            font
        },
    }
}

fn color(settings: &SiteSettings, slot: &str, fallback: &str) -> String {
    settings
        .color(slot)
        .filter(|hex| is_hex_color(hex))
        .unwrap_or_else(|| fallback.to_owned())
}

fn is_hex_color(value: &str) -> bool {
    value
        .strip_prefix('#')
        .is_some_and(|hex| (3..=8).contains(&hex.len()) && hex.chars().all(|character| character.is_ascii_hexdigit()))
}

fn limit(text: &str, characters: usize) -> String {
    if text.chars().count() <= characters {
        return text.to_owned();
    }

    let cut: String = text.chars().take(characters).collect();

    format!("{}...", cut.trim_end())
}

pub fn render(card: &Card) -> Option<Vec<u8>> {
    let fonts = &*FONTS;
    if !fonts.available {
        return None;
    }

    let size = card.title_size as f32;
    let line_height = size * 1.1;
    let lines = wrap(&card.title, size, &card.font, WIDTH as f32 - PADDING * 2.0);
    let foot_height = FOOT_SIZE * 1.2;
    let title_height = line_height * lines.len() as f32;
    let free = HEIGHT as f32 - PADDING * 2.0 - ACCENT_HEIGHT - title_height - foot_height;
    let title_top = PADDING + ACCENT_HEIGHT + (free / 2.0).max(0.0);
    let foot_top = HEIGHT as f32 - PADDING - foot_height;
    let font = escape(&card.font);

    let mut title = String::new();
    for (index, line) in lines.iter().enumerate() {
        let baseline = baseline(title_top + line_height * index as f32, line_height, size);
        title.push_str(&format!(
            r#"<text x="{PADDING}" y="{baseline:.1}" font-size="{size}" font-weight="700" letter-spacing="{spacing:.2}" font-family="{font}" fill="{color}">{text}</text>"#,
            spacing = -0.02 * size,
            color = card.foreground,
            text = escape(line),
        ));
    }

    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}"><rect width="{WIDTH}" height="{HEIGHT}" fill="{background}"/><rect x="{PADDING}" y="{PADDING}" width="96" height="{ACCENT_HEIGHT}" rx="5" fill="{accent}"/>{title}<text x="{PADDING}" y="{foot:.1}" font-size="{FOOT_SIZE}" font-weight="600" font-family="{font}" fill="{color}" fill-opacity="0.75">{brand}</text></svg>"#,
        background = card.background,
        accent = card.accent,
        foot = baseline(foot_top, foot_height, FOOT_SIZE),
        color = card.foreground,
        brand = escape(&card.brand),
    );

    let tree = parse(&svg)?;
    let mut pixmap = Pixmap::new(WIDTH, HEIGHT)?;
    resvg::render(&tree, Transform::default(), &mut pixmap.as_mut());

    pixmap.encode_png().ok()
}

fn baseline(top: f32, line_height: f32, size: f32) -> f32 {
    top + line_height / 2.0 + size * 0.35
}

fn parse(svg: &str) -> Option<usvg::Tree> {
    let resolvers = usvg::Resolvers {
        font: &FONTS.resolver,
        ..usvg::Resolvers::default()
    };

    usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers).ok()
}

fn width(text: &str, size: f32, font: &str) -> f32 {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="4000" height="400"><text x="0" y="300" font-size="{size}" font-weight="700" letter-spacing="{spacing:.2}" font-family="{font}">{text}</text></svg>"#,
        spacing = -0.02 * size,
        font = escape(font),
        text = escape(text),
    );

    parse(&svg)
        .and_then(|tree| tree.root().abs_bounding_box().map(|bounds| bounds.right()))
        .unwrap_or_default()
}

pub fn wrap(title: &str, size: f32, font: &str, max_width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();

    for word in title.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if width(&candidate, size, font) <= max_width {
            current = candidate;
            continue;
        }

        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }

        for character in word.chars() {
            let candidate = format!("{current}{character}");
            if !current.is_empty() && width(&candidate, size, font) > max_width {
                lines.push(std::mem::take(&mut current));
                current.push(character);
            } else {
                current = candidate;
            }
        }
    }

    if !current.is_empty() {
        lines.push(current);
    }

    lines
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn identity(content: Crumbable<'_>) -> (&'static str, i64) {
    match content {
        Crumbable::Page(page) => ("page", page.key()),
        Crumbable::Record(record) => ("record", record.key()),
    }
}

pub fn root() -> PathBuf {
    laravel::config()
        .section::<ShareImages>()
        .path
        .clone()
        .filter(|path| !path.is_empty())
        .map_or_else(|| laravel::config().app.storage_path("app/og"), PathBuf::from)
}

pub fn directory(kind: &str, id: i64) -> PathBuf {
    root().join(format!("{kind}-{id}"))
}

async fn title(content: Crumbable<'_>, locale: &str) -> laravel::Result<String> {
    let title = match content {
        Crumbable::Page(page) => title_of(page, locale).await?,
        Crumbable::Record(record) => title_of(record, locale).await?,
    };

    Ok(strip_tags(&title).trim().to_owned())
}

async fn title_of<T: HasTranslations>(content: &T, locale: &str) -> laravel::Result<String> {
    let translated = content
        .translations_for("title")
        .await?
        .remove(locale)
        .unwrap_or_default();

    if translated.trim().is_empty() {
        content.translation("title").await
    } else {
        Ok(translated)
    }
}

async fn fingerprinted_card(content: Crumbable<'_>, locale: &str) -> laravel::Result<Option<(Card, String)>> {
    let title = title(content, locale).await?;
    if title.is_empty() {
        return Ok(None);
    }

    let card = card(&title, &SiteSettings::current().await?);
    let digest = Sha256::new()
        .chain_update(RENDERER)
        .chain_update(serde_json::to_vec(&card).unwrap_or_default())
        .finalize();
    let fingerprint = hex::encode(digest)[..16].to_owned();

    Ok(Some((card, fingerprint)))
}

fn file_for(kind: &str, id: i64, locale: &str, fingerprint: &str) -> PathBuf {
    directory(kind, id).join(format!("{locale}-{fingerprint}.png"))
}

fn locale_files(kind: &str, id: i64, locale: &str) -> Vec<PathBuf> {
    let prefix = format!("{locale}-");

    std::fs::read_dir(directory(kind, id))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".png"))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub async fn generate(content: Crumbable<'_>, locale: &str) -> laravel::Result<bool> {
    let Some((card, fingerprint)) = fingerprinted_card(content, locale).await? else {
        return Ok(false);
    };
    let (kind, id) = identity(content);
    let file = file_for(kind, id, locale, &fingerprint);
    if file.is_file() {
        return Ok(true);
    }

    let _slot = image_service::IMAGE_WORK.acquire().await;
    let Some(png) = tokio::task::spawn_blocking(move || render(&card))
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?
    else {
        return Ok(false);
    };

    tokio::fs::create_dir_all(directory(kind, id)).await?;
    for stale in locale_files(kind, id, locale) {
        tokio::fs::remove_file(stale).await.ok();
    }
    let partial = file.with_extension(format!("{}.tmp", laravel::str::uuid()));
    tokio::fs::write(&partial, png).await?;
    tokio::fs::rename(&partial, &file).await?;

    Ok(true)
}

pub async fn file(content: Crumbable<'_>, locale: &str) -> laravel::Result<Option<PathBuf>> {
    let (kind, id) = identity(content);

    if let Some((_, fingerprint)) = fingerprinted_card(content, locale).await? {
        let current = file_for(kind, id, locale, &fingerprint);
        if current.is_file() {
            return Ok(Some(current));
        }
    }

    Ok(locale_files(kind, id, locale)
        .into_iter()
        .max_by_key(|path| path.metadata().and_then(|metadata| metadata.modified()).ok()))
}

pub async fn url(content: Crumbable<'_>, locale: &str) -> laravel::Result<Option<String>> {
    let Some(file) = file(content, locale).await? else {
        return Ok(None);
    };
    let (kind, id) = identity(content);
    let version = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.rsplit('-').next())
        .unwrap_or_default()
        .to_owned();

    Ok(Some(format!("/og/{kind}/{id}/{locale}.png?v={version}")))
}

pub fn forget(kind: &str, id: i64) {
    std::fs::remove_dir_all(directory(kind, id)).ok();
}

pub async fn is_shareable(content: Crumbable<'_>, locale: &str) -> laravel::Result<bool> {
    Ok(match content {
        Crumbable::Page(page) => page.is_live_in_locale(Some(locale)).await? && !page.is_members_only(),
        Crumbable::Record(record) => {
            record.is_live_in_locale(Some(locale)).await?
                && !record.is_members_only()
                && RecordType::find(record.record_type_id)
                    .await?
                    .is_some_and(|record_type| record_type.has_detail_page)
        }
    })
}

pub async fn generate_all(kind: &str, id: i64) -> laravel::Result<usize> {
    let mut made = 0;

    match kind {
        "page" => {
            if let Some(page) = Page::find(id).await? {
                for locale in page.published_locales() {
                    made += usize::from(generate(Crumbable::Page(&page), &locale).await?);
                }
            }
        }
        _ => {
            if let Some(record) = Record::find(id).await? {
                for locale in record.published_locales() {
                    made += usize::from(generate(Crumbable::Record(&record), &locale).await?);
                }
            }
        }
    }

    Ok(made)
}
