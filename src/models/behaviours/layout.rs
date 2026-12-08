use serde::Serialize;
use serde_json::Value;

use super::{ImageRequest, image_format_for, truthy};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PageLayout {
    pub hide_header: bool,
    pub hide_footer: bool,
    pub background_color: Option<String>,
    pub background_image: Option<String>,
    pub background_fixed: bool,
    pub custom_css: String,
    pub structured_data: String,
    pub sidebar_menus: Vec<String>,
}

fn string(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(true)) => "1".to_owned(),
        _ => String::new(),
    }
}

fn flag(layout: &Value, key: &str) -> bool {
    layout.get(key).is_some_and(truthy)
}

pub fn sanitize_custom_css(css: &str) -> String {
    let css = css.trim();
    let lower = css.to_lowercase();
    let mut output = String::with_capacity(css.len());
    let mut index = 0;

    while let Some(offset) = lower[index..].find("</style") {
        output.push_str(&css[index..index + offset]);
        index += offset + "</style".len();
    }
    output.push_str(&css[index..]);

    output
}

fn background_image_url(image: Option<&Value>) -> Option<String> {
    let image = image.filter(|image| image.is_object())?;
    let source = image.get("source").filter(|source| truthy(source))?;
    let source = string(Some(source));

    let crop = image
        .get("crop")
        .and_then(|crop| crop.get("default"))
        .filter(|crop| crop.is_object());
    let dimension = |key: &str| {
        crop.and_then(|crop| crop.get(key))
            .and_then(|value| {
                value
                    .as_f64()
                    .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
            })
            .unwrap_or_default() as i64
    };

    let mut options = vec![
        "w=1920".to_owned(),
        "q=80".to_owned(),
        format!("fm={}", image_format_for(&source)),
    ];
    if dimension("crop_w") > 0 && dimension("crop_h") > 0 {
        options.push(format!(
            "crop={}-{}-{}-{}",
            dimension("crop_w"),
            dimension("crop_h"),
            dimension("crop_x"),
            dimension("crop_y")
        ));
    }

    Some(
        ImageRequest {
            source,
            options: options.join(","),
        }
        .url(),
    )
}

pub fn normalize_layout(layout: &Value) -> PageLayout {
    let empty = Value::Null;
    let layout = if layout.is_object() { layout } else { &empty };
    let color = string(layout.get("backgroundColor")).trim().to_owned();
    let sidebar_menus = layout
        .get("sidebar")
        .and_then(|sidebar| sidebar.get("menus"))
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

    PageLayout {
        hide_header: flag(layout, "hideHeader"),
        hide_footer: flag(layout, "hideFooter"),
        background_color: (!color.is_empty()).then_some(color),
        background_image: background_image_url(layout.get("backgroundImage")),
        background_fixed: flag(layout, "backgroundFixed"),
        custom_css: sanitize_custom_css(&string(layout.get("customCss"))),
        structured_data: string(layout.get("structuredData")).trim().to_owned(),
        sidebar_menus,
    }
}
