use laravel::axum::http::HeaderMap;
use laravel::axum::http::header::COOKIE;
use laravel::context;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, civil};

use crate::localization;
use crate::services::bookings;
use crate::services::date_names::MONTHS;
use crate::services::redirects::raw_decode;

pub const COOKIE_NAME: &str = "admin_timezone";
const ZONE_KEY: &str = "viewer.timezone";

fn named(headers: &HeaderMap) -> Option<(String, TimeZone)> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE_NAME)
        .and_then(|(_, value)| {
            let name = raw_decode(value);
            bookings::named_zone(&name).map(|zone| (name, zone))
        })
}

pub fn zone(headers: &HeaderMap) -> TimeZone {
    named(headers).map_or(TimeZone::UTC, |(_, zone)| zone)
}

pub fn remember(headers: &HeaderMap) {
    if let Some((name, _)) = named(headers) {
        context::add_hidden(ZONE_KEY, name);
    }
}

pub fn zone_name() -> Option<String> {
    context::get_hidden::<String>(ZONE_KEY)
}

fn date_format() -> &'static str {
    if bookings::day_first(&localization::current_locale()) {
        "%-d %b %Y"
    } else {
        "%b %-d, %Y"
    }
}

fn local(at: Timestamp, format: &str) -> String {
    let zone = zone_name()
        .and_then(|name| bookings::named_zone(&name))
        .unwrap_or(TimeZone::UTC);

    at.to_zoned_datetime(zone).strftime(format).to_string()
}

pub fn shown(at: Timestamp) -> String {
    format!("{}, {}", shown_day(at), shown_time(at))
}

pub fn shown_utc(at: civil::DateTime) -> String {
    TimeZone::UTC.to_timestamp(at).map(shown).unwrap_or_default()
}

pub fn shown_day(at: Timestamp) -> String {
    local(at, date_format())
}

pub fn written_day(year: i32, month: u32, day: u32) -> String {
    let month = &MONTHS[(month - 1) as usize][..3];

    if bookings::day_first(&localization::current_locale()) {
        format!("{day} {month} {year}")
    } else {
        format!("{month} {day}, {year}")
    }
}

pub fn shown_time(at: Timestamp) -> String {
    let zone = zone_name().unwrap_or_else(|| "UTC".to_owned());

    bookings::format_clock(at, &zone, &localization::current_locale())
}

fn in_zone(at: Timestamp, timezone: &str, day: &str) -> String {
    format!(
        "{}, {}",
        at.to_zoned_datetime(bookings::zone(timezone)).strftime(day),
        bookings::format_clock(at, timezone, &localization::current_locale())
    )
}

pub fn booked(at: Timestamp, timezone: &str) -> String {
    in_zone(at, timezone, &format!("%a, {}", date_format()))
}

pub fn emailed(at: Timestamp, timezone: &str) -> String {
    let shown = in_zone(at, timezone, date_format());

    if timezone == "UTC" {
        format!("{shown} UTC")
    } else {
        shown
    }
}

pub fn exported(at: Timestamp) -> String {
    local(at, "%Y-%m-%d %H:%M")
}

pub fn today(zone: &TimeZone) -> civil::Date {
    laravel::now().timestamp().to_zoned_datetime(zone.clone()).date()
}
