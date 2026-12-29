use std::collections::{BTreeMap, HashSet};

use laravel::time::tz::{AmbiguousOffset, TimeZone, TimeZoneDatabase};
use laravel::time::{Timestamp, ToSpan, civil};
use serde::Serialize;
use serde_json::Value;

use crate::localization;
use crate::models::{
    Booking, BookingClaim, DURATION_FIELD, HasPublishing, PRICE_FIELD, Record, RecordType, is_numeric,
};
use crate::services::date_names::{self, MONTHS, SHORT_WEEKDAYS, WEEKDAYS};
use crate::services::site_settings::SiteSettings;
use crate::services::stripe;

pub const CHARGE_FIELD: &str = "charge_when_booking";
pub const LOCATION_FIELD: &str = "booking_location";
pub const HOLD_MINUTES: i64 = 35;

const DEFAULT_RANGE: (&str, &str) = ("09:00", "17:00");

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Range {
    pub start: String,
    pub end: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Closed {
    pub from: String,
    pub to: String,
}

pub type Hours = BTreeMap<u8, Vec<Range>>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Rules {
    pub timezone: String,
    pub hours: Hours,
    pub interval: i64,
    pub buffer: i64,
    pub notice: i64,
    pub days_ahead: i64,
    pub closed: Vec<Closed>,
}

pub fn default_hours() -> Hours {
    (1..=5)
        .map(|weekday| {
            (
                weekday,
                vec![Range {
                    start: DEFAULT_RANGE.0.to_owned(),
                    end: DEFAULT_RANGE.1.to_owned(),
                }],
            )
        })
        .collect()
}

pub struct BookingSettings<'a>(pub &'a SiteSettings);

impl BookingSettings<'_> {
    pub fn availability_is_set(&self) -> bool {
        matches!(self.0.get("booking_timezone"), Some(Value::String(_)))
    }

    pub fn timezone(&self) -> String {
        match self.0.get("booking_timezone") {
            Some(Value::String(name)) if named_zone(name).is_some() => name.clone(),
            _ => "UTC".to_owned(),
        }
    }

    pub fn hours(&self) -> Hours {
        let saved = match self.0.get("booking_hours") {
            Some(Value::Object(saved)) => saved.clone(),
            Some(Value::Array(saved)) => saved
                .iter()
                .enumerate()
                .map(|(index, ranges)| (index.to_string(), ranges.clone()))
                .collect(),
            _ => return default_hours(),
        };
        let mut hours = Hours::new();

        for weekday in 1..=7_u8 {
            let Some(Value::Array(ranges)) = saved.get(&weekday.to_string()) else {
                continue;
            };
            for range in ranges {
                let start = range.get("start").and_then(clock);
                let end = range.get("end").and_then(clock);
                if let (Some(start), Some(end)) = (start, end)
                    && start < end
                {
                    hours.entry(weekday).or_default().push(Range { start, end });
                }
            }
        }

        hours
    }

    pub fn opening_times(&self) -> BTreeMap<String, String> {
        self.hours()
            .into_iter()
            .filter_map(|(weekday, ranges)| {
                let first = ranges.into_iter().map(|range| range.start).min()?;

                Some((weekday.to_string(), first))
            })
            .collect()
    }

    pub fn interval(&self) -> i64 {
        self.minutes("booking_interval", 30, 5, 240)
    }

    pub fn buffer(&self) -> i64 {
        self.minutes("booking_buffer", 0, 0, 240)
    }

    pub fn notice_minutes(&self) -> i64 {
        self.number("booking_notice_hours", 24, 0, 720) * 60
    }

    pub fn days_ahead(&self) -> i64 {
        self.number("booking_days_ahead", 60, 1, 365)
    }

    pub fn cancel_cutoff_hours(&self) -> i64 {
        self.number("booking_cancel_cutoff_hours", 24, 0, 720)
    }

    pub fn reminder_hours(&self) -> i64 {
        self.number("booking_reminder_hours", 24, 0, 168)
    }

    pub fn closed_ranges(&self) -> Vec<Closed> {
        let Some(Value::Array(saved)) = self.0.get("booking_closed") else {
            return Vec::new();
        };

        saved
            .iter()
            .filter_map(|range| {
                let from = range.get("from").and_then(date)?;
                let to = range.get("to").and_then(date).filter(|to| *to >= from);

                Some(Closed {
                    to: to.unwrap_or_else(|| from.clone()),
                    from,
                })
            })
            .collect()
    }

    pub fn feed_token(&self) -> String {
        self.0.string("booking_feed_token")
    }

    pub fn rules(&self, minimum_notice: i64) -> Rules {
        Rules {
            timezone: self.timezone(),
            hours: self.hours(),
            interval: self.interval(),
            buffer: self.buffer(),
            notice: self.notice_minutes().max(minimum_notice),
            days_ahead: self.days_ahead(),
            closed: self.closed_ranges(),
        }
    }

    fn minutes(&self, key: &str, default: i64, min: i64, max: i64) -> i64 {
        let value = self.number(key, default, min, max);

        if value % 5 == 0 { value } else { default }
    }

    fn number(&self, key: &str, default: i64, min: i64, max: i64) -> i64 {
        self.0
            .get(key)
            .filter(|value| is_numeric(value))
            .and_then(numeric)
            .map(|value| value.trunc() as i64)
            .filter(|value| (min..=max).contains(value))
            .unwrap_or(default)
    }
}

fn numeric(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_str()?.trim().parse().ok())
}

fn clock(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    if text == "24:00" {
        return Some(text.to_owned());
    }
    let (hour, minute) = text.split_once(':')?;
    let valid = hour.len() == 2
        && minute.len() == 2
        && hour.parse::<u8>().is_ok_and(|hour| hour < 24)
        && minute.parse::<u8>().is_ok_and(|minute| minute < 60 && minute % 5 == 0)
        && text
            .chars()
            .all(|character| character.is_ascii_digit() || character == ':');

    valid.then(|| text.to_owned())
}

fn date(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    let well_formed = text.len() == 10
        && text.chars().enumerate().all(|(index, character)| {
            if index == 4 || index == 7 {
                character == '-'
            } else {
                character.is_ascii_digit()
            }
        });

    (well_formed && text.parse::<civil::Date>().is_ok()).then(|| text.to_owned())
}

fn to_minutes(clock: &str) -> i64 {
    let hours = clock.get(0..2).and_then(|hours| hours.parse::<i64>().ok()).unwrap_or(0);
    let minutes = clock
        .get(3..5)
        .and_then(|minutes| minutes.parse::<i64>().ok())
        .unwrap_or(0);

    hours * 60 + minutes
}

pub fn named_zone(name: &str) -> Option<TimeZone> {
    TimeZone::get(name)
        .or_else(|_| TimeZoneDatabase::bundled().get(name))
        .ok()
}

pub fn zone(name: &str) -> TimeZone {
    named_zone(name).unwrap_or(TimeZone::UTC)
}

pub fn instant(day: civil::Date, minute: i64, zone: &TimeZone) -> Option<Timestamp> {
    if minute >= 1440 {
        return day
            .tomorrow()
            .ok()?
            .at(0, 0, 0, 0)
            .to_zoned_datetime(zone.clone())
            .ok()
            .map(|zoned| zoned.timestamp());
    }
    let local = day.at((minute / 60) as i8, (minute % 60) as i8, 0, 0);
    let ambiguous = zone.to_ambiguous_timestamp(local);

    match ambiguous.offset() {
        AmbiguousOffset::Gap { .. } => None,
        AmbiguousOffset::Fold { .. } => ambiguous.later().ok(),
        AmbiguousOffset::Unambiguous { .. } => ambiguous.compatible().ok(),
    }
}

pub fn local_date(instant: Timestamp, timezone: &str) -> civil::Date {
    instant.to_zoned_datetime(zone(timezone)).date()
}

pub fn compute(
    rules: &Rules,
    duration: i64,
    from_date: &str,
    to_date: &str,
    occupied: &HashSet<i64>,
    now: Timestamp,
) -> Vec<Timestamp> {
    let (Ok(from), Ok(to)) = (from_date.parse::<civil::Date>(), to_date.parse::<civil::Date>()) else {
        return Vec::new();
    };
    let zone = zone(&rules.timezone);
    let today = now.to_zoned_datetime(zone.clone()).date();
    let first = from.max(today);
    let last = today
        .checked_add(rules.days_ahead.days())
        .map_or(to, |horizon| to.min(horizon));
    let earliest = now + rules.notice.minutes();
    let mut slots = BTreeMap::new();
    let mut day = first;

    while day <= last {
        let name = day.to_string();
        let closed = rules.closed.iter().any(|range| name >= range.from && name <= range.to);
        let weekday = day.weekday().to_monday_one_offset() as u8;

        if !closed {
            for range in rules.hours.get(&weekday).map(Vec::as_slice).unwrap_or_default() {
                let from_minute = to_minutes(&range.start);
                let until = to_minutes(&range.end);
                let range_end = instant(day, until, &zone);
                let mut minute = from_minute;

                while minute + duration <= until {
                    if let Some(start) = instant(day, minute, &zone)
                        && start >= earliest
                        && range_end.is_none_or(|end| start + duration.minutes() <= end)
                        && !BookingClaim::cells_for(start, duration + rules.buffer)
                            .iter()
                            .any(|cell| occupied.contains(&cell.as_second()))
                    {
                        slots.insert(start.as_second(), start);
                    }
                    minute += rules.interval;
                }
            }
        }

        let Ok(next) = day.tomorrow() else {
            break;
        };
        day = next;
    }

    slots.into_values().collect()
}

async fn occupied(from: Timestamp, to: Timestamp, ignore_booking_id: Option<i64>) -> laravel::Result<HashSet<i64>> {
    let mut query = BookingClaim::query()
        .filter(BookingClaim::starts_at.ge(from))
        .filter(BookingClaim::starts_at.le(to));
    if let Some(ignore) = ignore_booking_id {
        query = query.filter(BookingClaim::booking_id.ne(ignore));
    }

    Ok(query
        .get()
        .await?
        .into_iter()
        .map(|claim| claim.starts_at.as_second())
        .collect())
}

pub async fn taken_times(
    day: civil::Date,
    minutes: i64,
    timezone: &str,
    ignore_booking_id: Option<i64>,
) -> laravel::Result<Vec<String>> {
    let zone = zone(timezone);
    let starts: Vec<(i64, Timestamp)> = (0..1440)
        .step_by(BookingClaim::CELL_MINUTES as usize)
        .filter_map(|minute| instant(day, minute, &zone).map(|start| (minute, start)))
        .collect();
    let first = starts.first().map(|(_, start)| *start).unwrap_or_default();
    let last = starts.last().map(|(_, start)| *start).unwrap_or_default();
    let occupied = occupied(first, last + minutes.minutes(), ignore_booking_id).await?;

    Ok(starts
        .into_iter()
        .filter(|(_, start)| {
            BookingClaim::cells_for(*start, minutes)
                .iter()
                .any(|cell| occupied.contains(&cell.as_second()))
        })
        .map(|(minute, _)| format!("{:02}:{:02}", minute / 60, minute % 60))
        .collect())
}

pub async fn slots(
    duration: i64,
    from_date: &str,
    to_date: &str,
    ignore_booking_id: Option<i64>,
    minimum_notice: i64,
) -> laravel::Result<Vec<Timestamp>> {
    let settings = SiteSettings::current().await?;
    let bookings = BookingSettings(&settings);
    if duration <= 0 || !bookings.availability_is_set() {
        return Ok(Vec::new());
    }
    let rules = bookings.rules(minimum_notice);
    let (Ok(from), Ok(to)) = (from_date.parse::<civil::Date>(), to_date.parse::<civil::Date>()) else {
        return Ok(Vec::new());
    };
    let zone = zone(&rules.timezone);
    let range_start = instant(from.yesterday().unwrap_or(from), 0, &zone).unwrap_or_else(|| laravel::now().timestamp());
    let range_end = instant(to.checked_add(2.days()).unwrap_or(to), 0, &zone).unwrap_or(range_start);
    let occupied = occupied(range_start, range_end, ignore_booking_id).await?;

    Ok(compute(
        &rules,
        duration,
        from_date,
        to_date,
        &occupied,
        laravel::now().timestamp(),
    ))
}

pub async fn is_offered(
    duration: i64,
    start: Timestamp,
    ignore_booking_id: Option<i64>,
    minimum_notice: i64,
) -> laravel::Result<bool> {
    let settings = SiteSettings::current().await?;
    let day = local_date(start, &BookingSettings(&settings).timezone()).to_string();

    Ok(slots(duration, &day, &day, ignore_booking_id, minimum_notice)
        .await?
        .contains(&start))
}

pub async fn is_open() -> laravel::Result<bool> {
    RecordType::query().filter(RecordType::bookable.eq(true)).exists().await
}

pub fn duration(record: &Record) -> i64 {
    let Some(value) = record.data.as_ref().and_then(|data| data.get(DURATION_FIELD)) else {
        return 0;
    };
    if !is_numeric(value) {
        return 0;
    }
    let minutes = numeric(value).map_or(0, |minutes| minutes.trunc() as i64);

    if (5..=720).contains(&minutes) && minutes % 5 == 0 {
        minutes
    } else {
        0
    }
}

pub fn price(record: &Record) -> Option<String> {
    let value = record.data.as_ref()?.get(PRICE_FIELD)?;
    if !is_numeric(value) || numeric(value).is_none_or(|price| price <= 0.0) {
        return None;
    }

    Some(match value {
        Value::String(text) => text.trim().to_owned(),
        other => other.to_string(),
    })
}

pub fn charges_on_booking(record: &Record, settings: &SiteSettings) -> bool {
    let charges = match record.data.as_ref().and_then(|data| data.get(CHARGE_FIELD)) {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        Some(Value::String(text)) => matches!(text.trim().to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    };

    charges && stripe::configured(settings) && price(record).is_some()
}

pub fn location(record: &Record, locale: Option<&str>) -> String {
    let Some(value) = record.data.as_ref().and_then(|data| data.get(LOCATION_FIELD)) else {
        return String::new();
    };
    let value = match value {
        Value::Object(translations) => {
            let locale = locale.map_or_else(localization::current_locale, str::to_owned);
            translations
                .get(&locale)
                .or_else(|| translations.get(&localization::default_locale()))
                .cloned()
                .unwrap_or(Value::Null)
        }
        other => other.clone(),
    };

    value.as_str().map(|text| text.trim().to_owned()).unwrap_or_default()
}

pub async fn is_bookable(record: &Record) -> laravel::Result<bool> {
    let Some(record_type) = RecordType::find(record.record_type_id).await? else {
        return Ok(false);
    };

    Ok(record_type.bookable && record.is_live_in_locale(None).await? && duration(record) > 0)
}

pub async fn services(record_ids: &[i64]) -> laravel::Result<Vec<Record>> {
    let types: Vec<i64> = RecordType::query()
        .filter(RecordType::bookable.eq(true))
        .get()
        .await?
        .into_iter()
        .map(|record_type| record_type.id)
        .collect();
    if types.is_empty() {
        return Ok(Vec::new());
    }
    let mut query = Record::query()
        .filter(Record::record_type_id.is_in(types))
        .filter(Record::published_in_locale(None).await?)
        .order_by(Record::id.asc());
    if !record_ids.is_empty() {
        query = query.filter(Record::id.is_in(record_ids.to_vec()));
    }
    let mut records = Vec::new();
    for record in query.get().await? {
        if is_bookable(&record).await? {
            records.push(record);
        }
    }
    if !record_ids.is_empty() {
        records.sort_by_key(|record| record_ids.iter().position(|id| *id == record.id));
    }

    Ok(records)
}

pub async fn service_location(booking: &Booking) -> laravel::Result<String> {
    let Some(record_id) = booking.record_id else {
        return Ok(String::new());
    };

    Ok(Record::find(record_id)
        .await?
        .map(|record| location(&record, Some(&booking.locale)))
        .unwrap_or_default())
}

async fn weekday_name(weekday: civil::Weekday) -> String {
    date_names::name(WEEKDAYS[(weekday.to_monday_one_offset() - 1) as usize]).await
}

async fn month_name(month: i8) -> String {
    date_names::name(MONTHS[(month - 1) as usize]).await
}

pub async fn format_day(instant: Timestamp, timezone: &str) -> String {
    let local = local_date(instant, timezone);
    let locale = localization::current_locale();
    let date = date_names::day_and_month(
        local.day().unsigned_abs().into(),
        &month_name(local.month()).await,
        &locale,
    );

    date_names::after_weekday(
        &weekday_name(local.weekday()).await,
        &date_names::with_year(&date, local.year(), &locale),
        &locale,
    )
}

pub async fn format_short_day(day: civil::Date) -> String {
    let locale = localization::current_locale();
    let weekday = date_names::name(SHORT_WEEKDAYS[(day.weekday().to_monday_one_offset() - 1) as usize]).await;
    let month = month_name(day.month()).await;

    if day_first(&locale) {
        let date = date_names::day_and_month(day.day().unsigned_abs().into(), &month, &locale);

        date_names::after_weekday(&weekday, &date, &locale)
    } else {
        format!("{weekday}, {month} {}", day.day())
    }
}

pub async fn format_month(day: civil::Date) -> String {
    let month = localization::upper_first(&month_name(day.month()).await);

    date_names::with_year(&month, day.year(), &localization::current_locale())
}

pub fn can_change(booking: &Booking, settings: &SiteSettings) -> bool {
    booking.status == crate::models::BookingStatus::Confirmed
        && booking.starts_at > laravel::now().timestamp() + BookingSettings(settings).cancel_cutoff_hours().hours()
}

pub fn valid_timezone(name: &str) -> bool {
    !name.is_empty() && named_zone(name).is_some()
}

pub fn twelve_hour(locale: &str) -> bool {
    locale == "en" || locale.starts_with("en-") || locale.starts_with("en_")
}

pub fn day_first(locale: &str) -> bool {
    !matches!(
        locale.replace('_', "-").to_ascii_lowercase().as_str(),
        "en" | "en-us" | "en-ca"
    )
}

pub fn time_of_day(hour: u32, minute: u32, locale: &str) -> String {
    if !twelve_hour(locale) {
        return format!("{hour:02}:{minute:02}");
    }

    let shown = match hour % 12 {
        0 => 12,
        hour => hour,
    };

    format!("{shown}:{minute:02} {}", if hour < 12 { "AM" } else { "PM" })
}

pub async fn long_date(year: i32, month: u32, day: u32, locale: &str) -> String {
    let month = date_names::name(MONTHS[(month - 1) as usize]).await;

    if day_first(locale) {
        date_names::with_year(&date_names::day_and_month(day, &month, locale), year, locale)
    } else {
        format!("{month} {day}, {year}")
    }
}

pub async fn format_date(instant: Timestamp, timezone: &str, locale: &str) -> String {
    let date = local_date(instant, timezone);

    long_date(
        date.year().into(),
        date.month().unsigned_abs().into(),
        date.day().unsigned_abs().into(),
        locale,
    )
    .await
}

pub fn format_clock(instant: Timestamp, timezone: &str, locale: &str) -> String {
    let local = instant.to_zoned_datetime(zone(timezone));

    time_of_day(
        local.hour().unsigned_abs().into(),
        local.minute().unsigned_abs().into(),
        locale,
    )
}

pub async fn format_time(instant: Timestamp, timezone: &str, locale: &str) -> String {
    format!(
        "{}, {}",
        format_day(instant, timezone).await,
        format_clock(instant, timezone, locale)
    )
}

pub fn site_url() -> String {
    laravel::config().app.url.trim_end_matches('/').to_owned()
}

pub async fn manage_url(booking: &Booking, query: &[(&str, &str)]) -> String {
    let path = localization::localized_url(&format!("/booking/manage/{}", booking.manage_token), &booking.locale).await;
    let query: Vec<String> = query
        .iter()
        .map(|(key, value)| format!("{key}={}", urlencoding(value)))
        .collect();

    if query.is_empty() {
        format!("{}{path}", site_url())
    } else {
        format!("{}{path}?{}", site_url(), query.join("&"))
    }
}

pub fn admin_url(booking: &Booking) -> String {
    format!("{}/admin/bookings/{}", site_url(), booking.id)
}

fn urlencoding(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
