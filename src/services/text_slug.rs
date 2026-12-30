use laravel::str::Str;

pub fn slug(text: &str) -> String {
    slug_with(text, "-")
}

pub fn slug_with(text: &str, separator: &str) -> String {
    let words: String = text
        .chars()
        .filter_map(|character| match character {
            '\u{200B}' => Some(' '),
            '\u{2010}'..='\u{2027}' | '\u{A2}'..='\u{A5}' | '\u{20A0}'..='\u{20CF}' | '\u{E3F}' => Some(character),
            _ if character.is_ascii() || character.is_alphanumeric() || character.is_whitespace() => Some(character),
            _ => None,
        })
        .collect();

    words.as_str().ascii().slug_with(separator)
}

pub fn is_short_title(title: &str) -> bool {
    title.chars().count() < 3 && slug(title).len() < 3
}
