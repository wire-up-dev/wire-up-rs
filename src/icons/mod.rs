mod data;

use laravel::view::minijinja::Error as TemplateError;
use laravel::view::minijinja::value::{Kwargs, Value as TemplateValue};

pub use data::ICONS;

pub fn svg(name: &str, variant: &str, class: &str) -> Option<String> {
    ICONS
        .iter()
        .find(|(icon, icon_variant, _)| *icon == name && *icon_variant == variant)
        .map(|(_, _, svg)| svg.replace("{class}", &escape_attribute(class)))
}

pub fn exists(name: &str, variant: &str) -> bool {
    ICONS
        .iter()
        .any(|(icon, icon_variant, _)| *icon == name && *icon_variant == variant)
}

pub fn template_icon(name: String, options: Kwargs) -> Result<TemplateValue, TemplateError> {
    let variant: Option<String> = options.get("variant")?;
    let class: Option<String> = options.get("class")?;
    options.assert_all_used()?;

    Ok(TemplateValue::from_safe_string(
        svg(
            &name,
            variant.as_deref().unwrap_or("outline"),
            class.as_deref().unwrap_or_default(),
        )
        .unwrap_or_default(),
    ))
}

fn escape_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
