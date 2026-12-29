use std::ops::Range;

use crate::services::site_settings::{CURRENCIES, currency_for};

const SIGNS: &str = "$€£¥₺₽₹₩₪฿₱₦₫﷼";

const SPACES: [char; 3] = [' ', '\u{a0}', '\u{202f}'];

const MARKS: [char; 4] = ['.', ',', '\'', '’'];

fn words(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(|character: char| !character.is_alphabetic())
}

fn dollar_code(raw: &str, site: &str) -> &'static str {
    words(raw)
        .chain([site])
        .filter_map(currency_for)
        .find(|currency| currency.symbol.ends_with('$'))
        .map_or("USD", |currency| currency.code)
}

fn currency_in(raw: &str, site: &str) -> Option<(Range<usize>, &'static str)> {
    let Some((at, sign)) = raw.char_indices().find(|(_, character)| SIGNS.contains(*character)) else {
        let site = currency_for(site)?;
        let word = words(raw).find(|word| [site.code, site.symbol.trim()].contains(word))?;
        let start = word.as_ptr() as usize - raw.as_ptr() as usize;

        return Some((start..start + word.len(), site.code));
    };
    let start = raw[..at]
        .trim_end_matches(|character: char| character.is_ascii_uppercase())
        .len();
    let range = start..at + sign.len_utf8();
    let named = |symbol: &str| CURRENCIES.iter().find(|currency| currency.symbol.trim() == symbol);
    let code = match (&raw[range.clone()], sign) {
        ("US$", _) => "USD",
        ("C$", _) => "CAD",
        ("AU$", _) => "AUD",
        ("¥", _) if site == "CNY" => "CNY",
        (symbol, '$') if symbol == "$" || named(symbol).is_none() => dollar_code(raw, site),
        (symbol, _) => named(symbol).or_else(|| named(sign.encode_utf8(&mut [0; 4])))?.code,
    };

    Some((range, code))
}

fn is_numeric(character: char) -> bool {
    character.is_ascii_digit() || SPACES.contains(&character) || MARKS.contains(&character)
}

fn leading_digits(part: &str) -> usize {
    part.chars().take_while(char::is_ascii_digit).count()
}

fn joined(parts: &[&str], from_the_end: bool) -> String {
    let continues = |before: &str, after: &str| {
        (1..=3).contains(&before.len()) && leading_digits(before) == before.len() && leading_digits(after) == 3
    };
    let (mut start, mut end) = if from_the_end {
        (parts.len() - 1, parts.len())
    } else {
        (0, 1)
    };

    while from_the_end && start > 0 && continues(parts[start - 1], parts[start]) {
        start -= 1;
    }
    while !from_the_end && end < parts.len() && continues(parts[end - 1], parts[end]) {
        end += 1;
    }

    parts[start..end].concat()
}

fn parts(run: &str) -> Vec<&str> {
    run.split(SPACES)
        .filter(|part| part.contains(|character: char| character.is_ascii_digit()))
        .collect()
}

fn number_after(text: &str) -> Option<String> {
    let end = text
        .find(|character: char| !is_numeric(character))
        .unwrap_or(text.len());
    let parts = parts(&text[..end]);

    (!parts.is_empty()).then(|| joined(&parts, false))
}

fn number_before(text: &str) -> Option<String> {
    let start = text.trim_end_matches(is_numeric).len();
    let parts = parts(&text[start..]);

    (!parts.is_empty()).then(|| joined(&parts, true))
}

fn plain(number: &str) -> String {
    let number = number
        .trim_matches(|character: char| !character.is_ascii_digit())
        .replace(['\'', '’'], "");
    let digits = |part: &str| part.replace(['.', ','], "");
    let Some(last) = number.rfind(['.', ',']) else {
        return number;
    };
    let mixed = number.contains('.') && number.contains(',');
    let repeated = number.matches(['.', ',']).count() > 1;
    let grouped = number.len() - last == 4 && last <= 3 && !number.starts_with('0');

    if !mixed && (repeated || grouped) {
        digits(&number)
    } else {
        format!("{}.{}", digits(&number[..last]), &number[last + 1..])
    }
}

pub fn parse(raw: &str, site_currency: &str) -> Option<(String, &'static str)> {
    let (range, currency) = currency_in(raw, site_currency)?;
    let (before, after) = (&raw[..range.start], &raw[range.end..]);
    let touching = after.starts_with(|character: char| character.is_ascii_digit());
    let first_digit = raw.find(|character: char| character.is_ascii_digit())?;
    let number = if touching { None } else { number_before(before) }
        .or_else(|| number_after(after))
        .or_else(|| number_after(&raw[first_digit..]))?;

    Some((plain(&number), currency))
}
