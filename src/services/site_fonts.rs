use std::path::PathBuf;

use laravel::http::client;
use laravel::time::ToSpan;
use sha2::{Digest, Sha256};

use crate::config::services::SiteFonts;
use crate::jobs::FetchSiteFonts;
use crate::services::site_settings::SiteSettings;
use crate::services::theme_css;
use crate::services::{font_metrics, page_cache};
use crate::theme;

pub const MAX_FILES: usize = 30;
const MAX_FILE_BYTES: usize = 1024 * 1024;
const FILE_HOST: &str = "https://fonts.gstatic.com/";
const RULES_FILE: &str = "faces.css";
const FALLBACK_FILE: &str = "fallback.css";
const PLAIN_AGENT: &str = "Mozilla/5.0";
const BROWSER: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";

#[derive(Debug, thiserror::Error)]
pub enum FontError {
    #[error("Google Fonts has no font with this name.")]
    Unknown,
    #[error("Google Fonts could not be reached.")]
    Unreachable,
    #[error("Google Fonts sent an answer that could not be read.")]
    Unreadable,
    #[error("It is split into {0} files, so it keeps loading from Google.")]
    TooManyFiles(usize),
    #[error("The files could not be stored: {0}")]
    Storage(#[from] std::io::Error),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFace {
    pub style: String,
    pub weights: (u16, u16),
    pub source: String,
    pub range: Option<String>,
}

#[derive(Debug, Default)]
pub struct Refreshed {
    pub added: Vec<String>,
    pub matched: Vec<String>,
    pub failed: Vec<(String, FontError)>,
    pub removed: usize,
}

pub fn enabled() -> bool {
    laravel::config().section::<SiteFonts>().enabled.unwrap_or(true)
}

pub fn root() -> PathBuf {
    laravel::config()
        .section::<SiteFonts>()
        .path
        .clone()
        .filter(|path| !path.is_empty())
        .map_or_else(|| laravel::config().app.storage_path("app/fonts"), PathBuf::from)
}

fn folder_name(family: &str) -> Option<String> {
    let valid = !family.is_empty()
        && family
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == ' ');

    valid.then(|| family.to_ascii_lowercase().replace(' ', "-"))
}

fn stored_rules(family: &str, file: &str) -> Option<String> {
    if !enabled() {
        return None;
    }

    std::fs::read_to_string(root().join(folder_name(family)?).join(file)).ok()
}

pub fn local_rules(family: &str) -> Option<String> {
    stored_rules(family, RULES_FILE)
}

pub fn fallback_rules(family: &str) -> Option<String> {
    stored_rules(family, FALLBACK_FILE)
}

pub fn file(folder: &str, name: &str) -> Option<PathBuf> {
    let stem = name.strip_suffix(".woff2")?;
    let safe = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
    };

    (safe(folder) && safe(stem))
        .then(|| root().join(folder).join(name))
        .filter(|path| path.is_file())
}

fn read_face(block: &str) -> Option<FontFace> {
    let body = block.split_once('{')?.1.split_once('}')?.0;
    let value = |wanted: &str| {
        body.split(';')
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.trim() == wanted)
            .map(|(_, value)| value.trim().to_owned())
    };
    let source = value("src")?.split_once("url(")?.1.split_once(')')?.0.to_owned();
    let weight: u16 = value("font-weight")?.parse().ok()?;
    let style = value("font-style").unwrap_or_else(|| "normal".to_owned());
    let range = value("unicode-range");
    let safe_range = range.as_ref().is_none_or(|range| {
        range
            .chars()
            .all(|character| character.is_ascii_hexdigit() || "U+-?, ".contains(character))
    });

    (source.starts_with(FILE_HOST)
        && source.ends_with(".woff2")
        && ["normal", "italic"].contains(&style.as_str())
        && safe_range)
        .then_some(FontFace {
            style,
            weights: (weight, weight),
            source,
            range,
        })
}

pub fn read_faces(stylesheet: &str) -> Option<Vec<FontFace>> {
    let mut faces: Vec<FontFace> = Vec::new();

    for block in stylesheet.split("@font-face").skip(1) {
        let face = read_face(block)?;
        let known = faces
            .iter_mut()
            .find(|known| known.source == face.source && known.style == face.style && known.range == face.range);

        if let Some(known) = known {
            known.weights.0 = known.weights.0.min(face.weights.0);
            known.weights.1 = known.weights.1.max(face.weights.1);
        } else {
            faces.push(face);
        }
    }

    (!faces.is_empty()).then_some(faces)
}

fn rule(family: &str, face: &FontFace, url: &str) -> String {
    let weight = match face.weights {
        (lightest, heaviest) if lightest == heaviest => lightest.to_string(),
        (lightest, heaviest) => format!("{lightest} {heaviest}"),
    };
    let range = face.range.as_ref().map_or_else(String::new, |range| {
        format!(";unicode-range:{}", range.replace(' ', ""))
    });

    format!(
        "@font-face{{font-family:\"{family}\";font-style:{};font-weight:{weight};font-display:swap;src:url({url}) format(\"woff2\"){range}}}",
        face.style
    )
}

async fn get(url: &str, agent: &str) -> Result<client::Response, FontError> {
    let response = client::get(url)
        .header("user-agent", agent)
        .timeout(10.seconds())
        .send()
        .await
        .map_err(|_| FontError::Unreachable)?;

    match response.status().as_u16() {
        400 => Err(FontError::Unknown),
        _ if response.successful() => Ok(response),
        _ => Err(FontError::Unreachable),
    }
}

pub async fn is_unknown(family: &str) -> bool {
    if !enabled() || local_rules(family).is_some() {
        return false;
    }

    let url = theme_css::google_stylesheet(&[family.to_owned()]);

    matches!(get(&url, BROWSER).await, Err(FontError::Unknown))
}

async fn download(family: &str, folder: &str) -> Result<(), FontError> {
    let stylesheet = get(&theme_css::google_stylesheet(&[family.to_owned()]), BROWSER).await?;
    let faces = read_faces(&stylesheet.text()).ok_or(FontError::Unreadable)?;
    let mut sources: Vec<&str> = Vec::new();
    for face in &faces {
        if !sources.contains(&face.source.as_str()) {
            sources.push(&face.source);
        }
    }
    if sources.len() > MAX_FILES {
        return Err(FontError::TooManyFiles(sources.len()));
    }

    let partial = root().join(format!("partial-{}", laravel::str::uuid()));
    let stored = store(family, folder, &faces, &sources, &partial).await;
    if stored.is_err() {
        tokio::fs::remove_dir_all(&partial).await.ok();
    }

    stored
}

async fn store(
    family: &str,
    folder: &str,
    faces: &[FontFace],
    sources: &[&str],
    partial: &PathBuf,
) -> Result<(), FontError> {
    tokio::fs::create_dir_all(partial).await?;
    let mut names = Vec::new();

    for source in sources {
        let response = get(source, BROWSER).await?;
        let bytes = response.bytes();
        if bytes.len() > MAX_FILE_BYTES || !bytes.starts_with(b"wOF2") {
            return Err(FontError::Unreadable);
        }

        let name = format!("{}.woff2", &hex::encode(Sha256::digest(bytes))[..16]);
        tokio::fs::write(partial.join(&name), bytes).await?;
        names.push((*source, name));
    }

    let rules: String = faces
        .iter()
        .filter_map(|face| {
            let (_, name) = names.iter().find(|(source, _)| *source == face.source)?;

            Some(rule(family, face, &format!("/site-fonts/{folder}/{name}")))
        })
        .collect();
    tokio::fs::write(partial.join(RULES_FILE), rules).await?;
    tokio::fs::rename(partial, root().join(folder)).await?;

    Ok(())
}

fn measured_sources(stylesheet: &str) -> Vec<(u16, String)> {
    stylesheet
        .split("@font-face")
        .skip(1)
        .filter_map(|block| {
            let weight = block
                .split_once("font-weight:")?
                .1
                .split_once(';')?
                .0
                .trim()
                .parse()
                .ok()?;
            let source = block.split_once("url(")?.1.split_once(')')?.0;

            source.starts_with(FILE_HOST).then(|| (weight, source.to_owned()))
        })
        .collect()
}

async fn match_fallback(family: &str, folder: &str) -> Result<(), FontError> {
    let mut letters: Vec<char> = font_metrics::SAMPLE.chars().collect();
    letters.sort_unstable();
    letters.dedup();
    let text = letters.iter().collect::<String>().replace(' ', "%20");
    let url = format!(
        "https://fonts.googleapis.com/css2?family={}:wght@400;700&text={text}",
        family.replace(' ', "+")
    );
    let stylesheet = get(&url, PLAIN_AGENT).await?;
    let mut regular = None;
    let mut bold = None;

    for (weight, source) in measured_sources(&stylesheet.text()) {
        let metrics = font_metrics::read(get(&source, PLAIN_AGENT).await?.bytes());
        match weight {
            400 => regular = metrics,
            700 => bold = metrics,
            _ => {}
        }
    }

    if regular.is_none() && bold.is_none() {
        return Err(FontError::Unreadable);
    }

    let rules = font_metrics::fallback_rules(family, theme::generic_family(family), regular, bold);
    tokio::fs::write(root().join(folder).join(FALLBACK_FILE), rules).await?;

    Ok(())
}

pub async fn queue_copy() -> laravel::Result<()> {
    if enabled() {
        FetchSiteFonts {}.dispatch().await?;
    }

    Ok(())
}

pub async fn fetch_missing() -> laravel::Result<Refreshed> {
    let mut refreshed = Refreshed::default();
    if !enabled() {
        return Ok(refreshed);
    }

    for family in theme_css::font_families(&SiteSettings::current().await?) {
        let Some(folder) = folder_name(&family) else {
            continue;
        };
        if local_rules(&family).is_none() {
            match download(&family, &folder).await {
                Ok(()) => refreshed.added.push(family.clone()),
                Err(error) => {
                    tracing::warn!("The font {family} could not be copied: {error}");
                    refreshed.failed.push((family, error));
                    continue;
                }
            }
        }
        if fallback_rules(&family).is_none() && font_metrics::has_fallback(theme::generic_family(&family)) {
            match match_fallback(&family, &folder).await {
                Ok(()) => refreshed.matched.push(family),
                Err(error) => tracing::warn!("The font {family} could not be measured: {error}"),
            }
        }
    }

    if !refreshed.added.is_empty() || !refreshed.matched.is_empty() {
        page_cache::flush().await?;
    }

    Ok(refreshed)
}

pub async fn refresh() -> laravel::Result<Refreshed> {
    let mut refreshed = fetch_missing().await?;
    let used: Vec<String> = theme_css::font_families(&SiteSettings::current().await?)
        .iter()
        .filter_map(|family| folder_name(family))
        .collect();
    let Ok(mut entries) = tokio::fs::read_dir(root()).await else {
        return Ok(refreshed);
    };

    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().await?.is_dir() && !used.contains(&name) {
            tokio::fs::remove_dir_all(entry.path()).await?;
            refreshed.removed += 1;
        }
    }

    Ok(refreshed)
}
