mod data;

pub use data::*;

pub type Palette = Vec<(String, String)>;

pub fn preset(key: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.key == key)
}

pub fn font(key: &str) -> Option<&'static Font> {
    FONTS.iter().find(|font| font.key == key)
}

pub fn generic_family(family: &str) -> &'static str {
    FONTS
        .iter()
        .find(|font| font.google == family)
        .and_then(|font| font.stack.rsplit(", ").next())
        .unwrap_or("sans-serif")
}

pub fn value(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(name, _)| *name == key).map(|(_, value)| *value)
}

pub fn has(table: &[(&str, &str)], key: &str) -> bool {
    table.iter().any(|(name, _)| *name == key)
}

pub fn has_choice(choices: &[Choice], key: &str) -> bool {
    choices.iter().any(|choice| choice.key == key)
}

pub fn palette(colors: &[(&str, &str)]) -> Palette {
    colors
        .iter()
        .map(|(slot, hex)| ((*slot).to_owned(), (*hex).to_owned()))
        .collect()
}

pub fn slot<'a>(palette: &'a Palette, key: &str) -> Option<&'a str> {
    palette
        .iter()
        .find(|(slot, _)| slot == key)
        .map(|(_, hex)| hex.as_str())
}

pub fn default_palette() -> Palette {
    preset(DEFAULT_PRESET).map_or_else(Palette::new, |preset| palette(preset.colors))
}

pub fn is_dark_surface(palette: &Palette, key: &str) -> bool {
    let Some(hex) = slot(palette, key).and_then(|hex| hex.strip_prefix('#')) else {
        return false;
    };
    if hex.len() != 6 || !hex.chars().all(|character| character.is_ascii_hexdigit()) {
        return false;
    }

    let channel = |index: usize| f64::from(u8::from_str_radix(&hex[index..index + 2], 16).unwrap_or_default());

    (0.2126 * channel(0) + 0.7152 * channel(2) + 0.0722 * channel(4)) / 255.0 < 0.5
}
