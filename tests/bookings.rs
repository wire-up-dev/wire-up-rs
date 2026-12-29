use std::collections::{BTreeMap, HashSet};

use app::jobs::PostBookingToSlack;
use app::localization;
use app::models::{
    Activity, Booking, BookingActor, BookingClaim, BookingStatus, Locale, Order, OrderStatus, Record, RecordType,
    Webhook, WebhookDelivery,
};
use app::services::booking_actions::{self, BookingDetails};
use app::services::booking_calendar;
use app::services::booking_messages::{self, Alert, BookingAlert, BookingUpdate, Update};
use app::services::booking_picker::{self, MonthRequest};
use app::services::bookings::{self, BookingSettings, Closed, Range, Rules};
use app::services::settings;
use app::services::site_settings::SiteSettings;
use app::services::webhooks::{self, WebhookEvent};
use laravel::db::Json;
use laravel::http::client;
use laravel::mail;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

fn at(time: &str) -> Timestamp {
    format!("{}:00Z", time.replace(' ', "T")).parse().unwrap()
}

fn clock(slots: &[Timestamp]) -> Vec<String> {
    slots
        .iter()
        .map(|slot| slot.strftime("%Y-%m-%d %H:%M").to_string())
        .collect()
}

fn range(start: &str, end: &str) -> Range {
    Range {
        start: start.to_owned(),
        end: end.to_owned(),
    }
}

fn rules() -> Rules {
    Rules {
        timezone: "UTC".to_owned(),
        hours: (1..=5)
            .map(|weekday| (weekday, vec![range("09:00", "12:00")]))
            .collect(),
        interval: 60,
        buffer: 0,
        notice: 0,
        days_ahead: 60,
        closed: Vec::new(),
    }
}

fn sunday(timezone: &str, interval: i64, ranges: Vec<Range>) -> Rules {
    Rules {
        timezone: timezone.to_owned(),
        hours: BTreeMap::from([(7, ranges)]),
        interval,
        ..rules()
    }
}

fn monday(timezone: &str, interval: i64, ranges: Vec<Range>) -> Rules {
    Rules {
        timezone: timezone.to_owned(),
        hours: BTreeMap::from([(1, ranges)]),
        interval,
        ..rules()
    }
}

fn compute(rules: &Rules, duration: i64, from: &str, to: &str, now: &str) -> Vec<String> {
    clock(&bookings::compute(rules, duration, from, to, &HashSet::new(), at(now)))
}

fn time_error(error: &laravel::Error) -> String {
    error
        .downcast_ref::<InvalidInput>()
        .and_then(|errors| errors.errors().get("time"))
        .and_then(|messages| messages.first())
        .cloned()
        .unwrap_or_default()
}

async fn open_booking_hours(overrides: Value) {
    let every_day: serde_json::Map<String, Value> = (1..=7)
        .map(|weekday| (weekday.to_string(), json!([{ "start": "09:00", "end": "17:00" }])))
        .collect();
    let mut values = json!({
        "booking_timezone": "UTC",
        "booking_hours": every_day,
        "booking_interval": 60,
        "booking_buffer": 0,
        "booking_notice_hours": 0,
        "booking_days_ahead": 60,
        "booking_reminder_hours": 24,
    });
    for (key, value) in overrides.as_object().unwrap() {
        values[key] = value.clone();
    }
    settings::set(values.as_object().unwrap().clone()).await.unwrap();
}

async fn bookable_service(data: Value) -> Record {
    let record_type = match RecordType::query()
        .filter(RecordType::bookable.eq(true))
        .first()
        .await
        .unwrap()
    {
        Some(record_type) => record_type,
        None => RecordType::factory()
            .state(|record_type, _| record_type.key("services".to_owned()).bookable(true))
            .create()
            .await
            .unwrap(),
    };
    let mut fields = json!({ "duration_minutes": 60 });
    for (key, value) in data.as_object().unwrap() {
        fields[key] = value.clone();
    }

    Record::factory()
        .published()
        .state(move |record, _| record.record_type_id(record_type.id).data(Some(fields.clone())))
        .create()
        .await
        .unwrap()
}

async fn configure_mail() {
    settings::set([
        ("mail_host".to_owned(), json!("smtp.acme.test")),
        ("mail_username".to_owned(), json!("postmaster")),
        ("mail_password".to_owned(), json!("secret-12345678")),
        ("mail_from_address".to_owned(), json!("bookings@acme.test")),
    ])
    .await
    .unwrap();
}

async fn booking_at(start: &str, minutes: u32) -> Booking {
    Booking::factory().starting(at(start), minutes).create().await.unwrap()
}

#[test]
fn offers_each_start_time_within_the_weekly_hours_and_none_at_the_weekend() {
    let slots = compute(&rules(), 60, "2026-11-16", "2026-11-22", "2026-11-16 00:00");

    assert_eq!(slots.len(), 15);
    assert_eq!(slots[0], "2026-11-16 09:00");
    assert_eq!(slots[14], "2026-11-20 11:00");
}

#[test]
fn steps_by_the_interval_even_when_sessions_are_longer() {
    let rules = Rules {
        interval: 30,
        ..rules()
    };

    assert_eq!(
        compute(&rules, 60, "2026-11-16", "2026-11-16", "2026-11-16 00:00"),
        [
            "2026-11-16 09:00",
            "2026-11-16 09:30",
            "2026-11-16 10:00",
            "2026-11-16 10:30",
            "2026-11-16 11:00"
        ]
    );
}

#[test]
fn leaves_out_times_inside_the_notice_period_and_beyond_the_horizon() {
    let now = "2026-11-16 10:30";

    assert_eq!(
        compute(&rules(), 60, "2026-11-16", "2026-11-16", now),
        ["2026-11-16 11:00"]
    );
    assert!(compute(&Rules { notice: 60, ..rules() }, 60, "2026-11-16", "2026-11-16", now).is_empty());
    assert_eq!(
        compute(
            &Rules {
                days_ahead: 1,
                ..rules()
            },
            60,
            "2026-11-01",
            "2026-11-30",
            now
        ),
        [
            "2026-11-16 11:00",
            "2026-11-17 09:00",
            "2026-11-17 10:00",
            "2026-11-17 11:00"
        ]
    );
}

#[test]
fn skips_closed_days_and_taken_time_keeping_the_buffer_clear() {
    let taken: HashSet<i64> = BookingClaim::cells_for(at("2026-11-18 10:00"), 60)
        .iter()
        .map(|cell| cell.as_second())
        .collect();
    let rules = Rules {
        buffer: 15,
        closed: vec![Closed {
            from: "2026-11-17".to_owned(),
            to: "2026-11-17".to_owned(),
        }],
        ..rules()
    };

    assert_eq!(
        clock(&bookings::compute(
            &rules,
            60,
            "2026-11-17",
            "2026-11-18",
            &taken,
            at("2026-11-16 00:00")
        )),
        ["2026-11-18 11:00"]
    );
}

#[test]
fn handles_the_hours_london_skips_and_repeats() {
    assert_eq!(
        compute(
            &sunday("Europe/London", 30, vec![range("00:00", "04:00")]),
            30,
            "2026-03-29",
            "2026-03-29",
            "2026-03-20 00:00"
        ),
        [
            "2026-03-29 00:00",
            "2026-03-29 00:30",
            "2026-03-29 01:00",
            "2026-03-29 01:30",
            "2026-03-29 02:00",
            "2026-03-29 02:30"
        ]
    );
    assert_eq!(
        compute(
            &sunday("Europe/London", 60, vec![range("00:00", "03:00")]),
            60,
            "2026-10-25",
            "2026-10-25",
            "2026-10-20 00:00"
        ),
        ["2026-10-24 23:00", "2026-10-25 01:00", "2026-10-25 02:00"]
    );
    assert_eq!(
        compute(
            &sunday("Europe/London", 30, vec![range("00:00", "01:30")]),
            30,
            "2026-03-29",
            "2026-03-29",
            "2026-03-20 00:00"
        ),
        ["2026-03-29 00:00", "2026-03-29 00:30"]
    );
    assert_eq!(
        compute(
            &sunday("Europe/London", 30, vec![range("00:00", "03:00")]),
            120,
            "2026-03-29",
            "2026-03-29",
            "2026-03-20 00:00"
        ),
        ["2026-03-29 00:00"]
    );
}

#[test]
fn places_local_hours_correctly_in_zones_with_odd_offsets() {
    for (timezone, expected) in [
        ("Asia/Kathmandu", ["2026-11-16 03:15", "2026-11-16 03:45"]),
        ("America/New_York", ["2026-11-16 14:00", "2026-11-16 14:30"]),
    ] {
        assert_eq!(
            compute(
                &monday(timezone, 30, vec![range("09:00", "10:00")]),
                30,
                "2026-11-16",
                "2026-11-16",
                "2026-11-10 00:00"
            ),
            expected
        );
    }
}

#[test]
fn starts_slots_at_the_named_minutes_in_time_order_until_midnight() {
    let at_midnight = monday("UTC", 60, vec![range("23:00", "24:00")]);
    let odd_minutes = monday("UTC", 20, vec![range("09:45", "10:45"), range("13:50", "14:30")]);
    let out_of_order = monday("UTC", 60, vec![range("14:00", "16:00"), range("09:00", "11:00")]);

    assert_eq!(
        compute(&at_midnight, 60, "2026-11-16", "2026-11-16", "2026-11-10 00:00"),
        ["2026-11-16 23:00"]
    );
    assert_eq!(
        compute(&odd_minutes, 20, "2026-11-16", "2026-11-16", "2026-11-10 00:00"),
        [
            "2026-11-16 09:45",
            "2026-11-16 10:05",
            "2026-11-16 10:25",
            "2026-11-16 13:50",
            "2026-11-16 14:10"
        ]
    );
    assert_eq!(
        compute(&out_of_order, 60, "2026-11-16", "2026-11-16", "2026-11-10 00:00"),
        [
            "2026-11-16 09:00",
            "2026-11-16 10:00",
            "2026-11-16 14:00",
            "2026-11-16 15:00"
        ]
    );
    assert_eq!(
        compute(
            &Rules { notice: 60, ..rules() },
            60,
            "2026-11-16",
            "2026-11-16",
            "2026-11-16 09:00"
        ),
        ["2026-11-16 10:00", "2026-11-16 11:00"]
    );
}

#[laravel::test]
async fn starts_from_sensible_defaults_and_ignores_nonsense(_app: Application) {
    let current = SiteSettings::current().await.unwrap();
    let saved = BookingSettings(&current);

    assert_eq!(saved.timezone(), "UTC");
    assert_eq!(saved.hours(), bookings::default_hours());
    assert_eq!(
        (
            saved.interval(),
            saved.buffer(),
            saved.notice_minutes(),
            saved.days_ahead()
        ),
        (30, 0, 1440, 60)
    );
    assert_eq!((saved.cancel_cutoff_hours(), saved.reminder_hours()), (24, 24));
    assert!(saved.closed_ranges().is_empty());
    assert!(saved.feed_token().is_empty());
    assert!(!saved.availability_is_set());
    assert!(!bookings::is_open().await.unwrap());

    settings::set([
        ("booking_timezone".to_owned(), json!("Mars/Olympus")),
        (
            "booking_hours".to_owned(),
            json!({
                "1": [{ "start": "09:00", "end": "12:00" }, { "start": "13:00", "end": "24:00" }],
                "2": [{ "start": "12:00", "end": "09:00" }, { "start": "09:03", "end": "10:00" }, "nonsense"],
                "3": "closed",
            }),
        ),
        ("booking_interval".to_owned(), json!(7)),
        ("booking_buffer".to_owned(), json!(1000)),
        ("booking_notice_hours".to_owned(), json!("soon")),
        (
            "booking_closed".to_owned(),
            json!([
                { "from": "2026-12-24", "to": "2026-12-26" },
                { "from": "2026-12-31", "to": "2026-12-01" },
                { "from": "2026-02-30" },
                "x",
            ]),
        ),
    ])
    .await
    .unwrap();
    let current = SiteSettings::current().await.unwrap();
    let saved = BookingSettings(&current);

    assert_eq!(saved.timezone(), "UTC");
    assert_eq!(
        saved.hours(),
        BTreeMap::from([(1, vec![range("09:00", "12:00"), range("13:00", "24:00")])])
    );
    assert_eq!(
        (saved.interval(), saved.buffer(), saved.notice_minutes()),
        (30, 0, 1440)
    );
    assert_eq!(
        saved.closed_ranges(),
        [
            Closed {
                from: "2026-12-24".to_owned(),
                to: "2026-12-26".to_owned()
            },
            Closed {
                from: "2026-12-31".to_owned(),
                to: "2026-12-31".to_owned()
            },
        ]
    );

    settings::set([("booking_hours".to_owned(), json!("nope"))])
        .await
        .unwrap();
    let current = SiteSettings::current().await.unwrap();
    assert_eq!(BookingSettings(&current).hours(), bookings::default_hours());
}

#[laravel::test]
async fn reads_a_service_length_price_and_place_from_the_record(_app: Application) {
    let service = bookable_service(json!({
        "current_price": "80",
        "charge_when_booking": true,
        "booking_location": { "en": "Zoom", "nl": "Online" },
    }))
    .await;

    assert_eq!(bookings::duration(&service), 60);
    assert_eq!(bookings::price(&service).as_deref(), Some("80"));
    assert!(!bookings::charges_on_booking(
        &service,
        &SiteSettings::current().await.unwrap()
    ));
    assert_eq!(bookings::location(&service, None), "Zoom");
    assert_eq!(bookings::location(&service, Some("nl")), "Online");
    assert_eq!(bookings::location(&service, Some("fr")), "Zoom");
    assert!(bookings::is_bookable(&service).await.unwrap());

    for broken in [json!("long"), json!(7), json!(900)] {
        let record = bookable_service(json!({ "duration_minutes": broken })).await;
        assert_eq!(bookings::duration(&record), 0);
    }
    let plain = bookable_service(json!({ "current_price": "0", "booking_location": 12 })).await;
    assert_eq!(bookings::price(&plain), None);
    assert_eq!(bookings::location(&plain, None), "");
}

#[laravel::test]
async fn offers_only_published_bookable_services_in_the_order_chosen(_app: Application) {
    let first = bookable_service(json!({ "heading": { "en": "First" } })).await;
    let second = bookable_service(json!({ "heading": { "en": "Second" } })).await;
    bookable_service(json!({ "duration_minutes": 0 })).await;
    let services_type = RecordType::query()
        .filter(RecordType::bookable.eq(true))
        .sole()
        .await
        .unwrap();
    Record::factory()
        .state(move |record, _| {
            record
                .record_type_id(services_type.id)
                .data(Some(json!({ "duration_minutes": 60 })))
        })
        .create()
        .await
        .unwrap();

    let ids = |records: Vec<Record>| records.iter().map(|record| record.id).collect::<Vec<_>>();
    assert_eq!(ids(bookings::services(&[]).await.unwrap()), [first.id, second.id]);
    assert_eq!(
        ids(bookings::services(&[second.id, first.id]).await.unwrap()),
        [second.id, first.id]
    );
    assert!(bookings::is_open().await.unwrap());
}

#[laravel::test]
async fn leaves_taken_time_out_except_for_the_booking_being_moved(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours(json!({})).await;
    let booking = booking_at("2026-11-17 10:00", 60).await;
    booking_actions::claim(&booking).await.unwrap();

    let times = |slots: Vec<Timestamp>| -> Vec<String> {
        slots.iter().map(|slot| slot.strftime("%H:%M").to_string()).collect()
    };
    let free = times(bookings::slots(60, "2026-11-17", "2026-11-17", None, 0).await.unwrap());
    assert!(!free.contains(&"10:00".to_owned()));
    assert!(free.contains(&"09:00".to_owned()) && free.contains(&"11:00".to_owned()));
    assert!(
        times(
            bookings::slots(60, "2026-11-17", "2026-11-17", Some(booking.id), 0)
                .await
                .unwrap()
        )
        .contains(&"10:00".to_owned())
    );
    assert!(
        bookings::slots(0, "2026-11-17", "2026-11-17", None, 0)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(bookings::is_offered(60, at("2026-11-17 11:00"), None, 0).await.unwrap());
    assert!(!bookings::is_offered(60, at("2026-11-17 10:00"), None, 0).await.unwrap());
    assert!(
        !bookings::is_offered(60, at("2026-11-17 08:00"), None, 60 * 24 * 7)
            .await
            .unwrap()
    );

    let current = SiteSettings::current().await.unwrap();
    assert_eq!(BookingSettings(&current).rules(0).notice, 0);
    assert_eq!(BookingSettings(&current).rules(35).notice, 35);
    open_booking_hours(json!({ "booking_notice_hours": 2 })).await;
    let current = SiteSettings::current().await.unwrap();
    assert_eq!(BookingSettings(&current).rules(35).notice, 120);
}

#[laravel::test]
async fn offers_a_slot_right_now_and_keeps_the_buffer_clear_past_midnight(app: Application) {
    app.travel_to(at("2026-11-16 09:00"));
    open_booking_hours(json!({})).await;
    assert_eq!(
        clock(&bookings::slots(60, "2026-11-16", "2026-11-16", None, 0).await.unwrap())[0],
        "2026-11-16 09:00"
    );
    assert!(bookings::is_offered(60, at("2026-11-16 09:00"), None, 0).await.unwrap());

    open_booking_hours(json!({
        "booking_buffer": 15,
        "booking_hours": { "2": [{ "start": "23:00", "end": "24:00" }] },
    }))
    .await;
    assert!(bookings::is_offered(60, at("2026-11-17 23:00"), None, 0).await.unwrap());
    let next = booking_at("2026-11-18 00:05", 60).await;
    booking_actions::claim(&next).await.unwrap();
    assert!(!bookings::is_offered(60, at("2026-11-17 23:00"), None, 0).await.unwrap());
}

#[laravel::test]
async fn writes_times_in_the_readers_zone_and_links_to_their_language(_app: Application) {
    update!(Locale::query().filter(Locale::code.eq("nl")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    let booking = create!(Booking::factory() {
        locale: "nl",
        starts_at: at("2026-11-20 15:00"),
        ends_at: at("2026-11-20 16:00"),
    })
    .await
    .unwrap();

    assert_eq!(
        bookings::format_time(booking.starts_at, "America/New_York", "en").await,
        "Friday 20 November 2026, 10:00 AM"
    );
    assert_eq!(
        bookings::format_clock(booking.starts_at, "Europe/Amsterdam", "nl"),
        "16:00"
    );
    assert!(
        bookings::manage_url(&booking, &[])
            .await
            .ends_with(&format!("/nl/booking/manage/{}", booking.manage_token))
    );
    assert!(
        bookings::manage_url(&booking, &[("cancelled", "1")])
            .await
            .ends_with("?cancelled=1")
    );
    assert_eq!(bookings::service_location(&booking).await.unwrap(), "");
}

#[laravel::test]
async fn lets_only_one_booking_hold_any_five_minutes(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours(json!({ "booking_buffer": 15 })).await;
    let first = Booking::factory()
        .starting(at("2026-11-18 10:00"), 60)
        .state(|booking, _| booking.buffer_minutes(15_u32))
        .create()
        .await
        .unwrap();
    booking_actions::claim(&first).await.unwrap();
    let overlapping = booking_at("2026-11-18 11:10", 30).await;
    let after = booking_at("2026-11-18 11:15", 30).await;

    let error = booking_actions::claim(&overlapping).await.unwrap_err();
    assert_eq!(time_error(&error), "That time was just taken. Please pick another.");
    booking_actions::claim(&after).await.unwrap();
    assert_eq!(first.claim_count().await.unwrap(), 15);
    assert_eq!(overlapping.claim_count().await.unwrap(), 0);
    assert_eq!(after.claim_count().await.unwrap(), 6);
}

#[laravel::test]
async fn keeps_the_owner_from_double_booking_and_refuses_unoffered_times(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours(json!({ "booking_buffer": 15 })).await;
    let owner = |start: &str, duration: i64, name: Option<&str>| {
        let start = at(start);
        let details = BookingDetails {
            duration,
            service_name: name.map(str::to_owned),
            ..BookingDetails::default()
        };
        async move { booking_actions::create(None, start, details, None, BookingActor::Owner).await }
    };

    let dentist = owner("2026-11-18 20:00", 60, Some("Dentist")).await.unwrap();
    assert_eq!(dentist.service_name, "Dentist");
    assert_eq!(dentist.buffer_minutes, 15);
    assert_eq!(
        time_error(&owner("2026-11-18 20:30", 30, None).await.unwrap_err()),
        "That time was just taken. Please pick another."
    );
    assert!(owner("2026-11-18 21:03", 30, None).await.is_err());
    assert!(owner("2026-11-18 22:00", 0, None).await.is_err());
    assert_eq!(Booking::query().count().await.unwrap(), 1);
    assert_eq!(Activity::query().count().await.unwrap(), 1);

    let service = bookable_service(json!({})).await;
    let error = booking_actions::create(
        Some(&service),
        at("2026-11-18 20:00"),
        BookingDetails::default(),
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap_err();
    assert_eq!(time_error(&error), "That time is no longer available.");
}

#[laravel::test]
async fn a_visitor_books_moves_and_cancels_with_emails_webhooks_and_alerts(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours(json!({})).await;
    configure_mail().await;
    settings::set([
        ("contact_email".to_owned(), json!("owner@acme.test")),
        (
            "slack_webhook_url".to_owned(),
            json!("https://93.184.216.34/services/T/B/x"),
        ),
    ])
    .await
    .unwrap();
    let mail = mail::fake();
    let queue = queue::fake();
    create!(Webhook::factory() {
        name: "CRM",
        url: "https://93.184.216.34/hooks/crm",
        secret: webhooks::encrypted_secret("whsec_bookings").unwrap(),
        events: Json(vec!["booking.confirmed".to_owned(), "booking.cancelled".to_owned()]),
        active: true,
    })
    .await
    .unwrap();
    let service = bookable_service(json!({ "heading": { "en": "Intro call" } })).await;

    let booking = booking_actions::create(
        Some(&service),
        at("2026-11-18 10:00"),
        BookingDetails {
            name: Some("Ada Lovelace".to_owned()),
            email: Some(" Ada@Example.com ".to_owned()),
            ..BookingDetails::default()
        },
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap();
    assert_eq!(booking.email.as_deref(), Some("ada@example.com"));
    assert_eq!(booking.service_name, "Intro call");
    assert_eq!(booking.status, BookingStatus::Confirmed);
    assert_eq!(booking.ends_at, at("2026-11-18 11:00"));
    assert_eq!(booking.reminded_at, None);
    assert_eq!(booking.claim_count().await.unwrap(), 12);
    mail.assert_queued_where::<BookingUpdate>(|email| {
        email.has_to("ada@example.com")
            && email.subject() == "Your booking is confirmed: Intro call"
            && email.attachments().len() == 1
    });
    mail.assert_queued_where::<BookingAlert>(|email| {
        email.has_to("owner@acme.test") && email.subject() == "New booking from Ada Lovelace"
    });
    queue.assert_pushed_where::<PostBookingToSlack>(|job| {
        job.job().booking_id == booking.id && job.job().kind == Alert::New
    });

    let moved = booking_actions::reschedule(&booking, at("2026-11-18 14:00"), BookingActor::Customer)
        .await
        .unwrap();
    assert_eq!((moved.starts_at, moved.sequence), (at("2026-11-18 14:00"), 1));
    assert!(bookings::is_offered(60, at("2026-11-18 10:00"), None, 0).await.unwrap());
    assert!(!bookings::is_offered(60, at("2026-11-18 14:00"), None, 0).await.unwrap());
    mail.assert_queued_where::<BookingUpdate>(|email| email.subject() == "Your booking has moved: Intro call");
    let stale = booking_actions::reschedule(&booking, at("2026-11-18 15:00"), BookingActor::Customer)
        .await
        .unwrap_err();
    assert_eq!(time_error(&stale), "This booking can no longer be moved.");

    assert!(booking_actions::cancel(&moved, BookingActor::Customer).await.unwrap());
    assert!(!booking_actions::cancel(&moved, BookingActor::Customer).await.unwrap());
    let cancelled = Booking::find(booking.id).await.unwrap().unwrap();
    assert_eq!(cancelled.status, BookingStatus::Cancelled);
    assert_eq!(cancelled.cancelled_by, Some(BookingActor::Customer));
    assert_eq!(cancelled.sequence, 2);
    assert_eq!(cancelled.claim_count().await.unwrap(), 0);
    mail.assert_queued_where::<BookingAlert>(|email| email.subject() == "Ada Lovelace cancelled their booking");
    mail.assert_queued_where::<BookingUpdate>(|email| {
        email.subject() == "Your booking is cancelled: Intro call"
            && email.html().is_some_and(|html| !html.contains("/booking/manage/"))
    });

    let events: Vec<String> = WebhookDelivery::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|delivery| delivery.event)
        .collect();
    assert_eq!(events, ["booking.confirmed", "booking.cancelled"]);
    let payload = WebhookDelivery::query().first().await.unwrap().unwrap().payload;
    assert_eq!(payload["data"]["reference"], json!(booking.reference));
    assert_eq!(payload["data"]["customer"]["name"], json!("Ada Lovelace"));
    assert!(
        payload["data"]["admin_url"]
            .as_str()
            .unwrap()
            .ends_with(&format!("/admin/bookings/{}", booking.id))
    );
    assert_eq!(Activity::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn owner_changes_are_logged_instead_of_alerted(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours(json!({})).await;
    let queue = queue::fake();
    let booking = booking_at("2026-11-18 10:00", 60).await;
    booking_actions::claim(&booking).await.unwrap();

    booking_actions::reschedule(&booking, at("2026-11-18 22:00"), BookingActor::Owner)
        .await
        .unwrap();
    let moved = Booking::find(booking.id).await.unwrap().unwrap();
    booking_actions::cancel(&moved, BookingActor::Owner).await.unwrap();

    let activity: Vec<(String, Option<String>)> = Activity::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|entry| (entry.event, entry.subject_label))
        .collect();
    assert_eq!(
        activity,
        [
            ("booking.rescheduled".to_owned(), Some(booking.reference.clone())),
            ("booking.cancelled".to_owned(), Some(booking.reference.clone())),
        ]
    );
    queue.assert_not_pushed::<PostBookingToSlack>();

    let cancelled = Booking::find(booking.id).await.unwrap().unwrap();
    assert!(cancelled.can_be_deleted().await);
    assert!(booking_actions::delete(&cancelled).await.unwrap());
    assert!(Booking::find(booking.id).await.unwrap().is_none());
}

#[laravel::test]
async fn reminds_visitors_once_inside_the_reminder_window(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours(json!({})).await;
    configure_mail().await;
    let mail = mail::fake();
    let soon = booking_at("2026-11-17 07:00", 60).await;
    let later = booking_at("2026-11-19 07:00", 60).await;
    Booking::factory()
        .starting(at("2026-11-16 12:00"), 60)
        .cancelled()
        .create()
        .await
        .unwrap();
    create!(Booking::factory() {
        email: None::<String>,
        starts_at: at("2026-11-16 12:00"),
        ends_at: at("2026-11-16 13:00"),
    })
    .await
    .unwrap();
    create!(Booking::factory() {
        clashed: true,
        starts_at: at("2026-11-16 12:00"),
        ends_at: at("2026-11-16 13:00"),
    })
    .await
    .unwrap();

    app.command("wireup:send-booking-reminders").await.assert_successful();
    app.command("wireup:send-booking-reminders").await.assert_successful();

    mail.assert_queued_times::<BookingUpdate>(1);
    mail.assert_queued_where::<BookingUpdate>(|email| {
        email.subject() == "Reminder: Coaching session is coming up" && email.attachments().is_empty()
    });
    assert!(Booking::find(soon.id).await.unwrap().unwrap().reminded_at.is_some());
    assert!(Booking::find(later.id).await.unwrap().unwrap().reminded_at.is_none());

    let reminded = Booking::find(soon.id).await.unwrap().unwrap();
    assert!(!booking_actions::send_reminder(&reminded).await.unwrap());

    open_booking_hours(json!({ "booking_reminder_hours": 0 })).await;
    booking_at("2026-11-16 12:30", 30).await;
    assert_eq!(booking_actions::send_due_reminders().await.unwrap(), 0);
}

#[laravel::test]
async fn does_not_remind_a_booking_made_inside_the_window(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours(json!({})).await;
    let service = bookable_service(json!({})).await;
    let details = BookingDetails {
        email: Some("ada@example.com".to_owned()),
        ..BookingDetails::default()
    };

    let soon = booking_actions::create(
        Some(&service),
        at("2026-11-16 12:00"),
        details.clone(),
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap();
    let later = booking_actions::create(
        Some(&service),
        at("2026-11-20 12:00"),
        details,
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap();

    assert!(soon.reminded_at.is_some());
    assert!(later.reminded_at.is_none());
}

#[laravel::test]
async fn prunes_expired_holds_a_week_after_they_lapse(app: Application) {
    let old = Booking::factory()
        .state(|booking, _| booking.status(BookingStatus::Expired))
        .create()
        .await
        .unwrap();
    app.travel(2.days());
    let recent = Booking::factory()
        .state(|booking, _| booking.status(BookingStatus::Expired))
        .create()
        .await
        .unwrap();
    let confirmed = Booking::factory().create().await.unwrap();
    app.travel(6.days());

    assert_eq!(Booking::prune().await.unwrap(), 1);
    let mut left: Vec<i64> = Booking::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|booking| booking.id)
        .collect();
    left.sort_unstable();
    assert_eq!(left, [recent.id, confirmed.id]);
    assert!(Booking::find(old.id).await.unwrap().is_none());
}

#[laravel::test]
async fn writes_calendar_files_for_the_visitor_and_the_owner_feed(_app: Application) {
    let booking = create!(Booking::factory() {
        reference: "ABCD1234",
        service_name: "Intro call",
        starts_at: at("2026-11-20 15:00"),
        ends_at: at("2026-11-20 15:30"),
        duration_minutes: 30_u32,
        sequence: 2_u32,
    })
    .await
    .unwrap();
    let ics = booking_calendar::for_customer(&booking, "Calm Coaching", "Zoom; link, sent by email");

    assert!(ics.starts_with("BEGIN:VCALENDAR\r\n") && ics.ends_with("END:VCALENDAR\r\n"));
    for expected in [
        "METHOD:PUBLISH\r\n",
        "UID:booking-ABCD1234@",
        "DTSTART:20261120T150000Z\r\n",
        "DTEND:20261120T153000Z\r\n",
        "SEQUENCE:2\r\n",
        "SUMMARY:Intro call · Calm Coaching",
        "LOCATION:Zoom\\; link\\, sent by email",
        "STATUS:CONFIRMED",
    ] {
        assert!(ics.contains(expected), "{expected} missing from {ics}");
    }

    let cancelled = Booking::factory().cancelled().create().await.unwrap();
    let ics = booking_calendar::for_customer(&cancelled, "Calm Coaching", "");
    assert!(ics.contains("METHOD:CANCEL") && ics.contains("STATUS:CANCELLED") && !ics.contains("LOCATION:"));

    let noted = create!(Booking::factory() {
        notes: Some(format!("First line\rSecond line\n{}", "é".repeat(60))),
    })
    .await
    .unwrap();
    let feed = booking_calendar::feed(&[noted], "Calm Coaching");
    let lines: Vec<&str> = feed.split("\r\n").collect();
    assert!(feed.contains("X-WR-CALNAME:Calm Coaching"));
    assert!(feed.contains("SUMMARY:Coaching session · Ada Lovelace"));
    assert!(feed.contains("DESCRIPTION:Ada Lovelace\\nada@example.com\\nFirst line\\nSecond line\\n"));
    assert_eq!(feed.matches('\r').count(), feed.matches("\r\n").count());
    assert!(lines.iter().all(|line| line.chars().count() <= 75));
    assert!(lines.iter().any(|line| line.starts_with(' ')));
}

#[laravel::test]
async fn writes_each_visitor_email_with_the_details_and_calendar_file(_app: Application) {
    settings::set([("contact_email".to_owned(), json!("hello@example.com"))])
        .await
        .unwrap();
    let service = bookable_service(json!({ "booking_location": { "en": "12 Main Street" } })).await;
    let booking = create!(Booking::factory() {
        record_id: Some(service.id),
        service_name: "Intro call",
        starts_at: at("2026-11-20 15:00"),
        ends_at: at("2026-11-20 16:00"),
        timezone: "America/New_York",
    })
    .await
    .unwrap();
    let current = SiteSettings::current().await.unwrap();

    for (kind, subject, heading, attaches) in [
        (
            Update::Confirmed,
            "Your booking is confirmed: Intro call",
            "Your booking is confirmed",
            true,
        ),
        (
            Update::Rescheduled,
            "Your booking has moved: Intro call",
            "Your booking has moved",
            true,
        ),
        (
            Update::Reminder,
            "Reminder: Intro call is coming up",
            "See you soon",
            false,
        ),
    ] {
        let email = mail::render(BookingUpdate::new(&booking, kind, &current).await.unwrap()).unwrap();
        let html = email.html().unwrap_or_default();

        assert_eq!(email.subject(), subject);
        assert_eq!(
            email.reply_to().first().map(|address| address.email()),
            Some("hello@example.com")
        );
        for expected in [
            heading,
            "Friday 20 November 2026, 10:00 AM",
            "12 Main Street",
            booking.reference.as_str(),
            &format!("/booking/manage/{}", booking.manage_token),
        ] {
            assert!(html.contains(expected), "{expected} missing");
        }
        assert_eq!(email.attachments().len(), usize::from(attaches));
    }
}

#[laravel::test]
async fn words_each_owner_alert_for_what_happened(_app: Application) {
    let current = SiteSettings::current().await.unwrap();
    let detailed = create!(Booking::factory() {
        phone: Some("555 0100".to_owned()),
        notes: Some("Allergic to cats".to_owned()),
    })
    .await
    .unwrap();
    let email = mail::render(
        BookingAlert::new(
            &detailed,
            Alert::Cancelled,
            vec!["owner@acme.test".to_owned()],
            &current,
        )
        .await,
    )
    .unwrap();
    assert_eq!(email.subject(), "Ada Lovelace cancelled their booking");
    assert_eq!(
        email.reply_to().first().map(|address| address.email()),
        Some("ada@example.com")
    );
    assert!(
        email
            .html()
            .is_some_and(|html| html.contains("555 0100") && html.contains("Allergic to cats"))
    );

    let slack = booking_messages::slack_payload(&detailed, Alert::Cancelled)
        .await
        .unwrap();
    assert_eq!(slack["text"], json!("Ada Lovelace cancelled their booking"));
    assert!(
        slack["blocks"][2]["elements"][0]["url"]
            .as_str()
            .unwrap()
            .ends_with(&format!("/admin/bookings/{}", detailed.id))
    );

    let anonymous = create!(Booking::factory() {
        name: None::<String>,
        email: None::<String>,
    })
    .await
    .unwrap();
    for (kind, subject) in [
        (Alert::New, "New booking from A visitor"),
        (Alert::Rescheduled, "A visitor moved their booking"),
        (Alert::Clashed, "A late payment clashes with another booking"),
        (Alert::Cancelled, "A visitor cancelled their booking"),
    ] {
        let email =
            mail::render(BookingAlert::new(&anonymous, kind, vec!["owner@acme.test".to_owned()], &current).await)
                .unwrap();
        assert_eq!(email.subject(), subject);
        assert!(email.reply_to().is_empty());
        assert!(email.html().is_some_and(|html| html.contains("No name given")));
    }
}

#[laravel::test]
async fn a_paid_cancellation_alert_offers_a_refund_until_the_order_is_refunded(_app: Application) {
    let current = SiteSettings::current().await.unwrap();
    let mut order = Order::factory().paid().create().await.unwrap();
    let booking = create!(Booking::factory() { order_id: Some(order.id) }).await.unwrap();
    let alert = async |kind| {
        mail::render(BookingAlert::new(&booking, kind, vec!["owner@acme.test".to_owned()], &current).await)
            .unwrap()
            .html()
            .unwrap_or_default()
            .to_owned()
    };

    let cancelled = alert(Alert::Cancelled).await;
    assert!(cancelled.contains("Refund the payment"));
    assert!(cancelled.contains(&format!("/admin/orders/{}?refund=1", order.id)));
    assert!(!alert(Alert::New).await.contains("Refund the payment"));

    update!(order {
        status: OrderStatus::Refunded
    })
    .await
    .unwrap();
    assert!(!alert(Alert::Cancelled).await.contains("Refund the payment"));
}

#[laravel::test]
async fn posts_to_slack_and_skips_email_while_email_is_not_set_up(_app: Application) {
    settings::set([(
        "slack_webhook_url".to_owned(),
        json!("https://93.184.216.34/services/T/B/x"),
    )])
    .await
    .unwrap();
    let mail = mail::fake();
    let queue = queue::fake();
    let booking = Booking::factory().create().await.unwrap();

    booking_messages::customer(&booking, Update::Confirmed).await.unwrap();
    booking_messages::owner(&booking, Alert::New).await.unwrap();

    mail.assert_nothing_sent();
    mail.assert_queued_times::<BookingUpdate>(0);
    mail.assert_queued_times::<BookingAlert>(0);
    queue.assert_pushed_where::<PostBookingToSlack>(|job| job.job().booking_id == booking.id);
    drop(queue);

    let slack_url = "https://93.184.216.34/services/T/B/x";
    let http = client::fake().with(slack_url, client::response().status(200).body("ok"));
    PostBookingToSlack::dispatch_sync(PostBookingToSlack {
        booking_id: booking.id,
        kind: Alert::New,
    })
    .await
    .unwrap();
    http.assert_sent(|request| {
        request.url() == slack_url
            && serde_json::from_slice::<Value>(request.body()).unwrap()["text"] == "New booking from Ada Lovelace"
    });
    assert_eq!(WebhookEvent::BookingRescheduled.label(), "Booking moved");
}

#[laravel::test]
async fn reads_weekly_hours_saved_as_a_list_by_day_number(_app: Application) {
    settings::set([(
        "booking_hours".to_owned(),
        json!([[{ "start": "07:00", "end": "08:00" }], [{ "start": "09:00", "end": "12:00" }]]),
    )])
    .await
    .unwrap();
    let current = SiteSettings::current().await.unwrap();

    assert_eq!(
        BookingSettings(&current).hours(),
        BTreeMap::from([(1, vec![range("09:00", "12:00")])])
    );
}

#[laravel::test]
async fn offers_nothing_for_dates_it_cannot_read_or_reach(_app: Application) {
    open_booking_hours(json!({})).await;

    assert!(compute(&rules(), 60, "soon", "2026-11-20", "2026-11-16 08:00").is_empty());
    assert!(
        bookings::slots(60, "2026-11-17", "later", None, 0)
            .await
            .unwrap()
            .is_empty()
    );
    let every_day = Rules {
        hours: (1..=7)
            .map(|weekday| (weekday, vec![range("00:00", "24:00")]))
            .collect(),
        ..rules()
    };
    assert!(
        bookings::compute(
            &every_day,
            60,
            "9999-12-31",
            "9999-12-31",
            &HashSet::new(),
            Timestamp::MAX
        )
        .is_empty()
    );
}

#[laravel::test]
async fn reads_numbers_and_switches_however_they_were_saved(_app: Application) {
    settings::set([
        ("stripe_publishable_key".to_owned(), json!("pk_test_book")),
        ("stripe_secret_key".to_owned(), json!("sk_test_book")),
        ("stripe_webhook_secret".to_owned(), json!("whsec_book")),
        ("booking_interval".to_owned(), json!(true)),
    ])
    .await
    .unwrap();
    let current = SiteSettings::current().await.unwrap();
    assert_eq!(BookingSettings(&current).interval(), 30);

    let numbered = bookable_service(json!({ "current_price": 80, "charge_when_booking": 1 })).await;
    assert_eq!(bookings::price(&numbered).as_deref(), Some("80"));
    assert!(bookings::charges_on_booking(&numbered, &current));
    for (switch, charges) in [(json!(" Yes "), true), (json!("off"), false), (json!(2), false)] {
        let record = bookable_service(json!({ "current_price": "80", "charge_when_booking": switch })).await;
        assert_eq!(bookings::charges_on_booking(&record, &current), charges);
    }

    let mut unmeasured = bookable_service(json!({})).await;
    unmeasured.data = Some(json!({}));
    assert_eq!(bookings::duration(&unmeasured), 0);
    let mut orphan = bookable_service(json!({})).await;
    orphan.record_type_id = i64::MAX;
    assert!(!bookings::is_bookable(&orphan).await.unwrap());
}

#[laravel::test]
async fn writes_noon_as_twelve_and_escapes_link_parameters(_app: Application) {
    let booking = Booking::factory().create().await.unwrap();

    assert_eq!(bookings::format_clock(at("2026-11-20 12:30"), "UTC", "en"), "12:30 PM");
    assert_eq!(
        bookings::format_clock(at("2026-11-20 00:15"), "UTC", "en-GB"),
        "12:15 AM"
    );
    assert!(
        bookings::manage_url(&booking, &[("note", "a b&c")])
            .await
            .ends_with("?note=a%20b%26c")
    );
}

#[laravel::test]
async fn the_owner_feed_names_bookings_without_a_name_by_their_service(_app: Application) {
    let anonymous = create!(Booking::factory() { name: None::<String>, service_name: "Intro call" })
        .await
        .unwrap();

    let feed = booking_calendar::feed(&[anonymous], "Calm Coaching");

    assert!(feed.contains("SUMMARY:Intro call\r\n"));
}

fn hostless_app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "file:///srv/site")
        .create()
}

#[laravel::test(app = hostless_app)]
async fn calendar_ids_fall_back_to_a_fixed_host_when_the_site_has_none(_app: Application) {
    let booking = create!(Booking::factory() { reference: "HOST0001" }).await.unwrap();

    let ics = booking_calendar::for_customer(&booking, "Calm Coaching", "");

    assert!(ics.contains("UID:booking-HOST0001@wire-up\r\n"));
}

#[laravel::test]
async fn a_claim_for_a_booking_that_no_longer_exists_is_not_called_taken(_app: Application) {
    let booking = booking_at("2026-11-18 10:00", 60).await;
    Booking::query()
        .filter(Booking::id.eq(booking.id))
        .delete()
        .await
        .unwrap();

    let error = booking_actions::claim(&booking).await.unwrap_err();

    assert_eq!(time_error(&error), "");
    assert_eq!(
        BookingClaim::query()
            .filter(BookingClaim::booking_id.eq(booking.id))
            .count()
            .await
            .unwrap(),
        0
    );
}

fn month_of(month: Option<&str>) -> MonthRequest<'_> {
    MonthRequest {
        duration: 60,
        month,
        timezone: Some("UTC"),
        ignore_booking_id: None,
        minimum_notice: 0,
    }
}

#[laravel::test]
async fn the_month_picker_ignores_months_written_the_wrong_way(app: Application) {
    open_booking_hours(json!({})).await;
    app.travel_to(at("2026-11-16 08:00"));
    let shown = booking_picker::month(month_of(Some("2026-1"))).await.unwrap();
    assert_eq!(shown["month"], "2026-11");
}

#[laravel::test]
async fn offers_times_after_a_night_whose_midnight_was_skipped(app: Application) {
    app.travel_to(at("2026-09-01 12:00"));
    open_booking_hours(json!({ "booking_timezone": "America/Santiago" })).await;

    let slots = bookings::slots(60, "2026-09-07", "2026-09-07", None, 0).await.unwrap();

    assert_eq!(clock(&slots)[0], "2026-09-07 12:00");
}

#[laravel::test]
async fn booking_alerts_skip_slack_without_a_webhook_and_report_a_refusal(app: Application) {
    let slack_url = "https://93.184.216.34/services/T/B/bookings";
    let booking = Booking::factory().create().await.unwrap();
    let http = client::fake().with(slack_url, client::response().status(500));

    app.job(PostBookingToSlack {
        booking_id: booking.id,
        kind: Alert::New,
    })
    .await
    .assert_succeeded();
    http.assert_nothing_sent();

    settings::set([("slack_webhook_url".to_owned(), json!(slack_url))])
        .await
        .unwrap();
    let error = PostBookingToSlack::dispatch_sync(PostBookingToSlack {
        booking_id: booking.id,
        kind: Alert::New,
    })
    .await
    .unwrap_err();

    assert!(error.to_string().starts_with("Slack webhook failed: "));
    http.assert_sent_count(1);
}

#[laravel::test]
async fn the_cancellation_email_has_no_link_to_change_the_booking(_app: Application) {
    let booking = create!(Booking::factory() {
        service_name: "Intro call",
        status: BookingStatus::Cancelled,
        starts_at: at("2026-11-20 15:00"),
        ends_at: at("2026-11-20 16:00"),
    })
    .await
    .unwrap();
    let current = SiteSettings::current().await.unwrap();

    let email = mail::render(BookingUpdate::new(&booking, Update::Cancelled, &current).await.unwrap()).unwrap();
    let html = email.html().unwrap_or_default();

    assert_eq!(email.subject(), "Your booking is cancelled: Intro call");
    assert!(html.contains("Your booking is cancelled"));
    assert!(html.contains(booking.reference.as_str()));
    assert!(!html.contains("/booking/manage/"));
}

#[laravel::test]
fn older_zone_names_that_browsers_still_report_keep_their_offset() {
    let noon = at("2026-11-20 12:00");

    for name in ["Asia/Calcutta", "Europe/Kiev", "Asia/Saigon"] {
        assert!(bookings::valid_timezone(name), "{name}");
        assert_ne!(bookings::zone(name), laravel::time::tz::TimeZone::UTC, "{name}");
    }
    assert_eq!(
        bookings::zone("Asia/Calcutta").to_offset(noon).seconds(),
        5 * 3600 + 30 * 60
    );

    let mut headers = laravel::axum::http::HeaderMap::new();
    headers.insert("cookie", "admin_timezone=Asia%2FCalcutta".parse().unwrap());
    assert_eq!(
        app::services::viewer_clock::zone(&headers).to_offset(noon).seconds(),
        5 * 3600 + 30 * 60
    );
    assert!(!bookings::valid_timezone("Nowhere/Else"));
}

#[laravel::test]
async fn dates_use_the_names_and_the_order_of_each_language(_: Application) {
    let friday: laravel::time::Timestamp = "2026-11-20T10:00:00Z".parse().unwrap();
    let first: laravel::time::civil::Date = "2026-03-01".parse().unwrap();
    let written = async |locale: &'static str| {
        app::localization::with_locale(locale, async {
            [
                bookings::format_time(friday, "UTC", locale).await,
                bookings::format_date(friday, "UTC", locale).await,
                bookings::format_short_day(first).await,
                bookings::format_month(first).await,
            ]
        })
        .await
    };

    for (locale, expected) in [
        (
            "en",
            [
                "Friday 20 November 2026, 10:00 AM",
                "November 20, 2026",
                "Sun, March 1",
                "March 2026",
            ],
        ),
        (
            "en-GB",
            [
                "Friday 20 November 2026, 10:00 AM",
                "20 November 2026",
                "Sun 1 March",
                "March 2026",
            ],
        ),
        (
            "fr",
            [
                "vendredi 20 novembre 2026, 10:00",
                "20 novembre 2026",
                "dim. 1er mars",
                "Mars 2026",
            ],
        ),
        (
            "es",
            [
                "viernes, 20 de noviembre de 2026, 10:00",
                "20 de noviembre de 2026",
                "dom, 1 de marzo",
                "Marzo de 2026",
            ],
        ),
        (
            "de",
            [
                "Freitag, 20. November 2026, 10:00",
                "20. November 2026",
                "So, 1. März",
                "März 2026",
            ],
        ),
        (
            "it",
            [
                "venerdì 20 novembre 2026, 10:00",
                "20 novembre 2026",
                "dom 1 marzo",
                "Marzo 2026",
            ],
        ),
        (
            "pt-BR",
            [
                "sexta-feira, 20 de novembro de 2026, 10:00",
                "20 de novembro de 2026",
                "dom, 1 de março",
                "Março de 2026",
            ],
        ),
        (
            "nl",
            [
                "vrijdag 20 november 2026, 10:00",
                "20 november 2026",
                "zo 1 maart",
                "Maart 2026",
            ],
        ),
        (
            "ro",
            [
                "vineri, 20 noiembrie 2026, 10:00",
                "20 noiembrie 2026",
                "dum, 1 martie",
                "Martie 2026",
            ],
        ),
        (
            "sv",
            [
                "fredag 20 november 2026, 10:00",
                "20 november 2026",
                "sön 1 mars",
                "Mars 2026",
            ],
        ),
        (
            "da",
            [
                "fredag 20. november 2026, 10:00",
                "20. november 2026",
                "søn 1. marts",
                "Marts 2026",
            ],
        ),
        (
            "no",
            [
                "fredag 20. november 2026, 10:00",
                "20. november 2026",
                "søn 1. mars",
                "Mars 2026",
            ],
        ),
        (
            "pl",
            [
                "Friday 20 November 2026, 10:00",
                "20 November 2026",
                "Sun 1 March",
                "March 2026",
            ],
        ),
    ] {
        assert_eq!(written(locale).await, expected, "{locale}");
    }
}
