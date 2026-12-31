use std::collections::BTreeMap;

use laravel::time::{Timestamp, civil, tz};
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::http::handlers::users::toast;
use crate::localization::{self, t, t_with};
use crate::models::behaviours::{
    BlockInput, Content, HasPublishing, HasRevisions, HasSlugs, PageLayout, PublishingStatus, RESERVED_PAGE_SLUGS,
    TranslatedTexts, UNPUBLISH_AT, normalize_layout, truthy, unpublish_text,
};
use crate::models::{Category, Slug, User};
use crate::services::admin_shell::Access;
use crate::services::field_errors;
use crate::services::site_settings::SiteSettings;
use crate::services::structured_data;
use crate::services::{block_editor, editor_media, linked_blocks, redirects, text_slug};

pub const DRAFT_KEPT: &str = "Draft saved. Visitors can’t see it yet.";
pub const PUBLISHED: &str = "Published.";
pub const CHANGES_PUBLISHED: &str = "Changes published.";
pub const NOTHING_TO_PUBLISH: &str = "There are no changes to publish.";
pub const SCHEDULED: &str = "Scheduled.";
pub const UNPUBLISHED: &str = "Unpublished. Visitors can’t see it.";
pub const CHANGES_SAVED: &str = "Changes saved.";
const VIEW: &str = "View page";
const CUSTOM_CSS_MAX: usize = 50_000;

#[laravel::input]
#[validate(anyone)]
pub struct ContentForm {
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub title: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub description: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub slugs: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub unpublish_at: Option<String>,
    #[serde(default)]
    pub published_locales: Vec<String>,
    #[serde(default)]
    pub noindex: bool,
    #[serde(default)]
    pub members_only: bool,
    #[serde(default)]
    pub categories: Vec<i64>,
    #[serde(default)]
    pub new_categories: Vec<String>,
    #[serde(default)]
    pub layout: Option<Value>,
    #[serde(default)]
    pub media: Option<Value>,
    #[serde(default)]
    pub blocks: Option<Vec<Value>>,
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub stock: Option<Value>,
    #[serde(default)]
    pub loaded_stock: Option<Value>,
}

pub struct CheckedContent {
    pub texts: TranslatedTexts,
    pub slugs: BTreeMap<String, String>,
    pub status: PublishingStatus,
    pub published_at: Option<Timestamp>,
    pub unpublish_at: Option<Timestamp>,
    pub categories: Vec<i64>,
    pub new_categories: Vec<String>,
    pub locale: String,
    pub blocks: Option<Vec<BlockInput>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saving {
    Live,
    Draft,
    Autosave,
}

pub struct EditorRules<'a> {
    pub access: &'a Access,
    pub base_path: &'a str,
    pub schedule_message: &'a str,
    pub can_create_categories: bool,
    pub developer: bool,
    pub saving: Saving,
}

pub async fn version<C: HasRevisions>(content: &C) -> laravel::Result<String> {
    let media = editor_media::version_rows(&content.mediable_rows().await?);
    let mut blocks = content.block_rows().await?;
    blocks.sort_by_key(|block| block.id);
    let blocks: Vec<Value> = blocks
        .into_iter()
        .map(|block| json!([block.id, block.r#type, block.content]))
        .collect();
    let mut translations: Vec<(String, String, Option<String>)> = content
        .translation_rows()
        .await?
        .into_iter()
        .map(|row| (row.key, row.locale, row.body))
        .collect();
    translations.sort();
    let row = json!([
        content.metadata(),
        content.status(),
        content.published_at().map(|at| at.to_string()),
        content.created_by(),
        content.updated_by(),
        content.revision_data(),
    ]);

    Ok(hex::encode(Sha256::digest(serde_json::to_vec(&json!([
        row,
        blocks,
        translations,
        media,
        content.draft_row().await?.map(|draft| draft.hash),
    ]))?)))
}

pub async fn changed_by<C: HasRevisions>(content: &C, viewer: &User) -> laravel::Result<String> {
    let editor = match content.draft_row().await? {
        Some(draft) => draft.user_id,
        None => content.updated_by(),
    };

    if editor == Some(viewer.id) {
        return Ok(t("You saved it somewhere else, such as in another tab.").await);
    }
    let name = match editor {
        Some(id) => match User::find(id).await? {
            Some(user) => user.visible_name(Some(viewer)).await?,
            None => t("Someone").await,
        },
        None => t("Someone").await,
    };

    Ok(t_with(":name saved it.", &[("name", &name)]).await)
}

pub fn status_value(status: PublishingStatus) -> &'static str {
    match status {
        PublishingStatus::Draft => "draft",
        PublishingStatus::Published | PublishingStatus::Ended => "published",
        PublishingStatus::Private => "private",
        PublishingStatus::Scheduled => "scheduled",
    }
}

pub fn requested_status(value: &str) -> Option<PublishingStatus> {
    match value {
        "draft" => Some(PublishingStatus::Draft),
        "published" => Some(PublishingStatus::Published),
        "private" => Some(PublishingStatus::Private),
        "scheduled" => Some(PublishingStatus::Scheduled),
        _ => None,
    }
}

pub fn schedule_date(text: &str) -> Option<Timestamp> {
    text.parse::<Timestamp>().ok().or_else(|| {
        text.parse::<civil::DateTime>()
            .ok()
            .and_then(|datetime| tz::Offset::UTC.to_timestamp(datetime).ok())
    })
}

fn filled(values: &BTreeMap<String, Option<String>>, locale: &str) -> String {
    values
        .get(locale)
        .cloned()
        .flatten()
        .map(|value| value.trim().to_owned())
        .unwrap_or_default()
}

fn is_slug(value: &str) -> bool {
    value
        .chars()
        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
}

async fn slug_taken<C: HasSlugs>(content: &C, slug: &str, locale: &str, base_path: &str) -> laravel::Result<bool> {
    Slug::query()
        .filter(
            Slug::locale.eq(locale)
                & Slug::slug.eq(slug)
                & Slug::base_path.eq(base_path)
                & (Slug::sluggable_id.ne(content.key()) | Slug::sluggable_type.ne(C::sluggable())),
        )
        .exists()
        .await
}

pub async fn check_description(errors: &mut InvalidInput, field: String, description: &str) {
    if description.chars().count() > 160 {
        errors.add(field, field_errors::too_long("description", 160).await);
    }
}

pub async fn check_title(errors: &mut InvalidInput, field: String, title: &str, live: bool) {
    let length = title.chars().count();

    if title.is_empty() {
        if live {
            errors.add(field, localization::t("Enter a title.").await);
        }
    } else if live && text_slug::is_short_title(title) {
        errors.add(field, localization::t("Use at least 3 characters.").await);
    } else if length > 255 {
        errors.add(field, field_errors::too_long("title", 255).await);
    }
}

async fn slug_from_title<C: HasSlugs>(
    content: &C,
    title: &str,
    locale: &str,
    base_path: &str,
) -> laravel::Result<String> {
    let words: String = text_slug::slug(title).chars().take(240).collect();
    let words = words.trim_matches('-');

    if words.len() < 3 || !content.slug_in(locale).await?.is_empty() {
        return Ok(String::new());
    }

    content.resolve_unique_slug(words, locale, base_path).await
}

async fn check_slug<C: HasSlugs>(
    errors: &mut InvalidInput,
    content: &C,
    locale: &str,
    slug: &str,
    live: bool,
    base_path: &str,
) -> laravel::Result<()> {
    let field = format!("slugs.{locale}");
    let length = slug.chars().count();

    let message = if slug.is_empty() {
        live.then_some("Enter a web address.")
    } else if live && length < 3 {
        Some("Use at least 3 characters.")
    } else if length > 255 {
        Some("Use 255 characters or fewer.")
    } else if !is_slug(slug) {
        Some("Web addresses can only use lowercase letters, numbers and hyphens.")
    } else if base_path.is_empty() && RESERVED_PAGE_SLUGS.contains(&slug) {
        Some("The site already uses this web address. Choose a different one.")
    } else if slug_taken(content, slug, locale, base_path).await? {
        Some("This web address is already in use.")
    } else {
        None
    };

    if let Some(message) = message {
        errors.add(field, localization::t(message).await);
    }

    Ok(())
}

async fn check_layout(errors: &mut InvalidInput, layout: Option<&Value>, developer: bool) {
    let Some(layout) = layout else {
        return;
    };
    let text = |key: &str| {
        layout
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };

    if text("backgroundColor").chars().count() > 30 {
        errors.add(
            "layout.backgroundColor",
            field_errors::too_long("background color", 30).await,
        );
    }

    if text("customCss").chars().count() > CUSTOM_CSS_MAX {
        errors.add("layout.customCss", field_errors::too_long("custom CSS", 50000).await);
    }

    let structured = text("structuredData");
    if developer && !structured.is_empty() {
        if structured.chars().count() > structured_data::MAX_LENGTH {
            errors.add(
                "layout.structuredData",
                field_errors::too_long("structured data", 20000).await,
            );
        } else if structured_data::nodes(&structured).is_none() {
            errors.add(
                "layout.structuredData",
                localization::t("Enter JSON-LD: an object with an \"@type\", or a list of them.").await,
            );
        }
    }
}

async fn check_unpublish_at<C: HasPublishing>(
    errors: &mut InvalidInput,
    content: &C,
    form: &ContentForm,
    status: Option<PublishingStatus>,
    published_at: Option<Timestamp>,
) -> Option<Timestamp> {
    if matches!(status, Some(PublishingStatus::Draft | PublishingStatus::Private)) {
        return None;
    }

    let text = form.unpublish_at.as_deref().filter(|text| !text.is_empty())?;
    let parsed = schedule_date(text);
    let message = match parsed {
        None => Some("Choose a valid date."),
        Some(at) if Some(at) == content.unpublish_at() => None,
        Some(at) if at <= laravel::now().timestamp() => Some("The take-down date must be in the future."),
        Some(_) => None,
    }
    .or_else(|| {
        (status == Some(PublishingStatus::Scheduled) && parsed <= published_at)
            .then_some("The take-down date must be after the publish date.")
    });

    if let Some(message) = message {
        errors.add("unpublish_at", localization::t(message).await);
    }

    parsed
}

pub async fn check_with<C: HasSlugs + HasPublishing>(
    content: &C,
    form: &ContentForm,
    rules: &EditorRules<'_>,
    mut errors: InvalidInput,
) -> laravel::Result<CheckedContent> {
    let locales = localization::active_locale_codes().await?;

    let live = rules.saving == Saving::Live;
    let status = if !live {
        Some(content.computed_status())
    } else {
        form.status.as_deref().and_then(requested_status)
    };
    if status.is_none() {
        errors.add("status", localization::t("Choose a status.").await);
    }

    if form.published_locales.iter().any(|code| !locales.contains(code)) {
        errors.add(
            "published_locales",
            localization::t("Choose a language that is enabled in your site settings.").await,
        );
    }

    let published_at = match form.published_at.as_deref().filter(|_| live) {
        Some(text) => {
            let parsed = schedule_date(text);
            if parsed.is_none() {
                errors.add("published_at", localization::t("Choose a valid date.").await);
            }
            parsed
        }
        None => None,
    };

    if status == Some(PublishingStatus::Scheduled) && form.published_at.is_some() == published_at.is_some() {
        match published_at {
            None => errors.add("published_at", localization::t(rules.schedule_message).await),
            Some(at) if at <= laravel::now().timestamp() => errors.add(
                "published_at",
                localization::t("The scheduled date must be in the future.").await,
            ),
            Some(_) => &mut errors,
        };
    }

    let unpublish_at = check_unpublish_at(&mut errors, content, form, status, published_at).await;

    let mut texts = TranslatedTexts::new();
    let mut slugs = BTreeMap::new();

    for locale in &locales {
        let live = live && form.published_locales.contains(locale);
        let title = filled(&form.title, locale);
        let description = filled(&form.description, locale);
        let mut slug = filled(&form.slugs, locale);
        if live && slug.is_empty() {
            slug = slug_from_title(content, &title, locale, rules.base_path).await?;
        }

        check_title(&mut errors, format!("title.{locale}"), &title, live).await;

        check_description(&mut errors, format!("description.{locale}"), &description).await;

        check_slug(&mut errors, content, locale, &slug, live, rules.base_path).await?;

        texts
            .entry("title".to_owned())
            .or_default()
            .insert(locale.clone(), title);
        texts
            .entry("description".to_owned())
            .or_default()
            .insert(locale.clone(), description);
        slugs.insert(locale.clone(), slug);
    }

    let mut categories = form.categories.clone();
    categories.sort_unstable();
    categories.dedup();
    if !categories.is_empty() {
        let known = Category::query()
            .filter(Category::id.is_in(categories.clone()))
            .count()
            .await?;
        if known != categories.len() as u64 {
            errors.add("categories", localization::t("Choose a category from the list.").await);
        }
    }

    let new_categories: Vec<String> = form
        .new_categories
        .iter()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    if !new_categories.is_empty() && !rules.can_create_categories {
        errors.add(
            "categories",
            localization::t("You don’t have permission to create categories.").await,
        );
    } else if new_categories.iter().any(|name| name.chars().count() > 255) {
        errors.add(
            "categories",
            localization::t("Category names must be 255 characters or fewer.").await,
        );
    }

    check_layout(&mut errors, form.layout.as_ref(), rules.developer).await;

    let blocks = match &form.blocks {
        Some(blocks) => {
            linked_blocks::check(&mut errors, rules.access, blocks).await?;
            Some(block_editor::check_blocks(&mut errors, blocks).await?)
        }
        None => None,
    };

    if !errors.is_empty() && rules.saving != Saving::Autosave {
        return Err(errors.into());
    }

    let locale = form
        .locale
        .clone()
        .filter(|locale| locales.contains(locale))
        .unwrap_or_else(localization::default_locale);

    Ok(CheckedContent {
        texts,
        slugs,
        status: status.unwrap_or(PublishingStatus::Draft),
        published_at,
        unpublish_at,
        categories,
        new_categories,
        locale,
        blocks,
    })
}

pub fn layout_metadata<C: Content>(content: &C, input: Option<&Value>, developer: bool) -> Value {
    let empty = Value::Null;
    let input = input.unwrap_or(&empty);
    let text = |key: &str| {
        input
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let flag = |key: &str| input.get(key).and_then(Value::as_bool).unwrap_or(false);
    let existing = content.metadata().and_then(|metadata| metadata.get("layout"));
    let color = text("backgroundColor");
    let menus: Vec<String> = input
        .pointer("/sidebar/menus")
        .and_then(Value::as_array)
        .map(|menus| {
            menus
                .iter()
                .filter_map(Value::as_str)
                .filter(|key| !key.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let structured_data = if developer {
        text("structuredData")
    } else {
        content.resolved_layout().structured_data
    };

    json!({
        "hideHeader": flag("hideHeader"),
        "hideFooter": flag("hideFooter"),
        "backgroundColor": (!color.is_empty()).then_some(color),
        "backgroundImage": existing.and_then(|layout| layout.get("backgroundImage")).cloned().unwrap_or(Value::Null),
        "backgroundFixed": flag("backgroundFixed"),
        "customCss": text("customCss"),
        "structuredData": structured_data,
        "sidebar": { "menus": menus },
    })
}

pub async fn layout<C: Content>(content: &C, input: Option<&Value>, developer: bool) -> laravel::Result<Value> {
    let mut layout = layout_metadata(content, input, developer);

    if let Some(background) = input.and_then(|input| input.get("backgroundImage"))
        && let Some(object) = layout.as_object_mut()
    {
        object.insert(
            "backgroundImage".into(),
            editor_media::stored_background(background).await?,
        );
    }

    Ok(layout)
}

pub fn metadata<C: Content>(content: &C, form: &ContentForm, checked: &CheckedContent, layout: Value) -> Value {
    let mut metadata = content
        .metadata()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut published_locales = Vec::new();
    for locale in &form.published_locales {
        if !published_locales.contains(locale) {
            published_locales.push(locale.clone());
        }
    }

    metadata.insert("published_locales".into(), json!(published_locales));
    metadata.insert("noindex".into(), json!(form.noindex));
    metadata.insert("members_only".into(), json!(form.members_only));
    metadata.insert("layout".into(), layout);
    metadata.remove(UNPUBLISH_AT);
    if let Some(at) = checked.unpublish_at {
        metadata.insert(UNPUBLISH_AT.into(), json!(unpublish_text(at)));
    }

    Value::Object(metadata)
}

pub async fn menu_options() -> laravel::Result<Vec<Value>> {
    Ok(SiteSettings::current()
        .await?
        .all_menus()
        .into_iter()
        .filter(|menu| !menu.builtin)
        .map(|menu| json!({ "key": menu.key, "label": menu.name }))
        .collect())
}

pub async fn editor_locales() -> laravel::Result<Vec<Value>> {
    Ok(localization::active_locales()
        .await
        .iter()
        .map(|locale| json!({ "code": locale.code, "name": locale.name }))
        .collect())
}

pub async fn form_json<C: HasRevisions + HasPublishing>(content: &C, menu_keys: &[String]) -> laravel::Result<Value> {
    let locales = localization::active_locale_codes().await?;
    let per_locale = |values: BTreeMap<String, String>| -> Map<String, Value> {
        locales
            .iter()
            .map(|locale| (locale.clone(), json!(values.get(locale).cloned().unwrap_or_default())))
            .collect()
    };
    let status = content.computed_status();
    let published_at = (status == PublishingStatus::Scheduled)
        .then(|| content.published_at().map(|at| at.to_string()))
        .flatten();

    let mut form = json!({
        "version": version(content).await?,
        "title": per_locale(content.translations_for("title").await?),
        "description": per_locale(content.translations_for("description").await?),
        "slugs": per_locale(content.slugs_array().await?),
        "status": status_value(status),
        "published_at": published_at,
        "unpublish_at": content.unpublish_at().map(unpublish_text),
        "published_locales": content
            .published_locales()
            .into_iter()
            .filter(|locale| locales.contains(locale))
            .collect::<Vec<_>>(),
        "categories": content.category_ids().await?,
    });
    apply_metadata(&mut form, content.metadata(), menu_keys).await?;

    Ok(form)
}

pub async fn apply_metadata(form: &mut Value, metadata: Option<&Value>, menu_keys: &[String]) -> laravel::Result<()> {
    let flag = |key: &str| metadata.and_then(|metadata| metadata.get(key)).is_some_and(truthy);
    let raw_layout = metadata.and_then(|metadata| metadata.get("layout"));
    let layout = raw_layout.map_or_else(PageLayout::default, normalize_layout);

    form["noindex"] = json!(flag("noindex"));
    form["members_only"] = json!(flag("members_only"));
    form["layout"] = json!({
        "hideHeader": layout.hide_header,
        "hideFooter": layout.hide_footer,
        "backgroundColor": raw_layout
            .and_then(|layout| layout.get("backgroundColor"))
            .and_then(Value::as_str)
            .filter(|color| !color.trim().is_empty()),
        "backgroundImage": editor_media::editor_background(raw_layout.and_then(|layout| layout.get("backgroundImage"))).await?,
        "backgroundFixed": layout.background_fixed,
        "customCss": raw_layout
            .and_then(|layout| layout.get("customCss"))
            .and_then(Value::as_str)
            .unwrap_or_default(),
        "structuredData": layout.structured_data,
        "sidebar": {
            "menus": layout
                .sidebar_menus
                .into_iter()
                .filter(|key| menu_keys.contains(key))
                .collect::<Vec<_>>(),
        },
    });

    Ok(())
}

pub async fn edit_redirect(path: &str, locale: Option<&str>) -> laravel::Result<laravel::http::Redirect> {
    let locale = locale.unwrap_or_default();
    let target = if locale != localization::default_locale()
        && localization::active_locale_codes()
            .await?
            .iter()
            .any(|code| code == locale)
    {
        format!("{path}?locale={locale}")
    } else {
        path.to_owned()
    };

    Ok(laravel::http::Redirect::to(target))
}

pub async fn view_link(path: &str) -> Value {
    json!({ "label": localization::t(VIEW).await, "href": localization::strip_default_locale(path) })
}

pub async fn saved_toast<C: HasPublishing + redirects::Movable>(
    content: &C,
    before: PublishingStatus,
    changed: bool,
    locale: Option<&str>,
) -> laravel::Result<Value> {
    let after = content.computed_status();
    let text = match (before, after) {
        (PublishingStatus::Published, PublishingStatus::Published) if !changed => NOTHING_TO_PUBLISH,
        (PublishingStatus::Published, PublishingStatus::Published) => CHANGES_PUBLISHED,
        (_, PublishingStatus::Published) => PUBLISHED,
        (PublishingStatus::Draft, PublishingStatus::Draft) => DRAFT_KEPT,
        (_, PublishingStatus::Scheduled) if before != after => SCHEDULED,
        (_, PublishingStatus::Draft | PublishingStatus::Private) if before.is_public() => UNPUBLISHED,
        _ => CHANGES_SAVED,
    };
    let variant = if text == NOTHING_TO_PUBLISH {
        "warning"
    } else {
        "success"
    };
    let mut toast = toast(localization::t(text).await, variant, None);
    let paths = redirects::live_paths(content).await?;
    let path = locale
        .and_then(|locale| paths.get(locale))
        .or_else(|| paths.get(&localization::default_locale()));

    if let Some(path) = path {
        toast["link"] = view_link(path).await;
    }

    Ok(toast)
}

#[laravel::query]
pub struct LocaleQuery {
    #[default]
    pub locale: String,
}

pub fn requested_or_current_locale(requested: &str, locales: &[Value]) -> String {
    locales
        .iter()
        .filter_map(|locale| locale["code"].as_str())
        .find(|code| *code == requested)
        .map_or_else(localization::current_locale, str::to_owned)
}

pub fn requested_locale(requested: &str, locales: &[Value]) -> String {
    locales
        .iter()
        .filter_map(|locale| locale["code"].as_str())
        .find(|code| *code == requested)
        .map_or_else(localization::default_locale, str::to_owned)
}
