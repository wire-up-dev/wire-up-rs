use serde_json::Value;

pub fn safe(value: Option<&Value>, default: &str) -> String {
    let Some(Value::String(value)) = value else {
        return default.to_owned();
    };
    let value = value.trim();

    if value.is_empty() || !value.chars().all(is_allowed) {
        return default.to_owned();
    }

    value.to_owned()
}

pub fn style(declarations: &[(&str, Option<&Value>)]) -> String {
    declarations
        .iter()
        .filter_map(|(property, value)| {
            let color = safe(*value, "");
            (!color.is_empty()).then(|| format!("{property}:{color}"))
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn is_allowed(character: char) -> bool {
    character.is_ascii_alphanumeric() || "#(),.%-".contains(character) || character.is_ascii_whitespace()
}
