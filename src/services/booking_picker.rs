use std::collections::BTreeMap;

use laravel::time::{ToSpan, civil};
use serde_json::{Value, json};

use crate::localization;
use crate::services::bookings::{self, BookingSettings};
use crate::services::site_settings::SiteSettings;

pub struct MonthRequest<'a> {
    pub duration: i64,
    pub month: Option<&'a str>,
    pub timezone: Option<&'a str>,
    pub ignore_booking_id: Option<i64>,
    pub minimum_notice: i64,
}

fn month_start(month: &str) -> Option<civil::Date> {
    let (year, number) = month.split_once('-')?;
    if year.len() != 4 || number.len() != 2 {
        return None;
    }

    civil::Date::new(year.parse().ok()?, number.parse().ok()?, 1).ok()
}

fn month_key(day: civil::Date) -> String {
    format!("{:04}-{:02}", day.year(), day.month())
}

pub fn visitor_timezone(timezone: Option<&str>, settings: &SiteSettings) -> String {
    match timezone {
        Some(zone) if bookings::valid_timezone(zone) => zone.to_owned(),
        _ => BookingSettings(settings).timezone(),
    }
}

async fn month_slots(
    request: &MonthRequest<'_>,
    month: civil::Date,
    zone: &str,
) -> laravel::Result<BTreeMap<civil::Date, Vec<laravel::time::Timestamp>>> {
    let from = month.saturating_sub(2.days()).to_string();
    let until = month.last_of_month().saturating_add(2.days()).to_string();
    let key = month_key(month);
    let mut grouped: BTreeMap<civil::Date, Vec<laravel::time::Timestamp>> = BTreeMap::new();

    for slot in bookings::slots(
        request.duration,
        &from,
        &until,
        request.ignore_booking_id,
        request.minimum_notice,
    )
    .await?
    {
        let local = bookings::local_date(slot, zone);
        if month_key(local) == key {
            grouped.entry(local).or_default().push(slot);
        }
    }

    Ok(grouped)
}

pub async fn month(request: MonthRequest<'_>) -> laravel::Result<Value> {
    let settings = SiteSettings::current().await?;
    let rules = BookingSettings(&settings);
    let zone = visitor_timezone(request.timezone, &settings);
    let now = laravel::now().timestamp();
    let today = bookings::local_date(now, &zone);
    let first = today.first_of_month();
    let last = today
        .checked_add(rules.days_ahead().days())
        .unwrap_or(today)
        .first_of_month();
    let asked = request.month.and_then(month_start);
    let mut month = asked.unwrap_or(first).clamp(first, last);
    let mut slots = month_slots(&request, month, &zone).await?;

    if asked.is_none() {
        while slots.is_empty() && month < last {
            month = month.checked_add(1.month()).unwrap_or(last);
            slots = month_slots(&request, month, &zone).await?;
        }
    }

    let locale = localization::current_locale();
    let mut days = Vec::new();
    for (day, times) in slots {
        let times: Vec<Value> = times
            .into_iter()
            .map(|slot| {
                json!({
                    "value": slot.strftime("%Y-%m-%dT%H:%M:%SZ").to_string(),
                    "label": bookings::format_clock(slot, &zone, &locale),
                })
            })
            .collect();
        days.push(json!({
            "date": day.to_string(),
            "label": bookings::format_short_day(day).await,
            "times": times,
        }));
    }

    Ok(json!({
        "month": month_key(month),
        "label": bookings::format_month(month).await,
        "can_go_back": month > first,
        "can_go_forward": month < last,
        "timezone": zone,
        "days": days,
    }))
}

pub fn chosen_start(value: &str) -> Option<laravel::time::Timestamp> {
    value.parse().ok()
}
