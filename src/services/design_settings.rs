use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::localization::{t, t_with};
use crate::models::Media;
use crate::services::site_settings::SiteSettings;
use crate::services::{editor_media, settings, site_fonts};
use crate::theme::{self, Choice, Palette};

const PALETTES: [&str; 2] = ["colors", "colors_dark"];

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

pub const NUMBERS: [(&str, i64, i64, &str); 4] = [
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

pub fn palette_json(palette: &Palette) -> Value {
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

pub async fn form(settings: &SiteSettings) -> laravel::Result<Map<String, Value>> {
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

    Ok(form)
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

async fn checked_values(
    input: &Map<String, Value>,
    ask_google: bool,
    with_palettes: bool,
) -> laravel::Result<Vec<(String, Value)>> {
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

    if with_palettes {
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

pub async fn checked(input: &Map<String, Value>, ask_google: bool) -> laravel::Result<Vec<(String, Value)>> {
    checked_values(input, ask_google, text(input, "theme") == "custom").await
}

async fn store(values: Vec<(String, Value)>) -> laravel::Result<Vec<String>> {
    let changed = settings::update(values).await?;
    site_fonts::queue_copy().await?;

    Ok(changed)
}

pub async fn save(input: &Map<String, Value>) -> laravel::Result<Vec<String>> {
    store(checked(input, true).await?).await
}

pub async fn change(changes: &Map<String, Value>) -> laravel::Result<Vec<String>> {
    let mut input = form(&SiteSettings::current().await?).await?;
    for (field, _) in IMAGES {
        input.remove(field);
    }
    for choice in choices() {
        if !choice.keys.contains(&text(&input, choice.field).as_str()) {
            input.insert(choice.field.to_owned(), Value::from(choice.default));
        }
    }
    for (field, value) in changes {
        match (input.get_mut(field), value) {
            (Some(Value::Object(current)), Value::Object(colors)) if PALETTES.contains(&field.as_str()) => {
                current.extend(colors.clone());
            }
            _ => {
                input.insert(field.clone(), value.clone());
            }
        }
    }

    let starts_custom = changes.contains_key("theme") && text(&input, "theme") == "custom";
    let with_palettes = starts_custom || PALETTES.iter().any(|field| changes.contains_key(*field));
    let ask_google = changes.keys().any(|field| field.contains("_font"));
    let values = checked_values(&input, ask_google, with_palettes)
        .await?
        .into_iter()
        .filter(|(field, _)| changes.contains_key(field) || (starts_custom && PALETTES.contains(&field.as_str())))
        .collect();

    store(values).await
}
