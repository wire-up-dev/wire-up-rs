use laravel::str::Str;

pub fn slug(text: &str) -> String {
    slug_with(text, "-")
}

pub fn slug_with(text: &str, separator: &str) -> String {
    let words: String = text
        .chars()
        .filter_map(|character| match character {
            '\u{200B}' => Some(' '),
            '\u{2010}'..='\u{2027}' => Some(character),
            _ if character.is_ascii() || character.is_alphanumeric() || character.is_whitespace() => Some(character),
            _ => None,
        })
        .collect();

    words.as_str().ascii().slug_with(separator)
}
