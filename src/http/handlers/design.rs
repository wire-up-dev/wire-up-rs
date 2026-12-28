use laravel::auth::Auth;
use laravel::axum::http::StatusCode;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Map, Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::http::handlers::{auth, site};
use crate::localization::{t, t_with};
use crate::models::{Media, User};
use crate::services::site_settings::SiteSettings;
use crate::services::{editor_media, previews, settings, site_fonts};
use crate::theme::{self, Choice, Palette};

const IMAGES: [(&str, &str); 5] = [
    ("logo_header", "The selected logo is no longer available."),
    ("logo_header_dark", "The selected logo is no longer available."),
    ("logo_footer", "The selected logo is no longer available."),
    ("logo_footer_dark", "The selected logo is no longer available."),
    ("auth_image", "The selected side image is no longer available."),
];

const FLAGS: [(&str, bool); 7] = [
    ("block_space_top", theme::DEFAULT_BLOCK_SPACE_TOP),
    ("header_transparent", false),
    ("header_sticky", false),
    ("header_theme_toggle", false),
    ("footer_transparent", false),
    ("theme_dark", true),
    ("page_transitions", false),
];

const NUMBERS: [(&str, i64, i64, &str); 4] = [
    (
        "container_width",
        theme::CONTAINER_WIDTH_MIN,
        theme::CONTAINER_WIDTH_MAX,
        "Enter a content width between :min and :max pixels.",
    ),
    (
        "gutter",
        theme::GUTTER_MIN,
        theme::GUTTER_MAX,
        "Enter a side gutter between :min and :max pixels.",
    ),
    (
        "header_height",
        theme::HEADER_HEIGHT_MIN,
        theme::HEADER_HEIGHT_MAX,
        "Enter a header height between :min and :max pixels.",
    ),
    (
        "header_logo_height",
        theme::HEADER_LOGO_HEIGHT_MIN,
        theme::HEADER_LOGO_HEIGHT_MAX,
        "Enter a logo height between :min and :max pixels.",
    ),
];

struct Choices {
    field: &'static str,
    keys: Vec<&'static str>,
    default: &'static str,
}

fn keys(table: &[(&'static str, &'static str)]) -> Vec<&'static str> {
    table.iter().map(|(key, _)| *key).collect()
}

fn choice_keys(table: &[Choice]) -> Vec<&'static str> {
    table.iter().map(|choice| choice.key).collect()
}

fn with_custom(mut keys: Vec<&'static str>) -> Vec<&'static str> {
    keys.push("custom");
    keys
}

fn choices() -> Vec<Choices> {
    let fonts: Vec<&'static str> = theme::FONTS.iter().map(|font| font.key).collect();
    let presets: Vec<&'static str> = theme::PRESETS.iter().map(|preset| preset.key).collect();
    let choice = |field, keys, default| Choices { field, keys, default };

    vec![
        choice("theme", with_custom(presets), theme::DEFAULT_PRESET),
        choice("heading_font", with_custom(fonts.clone()), theme::DEFAULT_FONT),
        choice("body_font", with_custom(fonts), theme::DEFAULT_FONT),
        choice("heading_size", keys(&theme::HEADING_SIZES), theme::DEFAULT_HEADING_SIZE),
        choice("body_size", keys(&theme::BODY_SIZES), theme::DEFAULT_BODY_SIZE),
        choice("body_leading", keys(&theme::BODY_LEADINGS), theme::DEFAULT_BODY_LEADING),
        choice("list_indent", keys(&theme::LIST_INDENTS), theme::DEFAULT_LIST_INDENT),
        choice("radius", keys(&theme::RADII), theme::DEFAULT_RADIUS),
        choice(
            "button_radius",
            keys(&theme::BUTTON_RADII),
            theme::DEFAULT_BUTTON_RADIUS,
        ),
        choice("border_width", keys(&theme::BORDER_WIDTHS), theme::DEFAULT_BORDER_WIDTH),
        choice("container", keys(&theme::CONTAINERS), theme::DEFAULT_CONTAINER),
        choice(
            "block_spacing",
            keys(&theme::BLOCK_SPACINGS),
            theme::DEFAULT_BLOCK_SPACING,
        ),
        choice(
            "header_layout",
            choice_keys(&theme::HEADER_LAYOUTS),
            theme::DEFAULT_HEADER_LAYOUT,
        ),
        choice(
            "header_logo_size",
            keys(&theme::ELEMENT_SIZES),
            theme::DEFAULT_HEADER_LOGO_SIZE,
        ),
        choice(
            "header_nav_size",
            keys(&theme::ELEMENT_SIZES),
            theme::DEFAULT_HEADER_NAV_SIZE,
        ),
        choice(
            "header_nav_hover",
            keys(&theme::NAV_HOVER_STATES),
            theme::DEFAULT_HEADER_NAV_HOVER,
        ),
        choice(
            "footer_layout",
            choice_keys(&theme::FOOTER_LAYOUTS),
            theme::DEFAULT_FOOTER_LAYOUT,
        ),
        choice(
            "auth_layout",
            choice_keys(&theme::AUTH_LAYOUTS),
            theme::DEFAULT_AUTH_LAYOUT,
        ),
        choice("auth_image_side", vec!["left", "right"], theme::DEFAULT_AUTH_IMAGE_SIDE),
    ]
}

fn palette_json(palette: &Palette) -> Value {
    Value::Object(
        palette
            .iter()
            .map(|(slot, hex)| (slot.clone(), Value::from(hex.as_str())))
            .collect(),
    )
}

fn preset_palette(key: &str, dark: bool) -> Palette {
    let preset = theme::preset(key).or_else(|| theme::preset(theme::DEFAULT_PRESET));
    let colors = preset.map(|preset| if dark { preset.colors_dark } else { preset.colors });

    colors.map(theme::palette).unwrap_or_default()
}

fn number(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|float| float as i64)),
        Value::String(text) => text.trim().parse::<f64>().ok().map(|float| float as i64),
        _ => None,
    }
}

fn table(entries: &[(&str, &str)]) -> Vec<Value> {
    entries
        .iter()
        .map(|(key, value)| json!({ "key": key, "value": value }))
        .collect()
}

fn layouts(entries: &[Choice]) -> Vec<Value> {
    entries
        .iter()
        .map(|choice| json!({ "key": choice.key, "label": choice.label }))
        .collect()
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let mut form = Map::new();

    for choice in choices() {
        let saved = settings.string(choice.field);
        let value = if saved.is_empty() {
            choice.default.to_owned()
        } else {
            saved
        };
        form.insert(choice.field.to_owned(), Value::from(value));
    }

    let theme_key = form["theme"].as_str().unwrap_or(theme::DEFAULT_PRESET).to_owned();
    let base = if theme_key == "custom" {
        theme::DEFAULT_PRESET
    } else {
        theme_key.as_str()
    };
    let colors = Some(settings.stored_palette("colors"))
        .filter(|palette| !palette.is_empty())
        .unwrap_or_else(|| preset_palette(base, false));
    let colors_dark = Some(settings.stored_palette("colors_dark"))
        .filter(|palette| !palette.is_empty())
        .unwrap_or_else(|| preset_palette(base, true));

    form.insert("colors".into(), palette_json(&colors));
    form.insert("colors_dark".into(), palette_json(&colors_dark));

    for (field, default) in FLAGS {
        let value = if field == "theme_dark" {
            settings.setting_or("theme_dark", theme::DEFAULT_DARK) != "none"
        } else {
            settings.flag(field, default)
        };
        form.insert(field.to_owned(), Value::from(value));
    }

    for (field, ..) in NUMBERS {
        form.insert(field.to_owned(), json!(number(settings.get(field))));
    }

    for field in [
        "heading_font_custom",
        "body_font_custom",
        "footer_credit",
        "footer_credit_url",
        "custom_css",
    ] {
        form.insert(field.to_owned(), Value::from(settings.string(field)));
    }

    for (field, _) in IMAGES {
        form.insert(
            field.to_owned(),
            editor_media::editor_background(settings.get(field)).await?,
        );
    }

    let options = json!({
        "presets": theme::PRESETS.iter().map(|preset| json!({
            "key": preset.key,
            "label": preset.label,
            "colors": palette_json(&theme::palette(preset.colors)),
            "colors_dark": palette_json(&theme::palette(preset.colors_dark)),
        })).collect::<Vec<_>>(),
        "slots": theme::SLOTS.iter().map(|slot| json!({
            "key": slot.key,
            "label": slot.label,
            "group": slot.group,
            "optional": slot.optional,
        })).collect::<Vec<_>>(),
        "fonts": theme::FONTS.iter().map(|font| json!({
            "key": font.key,
            "label": font.label,
            "stack": font.stack,
            "google": font.google,
        })).collect::<Vec<_>>(),
        "heading_sizes": table(&theme::HEADING_SIZES),
        "body_sizes": table(&theme::BODY_SIZES),
        "body_leadings": table(&theme::BODY_LEADINGS),
        "list_indents": table(&theme::LIST_INDENTS),
        "radii": table(&theme::RADII),
        "button_radii": table(&theme::BUTTON_RADII),
        "border_widths": table(&theme::BORDER_WIDTHS),
        "containers": table(&theme::CONTAINERS),
        "block_spacings": table(&theme::BLOCK_SPACINGS),
        "element_sizes": table(&theme::ELEMENT_SIZES),
        "nav_hover_states": table(&theme::NAV_HOVER_STATES),
        "header_layouts": layouts(&theme::HEADER_LAYOUTS),
        "footer_layouts": layouts(&theme::FOOTER_LAYOUTS),
        "auth_layouts": layouts(&theme::AUTH_LAYOUTS),
        "limits": NUMBERS.iter().map(|(field, min, max, _)| (field.to_string(), json!({ "min": min, "max": max }))).collect::<Map<_, _>>(),
    });
    Ok(inertia::render(
        "Settings/Design",
        props! {
            form => Value::Object(form),
            options => options,
            has_homepage => settings.home_page(false).await?.is_some(),
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

fn text(input: &Map<String, Value>, field: &str) -> String {
    input
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn flag(input: &Map<String, Value>, field: &str) -> bool {
    match input.get(field) {
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        Some(Value::String(value)) => matches!(value.as_str(), "1" | "true" | "on"),
        _ => false,
    }
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|character| character.is_ascii_hexdigit())
}

fn is_font_name(value: &str) -> bool {
    value
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == ' ')
}

fn is_web_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));

    rest.is_some_and(|rest| !rest.split(['/', '?', '#']).next().unwrap_or_default().is_empty())
        && !value.chars().any(char::is_whitespace)
}

async fn check_palette(errors: &mut InvalidInput, input: &Map<String, Value>, field: &str) -> Map<String, Value> {
    let colors = input.get(field).and_then(Value::as_object);
    let mut palette = Map::new();

    for slot in &theme::SLOTS {
        let value = colors
            .and_then(|colors| colors.get(slot.key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim();

        if value.is_empty() {
            if !slot.optional {
                errors.add(
                    format!("{field}.{}", slot.key),
                    t_with("Pick a color for :slot.", &[("slot", &slot.label.to_lowercase())]).await,
                );
            }

            continue;
        }

        if is_hex_color(value) {
            palette.insert(slot.key.to_owned(), Value::from(value));
        } else {
            errors.add(format!("{field}.{}", slot.key), t("Enter a color like #1a2b3c.").await);
        }
    }

    palette
}

async fn check_font(errors: &mut InvalidInput, input: &Map<String, Value>, slot: &str, ask_google: bool) -> String {
    let field = format!("{slot}_font_custom");
    let name = text(input, &field);

    if text(input, &format!("{slot}_font")) == "custom" && name.is_empty() {
        let message = if slot == "heading" {
            "Enter the Google font name for the heading."
        } else {
            "Enter the Google font name for the body."
        };
        errors.add(field, t(message).await);
    } else if !is_font_name(&name) {
        errors.add(
            field,
            t("Use only letters, numbers and spaces for the font name.").await,
        );
    } else if name.chars().count() > 60 {
        errors.add(field, t("Keep the font name under 60 characters.").await);
    } else if ask_google && text(input, &format!("{slot}_font")) == "custom" && site_fonts::is_unknown(&name).await {
        errors.add(
            field,
            t("Google Fonts has no font with this name. Check the spelling and capital letters.").await,
        );
    }

    name
}

async fn stored_image(
    errors: &mut InvalidInput,
    field: &str,
    missing: &str,
    input: Option<&Value>,
) -> laravel::Result<Value> {
    let Some(id) = input.and_then(|input| input.get("id")).and_then(Value::as_i64) else {
        return Ok(Value::Null);
    };

    if Media::find(id).await?.filter(|media| media.r#type == "image").is_none() {
        errors.add(field, t(missing).await);

        return Ok(Value::Null);
    }

    editor_media::stored_background(input.unwrap_or(&Value::Null)).await
}

#[laravel::input]
#[validate(anyone)]
pub struct DesignSettings {
    #[serde(default)]
    design: Map<String, Value>,
}

async fn checked(input: &Map<String, Value>, ask_google: bool) -> laravel::Result<Vec<(String, Value)>> {
    let mut errors = InvalidInput::new();
    let mut values: Vec<(String, Value)> = Vec::new();

    for choice in choices() {
        let value = text(input, choice.field);

        if choice.keys.contains(&value.as_str()) {
            values.push((choice.field.to_owned(), Value::from(value)));
        } else {
            errors.add(choice.field, t("Select one of the options.").await);
        }
    }

    for slot in ["heading", "body"] {
        let name = check_font(&mut errors, input, slot, ask_google).await;
        values.push((format!("{slot}_font_custom"), Value::from(name)));
    }

    for (field, min, max, message) in NUMBERS {
        let raw = input
            .get(field)
            .filter(|value| !value.is_null() && value.as_str().is_none_or(|text| !text.trim().is_empty()));
        let value = number(raw);
        let required = field == "container_width" && text(input, "container") == "custom";

        if (raw.is_some() && value.is_none_or(|value| value < min || value > max)) || (required && value.is_none()) {
            errors.add(
                field,
                t_with(message, &[("min", &min.to_string()), ("max", &max.to_string())]).await,
            );
        }

        values.push((field.to_owned(), json!(value)));
    }

    for (field, _) in FLAGS {
        let value = flag(input, field);
        values.push((
            field.to_owned(),
            if field == "theme_dark" {
                Value::from(if value { "on" } else { "none" })
            } else {
                Value::from(value)
            },
        ));
    }

    let credit = text(input, "footer_credit");
    let credit_url = text(input, "footer_credit_url");

    if credit.chars().count() > 80 {
        errors.add("footer_credit", t("Keep the credit under 80 characters.").await);
    } else if credit.is_empty() && !credit_url.is_empty() {
        errors.add("footer_credit", t("Add the credit text to go with the link.").await);
    }

    if credit_url.chars().count() > 255 {
        errors.add("footer_credit_url", t("Use a web address under 255 characters.").await);
    } else if !credit_url.is_empty() && !is_web_url(&credit_url) {
        errors.add(
            "footer_credit_url",
            t("Enter a full web address that starts with https://.").await,
        );
    }

    let custom_css = text(input, "custom_css");

    if custom_css.chars().count() > 50_000 {
        errors.add("custom_css", t("Keep the custom CSS under 50,000 characters.").await);
    }

    values.push(("footer_credit".into(), Value::from(credit)));
    values.push(("footer_credit_url".into(), Value::from(credit_url)));
    values.push(("custom_css".into(), Value::from(custom_css)));

    if text(input, "theme") == "custom" {
        let colors = check_palette(&mut errors, input, "colors").await;
        let colors_dark = check_palette(&mut errors, input, "colors_dark").await;
        values.push(("colors".into(), Value::Object(colors)));
        values.push(("colors_dark".into(), Value::Object(colors_dark)));
    }

    for (field, missing) in IMAGES {
        let image = stored_image(&mut errors, field, missing, input.get(field)).await?;
        values.push((field.to_owned(), image));
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(values)
}

pub async fn preview(auth: Auth<User>, form: ValidRequest<DesignSettings>) -> laravel::Result<StatusCode> {
    let viewer = authorize(&auth, "settings.view").await?;
    let design = checked(&form.design, false).await?.into_iter().collect();
    previews::store_design(&design, viewer.id).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn show_preview(
    auth: Auth<User>,
    Params(shown): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let viewer = authorize(&auth, "settings.view").await?;
    let design = previews::design(viewer.id).await?.ok_or_else(|| laravel::abort(404))?;
    previews::show_design(design);

    let response = match shown.as_str() {
        "homepage" => {
            let home = SiteSettings::current()
                .await?
                .home_page(false)
                .await?
                .ok_or_else(|| laravel::abort(404))?;

            site::render_page(home, None, auth, request).await?
        }
        "sample" => site::render_sample(auth, request).await?,
        "sign-in" => auth::preview_login(auth, request).await?,
        _ => return Err(laravel::abort(404)),
    };

    Ok(response
        .with_header("x-robots-tag", "noindex")
        .with_header("cache-control", "private, no-store"))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<DesignSettings>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    settings::update(checked(&form.design, true).await?).await?;
    site_fonts::queue_copy().await?;

    Ok(Redirect::back().with("toast", toast(t("Design has been updated.").await, "success", None)))
}
