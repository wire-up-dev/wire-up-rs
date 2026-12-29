use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Map, Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization::{t, t_with};
use crate::models::User;
use crate::services::bookings::{self, BookingSettings};
use crate::services::site_settings::SiteSettings;
use crate::services::{date_names, settings, viewer_clock};

pub const INTERVALS: [i64; 9] = [5, 10, 15, 20, 30, 45, 60, 90, 120];
pub const BUFFERS: [i64; 8] = [0, 5, 10, 15, 20, 30, 45, 60];

#[laravel::input]
#[validate(anyone)]
pub struct AvailabilityForm {
    timezone: Option<String>,
    #[serde(default)]
    hours: Map<String, Value>,
    #[serde(default)]
    interval: Value,
    #[serde(default)]
    buffer: Value,
    #[serde(default)]
    notice: Value,
    #[serde(default)]
    days_ahead: Value,
    #[serde(default)]
    cutoff: Value,
    #[serde(default)]
    reminder: Value,
    #[serde(default)]
    closed: Vec<Value>,
}

fn whole_number(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn is_start(value: &str) -> bool {
    let bytes = value.as_bytes();

    bytes.len() == 5
        && bytes[2] == b':'
        && matches!((bytes[0], bytes[1]), (b'0' | b'1', b'0'..=b'9') | (b'2', b'0'..=b'3'))
        && (b'0'..=b'5').contains(&bytes[3])
        && matches!(bytes[4], b'0' | b'5')
}

fn is_end(value: &str) -> bool {
    value == "24:00" || is_start(value)
}

fn is_date(value: &str) -> bool {
    value.len() == 10 && value.parse::<laravel::time::civil::Date>().is_ok()
}

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().trim().to_owned()
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let rules = BookingSettings(&settings);
    let saved = rules.hours();
    let hours: Map<String, Value> = (1..=7_u8)
        .map(|weekday| {
            let ranges: Vec<Value> = saved
                .get(&weekday)
                .map(|ranges| {
                    ranges
                        .iter()
                        .map(|range| json!({ "start": range.start, "end": range.end }))
                        .collect()
                })
                .unwrap_or_default();
            (weekday.to_string(), Value::Array(ranges))
        })
        .collect();
    let mut weekdays = Vec::new();
    for (index, name) in date_names::WEEKDAYS.iter().enumerate() {
        weekdays.push(json!({ "value": (index + 1).to_string(), "label": t(name).await }));
    }
    let token = rules.feed_token();
    let timezone = viewer_clock::zone_name()
        .filter(|_| !rules.availability_is_set())
        .unwrap_or_else(|| rules.timezone());

    Ok(inertia::render(
        "Settings/Bookings",
        props! {
            form => json!({
                "timezone": timezone,
                "hours": hours,
                "interval": rules.interval(),
                "buffer": rules.buffer(),
                "notice": rules.notice_minutes() / 60,
                "days_ahead": rules.days_ahead(),
                "cutoff": rules.cancel_cutoff_hours(),
                "reminder": rules.reminder_hours(),
                "closed": rules.closed_ranges(),
            }),
            weekdays => weekdays,
            timezones => laravel::time::tz::db().available().map(|name| name.to_string()).collect::<Vec<_>>(),
            intervals => INTERVALS,
            buffers => BUFFERS,
            feed_url => if token.is_empty() { String::new() } else { format!("{}/booking/feed/{token}.ics", bookings::site_url()) },
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

async fn number_error(errors: &mut InvalidInput, field: &str, value: &Value, min: i64, max: i64) -> i64 {
    match whole_number(value) {
        Some(number) if (min..=max).contains(&number) => number,
        _ => {
            errors.add(
                field,
                t_with(
                    "Enter a whole number from :min to :max.",
                    &[("min", &min.to_string()), ("max", &max.to_string())],
                )
                .await,
            );
            min
        }
    }
}

pub async fn update(auth: Auth<User>, form: ValidRequest<AvailabilityForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let mut errors = InvalidInput::new();
    let timezone = form.timezone.as_deref().unwrap_or_default().trim().to_owned();
    if !bookings::valid_timezone(&timezone) {
        errors.add("timezone", t("Select a time zone.").await);
    }

    let mut hours = Map::new();
    let mut backwards = None;
    for weekday in 1..=7_u8 {
        let key = weekday.to_string();
        let Some(Value::Array(ranges)) = form.hours.get(&key) else {
            continue;
        };
        let mut kept = Vec::new();
        for (index, range) in ranges.iter().enumerate() {
            let start = text(range.get("start"));
            let end = text(range.get("end"));
            if !is_start(&start) {
                errors.add(
                    format!("hours.{key}.{index}.start"),
                    t("Use a start time on a 5-minute step, like 09:00 or 09:15.").await,
                );
            }
            if !is_end(&end) {
                errors.add(
                    format!("hours.{key}.{index}.end"),
                    t("Use an end time on a 5-minute step, like 17:00, or 24:00 for midnight.").await,
                );
            } else if is_start(&start) && start >= end && backwards.is_none() {
                backwards = Some(format!("hours.{key}.{index}.end"));
            }
            kept.push(json!({ "start": start, "end": end }));
        }
        if !kept.is_empty() {
            hours.insert(key, Value::Array(kept));
        }
    }

    let interval = whole_number(&form.interval).filter(|minutes| INTERVALS.contains(minutes));
    if interval.is_none() {
        errors.add("interval", t("Select how often start times come.").await);
    }
    let buffer = whole_number(&form.buffer).filter(|minutes| BUFFERS.contains(minutes));
    if buffer.is_none() {
        errors.add("buffer", t("Select a break length.").await);
    }
    let notice = number_error(&mut errors, "notice", &form.notice, 0, 720).await;
    let days_ahead = number_error(&mut errors, "days_ahead", &form.days_ahead, 1, 365).await;
    let cutoff = number_error(&mut errors, "cutoff", &form.cutoff, 0, 720).await;
    let reminder = number_error(&mut errors, "reminder", &form.reminder, 0, 168).await;

    let mut closed = Vec::new();
    for (index, range) in form.closed.iter().enumerate() {
        let from = text(range.get("from"));
        let to = text(range.get("to"));
        if !is_date(&from) {
            errors.add(format!("closed.{index}.from"), t("Pick the first closed day.").await);
        }
        if !is_date(&to) {
            errors.add(format!("closed.{index}.to"), t("Pick the last closed day.").await);
        } else if is_date(&from) && to < from {
            errors.add(
                format!("closed.{index}.to"),
                t("The last closed day can’t be before the first.").await,
            );
        }
        closed.push(json!({ "from": from, "to": to }));
    }

    if errors.is_empty()
        && let Some(field) = backwards
    {
        errors.add(field, t("The end time must be after the start time.").await);
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    settings::update([
        ("booking_timezone".to_owned(), json!(timezone)),
        ("booking_hours".to_owned(), Value::Object(hours)),
        ("booking_interval".to_owned(), json!(interval)),
        ("booking_buffer".to_owned(), json!(buffer)),
        ("booking_notice_hours".to_owned(), json!(notice)),
        ("booking_days_ahead".to_owned(), json!(days_ahead)),
        ("booking_cancel_cutoff_hours".to_owned(), json!(cutoff)),
        ("booking_reminder_hours".to_owned(), json!(reminder)),
        ("booking_closed".to_owned(), Value::Array(closed)),
    ])
    .await?;

    Ok(Redirect::back().with(
        "toast",
        toast(t("Booking settings have been updated.").await, "success", None),
    ))
}

pub async fn new_feed_link(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    settings::update([("booking_feed_token".to_owned(), json!(laravel::str::random(48)))]).await?;

    Ok(Redirect::back().with(
        "toast",
        toast(
            t("New calendar link made. Subscribe to it again in your calendar app.").await,
            "success",
            None,
        ),
    ))
}
