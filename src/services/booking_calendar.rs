use laravel::time::Timestamp;

use crate::models::{Booking, BookingStatus};

pub fn for_customer(booking: &Booking, brand: &str, location: &str) -> String {
    let method = if booking.status == BookingStatus::Cancelled {
        "CANCEL"
    } else {
        "PUBLISH"
    };

    calendar(
        method,
        &[event(
            booking,
            &format!("{} · {brand}", booking.service_name),
            "",
            location,
        )],
        "",
    )
}

pub fn feed(bookings: &[Booking], brand: &str) -> String {
    let events: Vec<Vec<String>> = bookings
        .iter()
        .map(|booking| {
            let details: Vec<&str> = [&booking.name, &booking.email, &booking.phone, &booking.notes]
                .into_iter()
                .filter_map(|value| value.as_deref())
                .filter(|value| !value.is_empty())
                .collect();
            let summary = match booking.name.as_deref().filter(|name| !name.is_empty()) {
                Some(name) => format!("{} · {name}", booking.service_name),
                None => booking.service_name.clone(),
            };

            event(booking, &summary, &details.join("\n"), "")
        })
        .collect();

    calendar("PUBLISH", &events, brand)
}

fn calendar(method: &str, events: &[Vec<String>], name: &str) -> String {
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//Wire Up//Bookings//EN".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        format!("METHOD:{method}"),
    ];
    if !name.is_empty() {
        lines.push(format!("X-WR-CALNAME:{}", escape(name)));
    }
    lines.extend(events.iter().flatten().cloned());
    lines.push("END:VCALENDAR".to_owned());

    let folded: Vec<String> = lines.iter().map(|line| fold(line)).collect();

    format!("{}\r\n", folded.join("\r\n"))
}

fn event(booking: &Booking, summary: &str, description: &str, location: &str) -> Vec<String> {
    let host = laravel::http::client::reqwest::Url::parse(&laravel::config().app.url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "wire-up".to_owned());
    let mut lines = vec![
        "BEGIN:VEVENT".to_owned(),
        format!("UID:booking-{}@{host}", booking.reference),
        format!("DTSTAMP:{}", stamp(laravel::now().timestamp())),
        format!("DTSTART:{}", stamp(booking.starts_at)),
        format!("DTEND:{}", stamp(booking.ends_at)),
        format!("SEQUENCE:{}", booking.sequence),
        format!(
            "STATUS:{}",
            if booking.status == BookingStatus::Cancelled {
                "CANCELLED"
            } else {
                "CONFIRMED"
            }
        ),
        format!("SUMMARY:{}", escape(summary)),
    ];
    if !description.is_empty() {
        lines.push(format!("DESCRIPTION:{}", escape(description)));
    }
    if !location.is_empty() {
        lines.push(format!("LOCATION:{}", escape(location)));
    }
    lines.push("END:VEVENT".to_owned());

    lines
}

fn stamp(instant: Timestamp) -> String {
    instant.strftime("%Y%m%dT%H%M%SZ").to_string()
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace(['\r', '\n'], "\\n")
}

fn fold(line: &str) -> String {
    if line.chars().count() <= 75 {
        return line.to_owned();
    }
    let mut parts = Vec::new();
    let mut rest = line;
    let mut limit = 75;

    while rest.chars().count() > limit {
        let mut cut = limit.min(rest.len());
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        parts.push(&rest[..cut]);
        rest = &rest[cut..];
        limit = 74;
    }
    parts.push(rest);

    parts.join("\r\n ")
}
