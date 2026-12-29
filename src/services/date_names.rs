use std::collections::BTreeMap;

use crate::localization;

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

pub const SHORT_WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Plain,
    Dotted,
    Joined,
}

struct Language {
    code: &'static str,
    style: Style,
    comma: bool,
    months: [&'static str; 12],
    weekdays: [&'static str; 7],
    short_weekdays: [&'static str; 7],
}

const LANGUAGES: [Language; 10] = [
    Language {
        code: "fr",
        style: Style::Plain,
        comma: false,
        months: [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ],
        weekdays: ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
        short_weekdays: ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."],
    },
    Language {
        code: "es",
        style: Style::Joined,
        comma: true,
        months: [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ],
        weekdays: ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
        short_weekdays: ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"],
    },
    Language {
        code: "de",
        style: Style::Dotted,
        comma: true,
        months: [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
        weekdays: [
            "Montag",
            "Dienstag",
            "Mittwoch",
            "Donnerstag",
            "Freitag",
            "Samstag",
            "Sonntag",
        ],
        short_weekdays: ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
    },
    Language {
        code: "it",
        style: Style::Plain,
        comma: false,
        months: [
            "gennaio",
            "febbraio",
            "marzo",
            "aprile",
            "maggio",
            "giugno",
            "luglio",
            "agosto",
            "settembre",
            "ottobre",
            "novembre",
            "dicembre",
        ],
        weekdays: [
            "lunedì",
            "martedì",
            "mercoledì",
            "giovedì",
            "venerdì",
            "sabato",
            "domenica",
        ],
        short_weekdays: ["lun", "mar", "mer", "gio", "ven", "sab", "dom"],
    },
    Language {
        code: "pt",
        style: Style::Joined,
        comma: true,
        months: [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ],
        weekdays: [
            "segunda-feira",
            "terça-feira",
            "quarta-feira",
            "quinta-feira",
            "sexta-feira",
            "sábado",
            "domingo",
        ],
        short_weekdays: ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"],
    },
    Language {
        code: "nl",
        style: Style::Plain,
        comma: false,
        months: [
            "januari",
            "februari",
            "maart",
            "april",
            "mei",
            "juni",
            "juli",
            "augustus",
            "september",
            "oktober",
            "november",
            "december",
        ],
        weekdays: [
            "maandag",
            "dinsdag",
            "woensdag",
            "donderdag",
            "vrijdag",
            "zaterdag",
            "zondag",
        ],
        short_weekdays: ["ma", "di", "wo", "do", "vr", "za", "zo"],
    },
    Language {
        code: "ro",
        style: Style::Plain,
        comma: true,
        months: [
            "ianuarie",
            "februarie",
            "martie",
            "aprilie",
            "mai",
            "iunie",
            "iulie",
            "august",
            "septembrie",
            "octombrie",
            "noiembrie",
            "decembrie",
        ],
        weekdays: ["luni", "marți", "miercuri", "joi", "vineri", "sâmbătă", "duminică"],
        short_weekdays: ["lun", "mar", "mie", "joi", "vin", "sâm", "dum"],
    },
    Language {
        code: "sv",
        style: Style::Plain,
        comma: false,
        months: [
            "januari",
            "februari",
            "mars",
            "april",
            "maj",
            "juni",
            "juli",
            "augusti",
            "september",
            "oktober",
            "november",
            "december",
        ],
        weekdays: ["måndag", "tisdag", "onsdag", "torsdag", "fredag", "lördag", "söndag"],
        short_weekdays: ["mån", "tis", "ons", "tors", "fre", "lör", "sön"],
    },
    Language {
        code: "da",
        style: Style::Dotted,
        comma: false,
        months: [
            "januar",
            "februar",
            "marts",
            "april",
            "maj",
            "juni",
            "juli",
            "august",
            "september",
            "oktober",
            "november",
            "december",
        ],
        weekdays: ["mandag", "tirsdag", "onsdag", "torsdag", "fredag", "lørdag", "søndag"],
        short_weekdays: ["man", "tir", "ons", "tor", "fre", "lør", "søn"],
    },
    Language {
        code: "nb",
        style: Style::Dotted,
        comma: false,
        months: [
            "januar",
            "februar",
            "mars",
            "april",
            "mai",
            "juni",
            "juli",
            "august",
            "september",
            "oktober",
            "november",
            "desember",
        ],
        weekdays: ["mandag", "tirsdag", "onsdag", "torsdag", "fredag", "lørdag", "søndag"],
        short_weekdays: ["man", "tir", "ons", "tor", "fre", "lør", "søn"],
    },
];

fn language(locale: &str) -> Option<&'static Language> {
    let code = locale.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    let code = if code == "no" { "nb" } else { &code };

    LANGUAGES.iter().find(|language| language.code == code)
}

pub fn english() -> impl Iterator<Item = &'static str> {
    MONTHS.into_iter().chain(WEEKDAYS).chain(SHORT_WEEKDAYS)
}

pub fn built_in(locale: &str) -> BTreeMap<&'static str, &'static str> {
    language(locale)
        .map(|names| {
            let translated = names
                .months
                .into_iter()
                .chain(names.weekdays)
                .chain(names.short_weekdays);

            english().zip(translated).collect()
        })
        .unwrap_or_default()
}

pub async fn name(english: &str) -> String {
    let locale = localization::current_locale();

    localization::ui_lines(&locale)
        .await
        .get(english)
        .cloned()
        .or_else(|| built_in(&locale).get(english).map(|name| (*name).to_owned()))
        .unwrap_or_else(|| english.to_owned())
}

pub fn day_and_month(day: u32, month: &str, locale: &str) -> String {
    match language(locale) {
        Some(names) if names.code == "fr" && day == 1 => format!("1er {month}"),
        Some(names) if names.style == Style::Dotted => format!("{day}. {month}"),
        Some(names) if names.style == Style::Joined => format!("{day} de {month}"),
        _ => format!("{day} {month}"),
    }
}

pub fn with_year(date: &str, year: impl std::fmt::Display, locale: &str) -> String {
    if language(locale).is_some_and(|names| names.style == Style::Joined) {
        format!("{date} de {year}")
    } else {
        format!("{date} {year}")
    }
}

pub fn after_weekday(weekday: &str, date: &str, locale: &str) -> String {
    if language(locale).is_some_and(|names| names.comma) {
        format!("{weekday}, {date}")
    } else {
        format!("{weekday} {date}")
    }
}
