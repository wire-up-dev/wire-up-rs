use crate::localization;
use crate::services::shop;
use crate::services::site_settings::{currency_for, group_thousands};

struct Style {
    thousands: &'static str,
    decimal: &'static str,
    symbol_first: bool,
    gap: &'static str,
}

const SPACE: &str = "\u{a0}";

const fn after(thousands: &'static str) -> Style {
    Style {
        thousands,
        decimal: ",",
        symbol_first: false,
        gap: SPACE,
    }
}

const fn before(thousands: &'static str, decimal: &'static str, gap: &'static str) -> Style {
    Style {
        thousands,
        decimal,
        symbol_first: true,
        gap,
    }
}

fn style(locale: &str, currency: &str) -> Option<Style> {
    let language = locale.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();

    match (language.as_str(), currency) {
        ("de" | "fr" | "it", "CHF") => Some(before("'", ".", SPACE)),
        ("es", "USD" | "MXN") => None,
        ("pt", "BRL") | ("nl" | "id", _) => Some(before(".", ",", SPACE)),
        ("tr", _) => Some(before(".", ",", "")),
        ("de" | "es" | "it" | "ro" | "da" | "hr" | "sl" | "el" | "ca" | "gl" | "eu" | "vi", _) => Some(after(".")),
        (
            "fr" | "pt" | "sv" | "no" | "nb" | "pl" | "cs" | "sk" | "hu" | "fi" | "bg" | "uk" | "ru" | "be" | "et"
            | "lv" | "lt",
            _,
        ) => Some(after(SPACE)),
        _ => None,
    }
}

pub fn written(amount: f64, currency: &str, locale: &str) -> String {
    let (symbol, decimals) = currency_for(currency).map_or((currency, 2), |found| (found.symbol, found.decimals));
    let number = group_thousands(amount, decimals);
    let Some(style) = style(locale, currency) else {
        return format!("{symbol}{number}");
    };
    let number: String = number
        .chars()
        .map(|character| match character {
            ',' => style.thousands.to_owned(),
            '.' => style.decimal.to_owned(),
            other => other.to_string(),
        })
        .collect();
    let (symbol, gap) = (symbol.trim(), style.gap);

    if style.symbol_first {
        format!("{symbol}{gap}{number}")
    } else {
        format!("{number}{gap}{symbol}")
    }
}

pub fn local(amount: i64, currency: &str) -> String {
    written(
        shop::major_units(amount, currency),
        currency,
        &localization::current_locale(),
    )
}
