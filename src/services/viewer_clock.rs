use laravel::axum::http::HeaderMap;
use laravel::axum::http::header::COOKIE;
use laravel::time::civil;
use laravel::time::tz::TimeZone;

use crate::services::redirects::raw_decode;

pub const COOKIE_NAME: &str = "admin_timezone";

pub fn zone(headers: &HeaderMap) -> TimeZone {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE_NAME)
        .and_then(|(_, value)| TimeZone::get(&raw_decode(value)).ok())
        .unwrap_or(TimeZone::UTC)
}

pub fn today(zone: &TimeZone) -> civil::Date {
    laravel::now().timestamp().to_zoned_datetime(zone.clone()).date()
}
