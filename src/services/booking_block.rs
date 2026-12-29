use serde_json::{Map, Value, json};

use crate::localization::{self, OLDER_EMAIL, OLDER_LENGTH};
use crate::models::Record;
use crate::services::bookings::{self, BookingSettings};
use crate::services::site_forms::{self, escape, has_text, localized};
use crate::services::site_settings::SiteSettings;
use crate::services::turnstile;

const LABELS: [(&str, &str); 39] = [
    ("choose_service", "Choose a service"),
    ("change", "Change"),
    ("choose_time", "Choose a date and time"),
    ("pick_new_time", "Pick a new time"),
    ("previous_month", "Previous month"),
    ("next_month", "Next month"),
    ("no_times", "There are no free times this month."),
    ("times_shown_in", "Times are shown in"),
    ("change_timezone", "Change time zone"),
    ("your_information", "Your information"),
    ("name", "Name"),
    ("email", "Email"),
    ("phone", "Phone"),
    ("phone_optional", "Phone (optional)"),
    ("notes", "Anything we should know? (optional)"),
    ("next", "Next"),
    ("check", "Check the details, then book."),
    ("change_details", "Change details"),
    ("confirm", "Confirm your booking"),
    ("service", "Service"),
    ("date_time", "Date and time"),
    ("where", "Where"),
    ("price", "Price"),
    ("note", "Note"),
    ("leave_empty", "Leave this field empty"),
    ("manage", "Change or cancel this booking"),
    ("nothing", "There is nothing to book at the moment."),
    ("pick_first", "Pick a time first."),
    ("loading", "Loading…"),
    ("failed", "Something went wrong. Please try again."),
    ("move_here", "Move to this time"),
    ("keep", "Keep my booking"),
    ("move", "Move to another time"),
    ("cancel", "Cancel booking"),
    ("name_attribute", "name"),
    ("email_attribute", "email"),
    ("phone_attribute", "phone"),
    ("booking", "Booking…"),
    ("moving", "Moving…"),
];

pub async fn labels() -> Value {
    let mut labels = Map::new();
    for (key, text) in LABELS {
        labels.insert(key.to_owned(), Value::String(localization::t(text).await));
    }
    for (key, line, older) in [
        (
            "invalid_email",
            "Enter a valid email address, such as name@example.com.",
            OLDER_EMAIL,
        ),
        ("too_long", "Use :max characters or fewer.", OLDER_LENGTH),
    ] {
        let message = localization::t_or_older(line, older, &[]).await;
        labels.insert(key.to_owned(), Value::String(message));
    }
    for key in ["name", "email", "phone"] {
        let message = site_forms::missing(key, &localization::t(key).await).await;
        labels.insert(format!("{key}_missing"), Value::String(message));
    }

    Value::Object(labels)
}

pub fn phone_mode(content: &Value) -> &'static str {
    match content.get("phone").and_then(Value::as_str) {
        Some("off") => "off",
        Some("required") => "required",
        _ => "optional",
    }
}

pub fn record_ids(content: &Value) -> Vec<i64> {
    content
        .get("recordIds")
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(|id| id.as_i64().or_else(|| id.as_str().and_then(|id| id.parse().ok())))
                .collect()
        })
        .unwrap_or_default()
}

async fn service(record: &Record, settings: &SiteSettings, show_prices: bool) -> laravel::Result<Value> {
    let price = match bookings::price(record) {
        Some(price) if show_prices => settings.local_money(&Value::String(price)).await?,
        _ => String::new(),
    };

    let charges = bookings::charges_on_booking(record, settings);
    let charge_price = match bookings::price(record) {
        Some(price) if charges => settings.local_money(&Value::String(price)).await?,
        _ => String::new(),
    };

    Ok(json!({
        "id": record.id,
        "charges": charges,
        "charge_price": charge_price,
        "title": record.display_heading().await?,
        "duration": localization::t_with(":count min", &[("count", &bookings::duration(record).to_string())]).await,
        "price": price,
        "excerpt": record.display_excerpt(160).await?,
        "location": bookings::location(record, None),
    }))
}

pub async fn data(block_id: i64, content: &Value, member: Option<&(String, String)>) -> laravel::Result<Value> {
    let settings = SiteSettings::current().await?;
    let show_prices = content.get("showPrices") != Some(&Value::Bool(false));
    let mut services = Vec::new();
    for record in bookings::services(&record_ids(content)).await? {
        services.push(service(&record, &settings, show_prices).await?);
    }
    let submit = localized(content, "submitText");
    let success = localized(content, "successMessage");
    let base = format!("/booking/{block_id}");

    Ok(json!({
        "heading": localized(content, "heading"),
        "intro": localized(content, "intro"),
        "centered": content.get("align").and_then(Value::as_str) == Some("center"),
        "props": {
            "slots_url": localization::url(&format!("{base}/slots")).await,
            "book_url": localization::url(&base).await,
            "services": services,
            "phone": phone_mode(content),
            "pay": if has_text(&submit) { submit.clone() } else { localization::t("Continue to payment").await },
            "submit": if has_text(&submit) { submit } else { localization::t("Book now").await },
            "success": if has_text(&success) {
                success
            } else {
                format!("<p>{}</p>", escape(&localization::t("You are booked in. We have sent the details to your email.").await))
            },
            "started": site_forms::page_started_token(),
            "turnstile": turnstile::enabled(&settings).then(|| turnstile::site_key(&settings)),
            "name": member.map(|(name, _)| name.clone()).unwrap_or_default(),
            "email": member.map(|(_, email)| email.clone()).unwrap_or_default(),
            "site_timezone": BookingSettings(&settings).timezone(),
            "labels": labels().await,
        },
    }))
}
