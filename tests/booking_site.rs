use std::collections::BTreeMap;

use app::localization;
use app::models::behaviours::{BlockInput, HasBlocks};
use app::models::{
    Block, Booking, BookingActor, BookingStatus, HasSlugs, HasTranslations, Locale, Page, Record, RecordType, Role,
    User,
};
use app::services::settings;
use app::services::site_forms;
use app::services::turnstile;
use app::services::{booking_actions, booking_block};
use laravel::http::client;
use laravel::model::{create, update};
use laravel::rate_limit::{self, Limit};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Map, Value, json};

use crate::support::ipv6_neighbour;

fn at(time: &str) -> Timestamp {
    format!("{}:00Z", time.replace(' ', "T")).parse().unwrap()
}

async fn open_booking_hours() {
    let every_day: Map<String, Value> = (1..=7)
        .map(|weekday| (weekday.to_string(), json!([{ "start": "09:00", "end": "12:00" }])))
        .collect();
    settings::set([
        ("booking_timezone".to_owned(), json!("UTC")),
        ("booking_hours".to_owned(), Value::Object(every_day)),
        ("booking_interval".to_owned(), json!(60)),
        ("booking_notice_hours".to_owned(), json!(0)),
        ("booking_days_ahead".to_owned(), json!(60)),
        ("booking_cancel_cutoff_hours".to_owned(), json!(24)),
    ])
    .await
    .unwrap();
}

async fn bookable_service(title: &str) -> Record {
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
    let data = json!({
        "duration_minutes": 60,
        "heading": { "en": title },
        "current_price": "80",
        "booking_location": { "en": "Zoom" },
    });

    Record::factory()
        .published()
        .state(move |record, _| record.record_type_id(record_type.id).data(Some(data.clone())))
        .create()
        .await
        .unwrap()
}

async fn booking_page(content: Value) -> (Page, Block) {
    let page = Page::factory().published().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Book".to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();
    let mut block = app::blocks::BlockType::Booking.default_content();
    for (key, value) in content.as_object().unwrap() {
        block[key] = value.clone();
    }
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "booking".to_owned(),
        content: block.as_object().cloned().unwrap_or_default(),
    }])
    .await
    .unwrap();
    let block = Block::query().latest(Block::id).first().await.unwrap().unwrap();

    (page, block)
}

fn props(html: &str) -> Value {
    let start = html.find("data-props='").unwrap() + "data-props='".len();
    let end = start + html[start..].find('\'').unwrap();
    let raw = html[start..end]
        .replace("&#x27;", "'")
        .replace("&quot;", "\"")
        .replace("&amp;", "&");

    serde_json::from_str(&raw).unwrap()
}

fn booking_form(service: &Record, start: &str, started: &str, overrides: Value) -> Value {
    let mut form = json!({
        "service": service.id,
        "start": start,
        "name": "Ada Lovelace",
        "email": "Ada@Example.com",
        "phone": "",
        "notes": "First visit",
        "timezone": "Europe/London",
        "website": "",
        "started": started,
    });
    for (key, value) in overrides.as_object().unwrap() {
        form[key] = value.clone();
    }

    form
}

#[laravel::test]
async fn the_booking_block_mounts_the_island_with_its_services(app: Application) {
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id], "phone": "required" })).await;

    let response = app.get("/book").await;
    response
        .assert_ok()
        .assert_see(r#"data-booking-island="book""#)
        .assert_see("Loading…");
    let props = props(&response.text());
    assert_eq!(props["book_url"], json!(format!("/booking/{}", block.id)));
    assert_eq!(props["slots_url"], json!(format!("/booking/{}/slots", block.id)));
    assert_eq!(props["phone"], json!("required"));
    assert_eq!(props["submit"], json!("Book now"));
    assert_eq!(props["services"][0]["title"], json!("Massage"));
    assert_eq!(props["services"][0]["duration"], json!("60 min"));
    assert_eq!(props["services"][0]["location"], json!("Zoom"));
    assert!(props["services"][0]["price"].as_str().unwrap().contains("80"));
    assert_eq!(props["labels"]["choose_time"], json!("Choose a date and time"));

    let hidden = booking_block::data(
        block.id,
        &json!({ "recordIds": [massage.id], "showPrices": false }),
        None,
    )
    .await
    .unwrap();
    assert_eq!(hidden["props"]["services"][0]["price"], json!(""));
    let member = ("Grace Hopper".to_owned(), "grace@example.com".to_owned());
    let prefilled = booking_block::data(block.id, &json!({ "recordIds": [massage.id] }), Some(&member))
        .await
        .unwrap();
    assert_eq!(prefilled["props"]["name"], json!("Grace Hopper"));
    assert_eq!(prefilled["props"]["email"], json!("grace@example.com"));

    let worded = booking_block::data(
        block.id,
        &json!({ "recordIds": [massage.id.to_string(), "x", null], "successMessage": { "en": "<p>See you soon</p>" } }),
        None,
    )
    .await
    .unwrap();
    assert_eq!(worded["props"]["services"][0]["id"], json!(massage.id));
    assert_eq!(worded["props"]["services"].as_array().unwrap().len(), 1);
    assert_eq!(worded["props"]["success"], json!("<p>See you soon</p>"));
}

#[laravel::test]
async fn a_booking_block_without_services_says_so(app: Application) {
    booking_page(json!({})).await;

    app.get("/book")
        .await
        .assert_ok()
        .assert_see("There is nothing to book at the moment.");
}

#[laravel::test]
async fn the_slots_endpoint_lists_a_month_in_the_visitors_time_zone(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    app.travel(1.minutes());

    let response = app
        .get(format!(
            "/booking/{}/slots?service={}&timezone=America/New_York",
            block.id, massage.id
        ))
        .await;
    response
        .assert_ok()
        .assert_json_path("month", "2026-11")
        .assert_json_path("label", "November 2026")
        .assert_json_path("timezone", "America/New_York")
        .assert_json_path("can_go_back", false)
        .assert_json_path("can_go_forward", true)
        .assert_json_path("days.0.date", "2026-11-16")
        .assert_json_path("days.0.label", "Mon, November 16")
        .assert_json_path("days.0.times.0.value", "2026-11-16T09:00:00Z")
        .assert_json_path("days.0.times.0.label", "4:00 AM");

    app.get(format!(
        "/booking/{}/slots?service={}&timezone=Nowhere/Else&month=2026-12",
        block.id, massage.id
    ))
    .await
    .assert_json_path("month", "2026-12")
    .assert_json_path("timezone", "UTC")
    .assert_json_path("can_go_back", true);

    let other = bookable_service("Other").await;
    app.get(format!("/booking/{}/slots?service={}", block.id, other.id))
        .await
        .assert_not_found();
    let (_, contact) = {
        let page = Page::factory().published().create().await.unwrap();
        page.update_blocks(&[BlockInput {
            id: None,
            r#type: "rich-text".to_owned(),
            content: Map::new(),
        }])
        .await
        .unwrap();
        (page, Block::query().latest(Block::id).first().await.unwrap().unwrap())
    };
    app.get(format!("/booking/{}/slots?service={}", contact.id, massage.id))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn the_slots_endpoint_jumps_to_the_first_month_with_free_times(app: Application) {
    app.travel_to(at("2026-11-30 13:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    app.travel(1.minutes());

    app.get(format!(
        "/booking/{}/slots?service={}&timezone=UTC",
        block.id, massage.id
    ))
    .await
    .assert_json_path("month", "2026-12")
    .assert_json_path("days.0.date", "2026-12-01");
    app.get(format!(
        "/booking/{}/slots?service={}&timezone=UTC&month=2026-11",
        block.id, massage.id
    ))
    .await
    .assert_json_path("month", "2026-11")
    .assert_json_count_at("days", 0);
}

#[laravel::test]
async fn a_visitor_books_a_time_and_gets_a_link_to_manage_it(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id], "phone": "off" })).await;
    let started = site_forms::started_token();
    let form = booking_form(&massage, "2026-11-17T10:00:00Z", &started, json!({ "phone": "555" }));
    app.travel(5.seconds());

    let response = app.post(format!("/booking/{}", block.id)).json(form).await;
    response.assert_ok();
    let booking = Booking::query().sole().await.unwrap();
    response
        .assert_json_path("when", "Tuesday 17 November 2026, 10:00 AM")
        .assert_json_path_where::<String>("manage_url", |url| {
            url.ends_with(&format!("/booking/manage/{}", booking.manage_token))
        });
    assert_eq!(booking.email.as_deref(), Some("ada@example.com"));
    assert_eq!(booking.phone, None);
    assert_eq!(booking.notes.as_deref(), Some("First visit"));
    assert_eq!(booking.timezone, "Europe/London");
    assert_eq!(booking.service_name, "Massage");
    assert_eq!(booking.source, BookingActor::Customer);

    app.post(format!("/booking/{}", block.id))
        .json(booking_form(
            &massage,
            "2026-11-17T10:00:00Z",
            &started,
            json!({ "email": "grace@example.com" }),
        ))
        .await
        .assert_invalid_messages(&[("time", "That time is no longer available.")]);
}

#[laravel::test]
async fn the_booking_endpoint_refuses_bots_bad_details_and_unoffered_times(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id], "phone": "required" })).await;
    let url = format!("/booking/{}", block.id);
    let started = site_forms::started_token();

    app.post(&url)
        .json(booking_form(&massage, "2026-11-17T10:00:00Z", &started, json!({})))
        .await
        .assert_invalid_messages(&[("form", "Sorry, your booking could not be made. Please try again.")]);
    app.travel(5.seconds());
    app.post(&url)
        .json(booking_form(
            &massage,
            "2026-11-17T10:00:00Z",
            &started,
            json!({ "website": "spam" }),
        ))
        .with_ip([10, 0, 0, 2])
        .await
        .assert_invalid_messages(&[("form", "Sorry, your booking could not be made. Please try again.")]);
    app.post(&url)
        .json(booking_form(
            &massage,
            "2026-11-17T10:00:00Z",
            &started,
            json!({ "name": "", "email": "nope", "phone": "" }),
        ))
        .with_ip([10, 0, 0, 3])
        .await
        .assert_invalid_messages(&[
            ("name", "The name field is required."),
            ("email", "The email field must be a valid email address."),
            ("phone", "The phone field is required."),
        ]);
    app.post(&url)
        .json(booking_form(
            &massage,
            "2026-11-17T20:00:00Z",
            &started,
            json!({ "phone": "555" }),
        ))
        .with_ip([10, 0, 0, 4])
        .await
        .assert_invalid_messages(&[("time", "That time is no longer available.")]);
    assert_eq!(Booking::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn one_email_address_can_only_book_a_few_times_an_hour(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    let started = site_forms::started_token();
    let forms: Vec<Value> = ["09", "10", "11", "09"]
        .iter()
        .enumerate()
        .map(|(index, hour)| {
            let day = if index == 3 { 18 } else { 17 };
            booking_form(&massage, &format!("2026-11-{day}T{hour}:00:00Z"), &started, json!({}))
        })
        .collect();
    app.travel(5.seconds());

    for (index, form) in forms.into_iter().enumerate() {
        let response = app
            .post(format!("/booking/{}", block.id))
            .json(form)
            .with_ip([10, 0, 1, u8::try_from(index).unwrap()])
            .await;
        if index < 3 {
            response.assert_ok();
        } else {
            response.assert_invalid_messages(&[(
                "form",
                "This email address has made several bookings in the last hour. Please try again later.",
            )]);
        }
    }
    assert_eq!(Booking::query().count().await.unwrap(), 3);
}

#[laravel::test]
async fn the_manage_page_shows_the_booking_and_lets_the_visitor_move_it(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let booking = Booking::factory()
        .starting(at("2026-11-20 10:00"), 60)
        .state(|booking, _| {
            booking
                .service_name("Massage".to_owned())
                .timezone("Europe/London".to_owned())
        })
        .create()
        .await
        .unwrap();
    booking_actions::claim(&booking).await.unwrap();
    let url = format!("/booking/manage/{}", booking.manage_token);

    let page = app.get(&url).await;
    page.assert_ok()
        .assert_see("Your booking")
        .assert_see("Massage")
        .assert_see("Friday 20 November 2026, 10:00 AM (Europe/London)")
        .assert_see(&format!("Booking reference: {}", booking.reference))
        .assert_see("Confirmed")
        .assert_see(r#"data-booking-island="move""#)
        .assert_see("Cancel this booking?");
    let props = props(&page.text());
    assert_eq!(props["move_url"], json!(format!("{url}/move")));

    app.get(format!("{url}/slots?timezone=UTC&month=2026-11"))
        .await
        .assert_ok()
        .assert_json_path_where::<Vec<Value>>("days", |days| {
            days.iter().any(|day| {
                day["date"] == "2026-11-20"
                    && day["times"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|time| time["value"] == "2026-11-20T10:00:00Z")
            })
        });

    let moved = app
        .post(format!("{url}/move"))
        .json(json!({ "start": "2026-11-21T11:00:00Z" }))
        .await;
    moved.assert_ok().assert_json_path("moved", true);
    let stored = Booking::find(booking.id).await.unwrap().unwrap();
    assert_eq!(stored.starts_at, at("2026-11-21 11:00"));
    app.get(&url)
        .with_cookies_from(&moved)
        .await
        .assert_see("Your booking has moved. We have sent you the new details.")
        .assert_dont_see("bg-amber-400");

    app.post(format!("{url}/move"))
        .json(json!({ "start": "2026-11-21T20:00:00Z" }))
        .await
        .assert_invalid_messages(&[("time", "That time is no longer available.")]);
    app.post(format!("{url}/move"))
        .json(json!({}))
        .await
        .assert_invalid_messages(&[("time", "Pick a time first.")]);
    app.get("/booking/manage/short").await.assert_not_found();
    app.get(format!("/booking/manage/{}", "x".repeat(48)))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn the_visitor_cancels_from_the_manage_page_until_the_cutoff(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let booking = booking_at("2026-11-20 10:00").await;
    let url = format!("/booking/manage/{}", booking.manage_token);

    let cancelled = app.post(format!("{url}/cancel")).from(&url).await;
    cancelled.assert_redirect_to(&url);
    let stored = Booking::find(booking.id).await.unwrap().unwrap();
    assert_eq!(stored.status, BookingStatus::Cancelled);
    assert_eq!(stored.cancelled_by, Some(BookingActor::Customer));
    app.get(&url)
        .with_cookies_from(&cancelled)
        .await
        .assert_see("Your booking is cancelled. We have sent you an email to confirm it.")
        .assert_see("This booking is cancelled.")
        .assert_dont_see("data-booking-island");

    let soon = booking_at("2026-11-16 20:00").await;
    let soon_url = format!("/booking/manage/{}", soon.manage_token);
    app.get(&soon_url)
        .await
        .assert_see("This booking is too close to change online. Please get in touch if you need to.")
        .assert_dont_see("data-booking-island");
    app.post(format!("{soon_url}/cancel"))
        .await
        .assert_redirect_to(&soon_url);
    assert_eq!(
        Booking::find(soon.id).await.unwrap().unwrap().status,
        BookingStatus::Confirmed
    );
    app.get(format!("{soon_url}/slots")).await.assert_not_found();
}

#[laravel::test]
async fn the_manage_page_works_in_the_bookings_language(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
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

    let page = app.get(format!("/nl/booking/manage/{}", booking.manage_token)).await;
    page.assert_ok().assert_see("15:00");
    let props = props(&page.text());
    assert_eq!(
        props["move_url"],
        json!(format!("/nl/booking/manage/{}/move", booking.manage_token))
    );
}

async fn booking_at(start: &str) -> Booking {
    let booking = Booking::factory().starting(at(start), 60).create().await.unwrap();
    booking_actions::claim(&booking).await.unwrap();

    booking
}

#[laravel::test]
async fn booking_details_have_length_limits_and_need_an_email(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    app.post(format!("/booking/{}", block.id))
        .json(booking_form(
            &massage,
            "2026-11-17T10:00:00Z",
            &started,
            json!({ "name": "N".repeat(121), "email": "", "phone": "5".repeat(41), "notes": "n".repeat(2001) }),
        ))
        .await
        .assert_invalid_messages(&[
            ("name", "The name field must not be greater than 120 characters."),
            ("email", "The email field is required."),
            ("phone", "The phone field must not be greater than 40 characters."),
            ("notes", "The notes field must not be greater than 2000 characters."),
        ]);
    app.post(format!("/booking/{}", block.id))
        .json(booking_form(
            &massage,
            "2026-11-17T10:00:00Z",
            &started,
            json!({ "email": format!("{}@example.com", "a".repeat(250)) }),
        ))
        .await
        .assert_invalid_messages(&[("email", "The email field must not be greater than 255 characters.")]);
    app.post(format!("/booking/{}", block.id))
        .json(booking_form(&massage, "not a time", &started, json!({})))
        .await
        .assert_invalid_messages(&[("time", "That time is no longer available.")]);
    assert_eq!(Booking::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn one_address_gets_five_tries_in_ten_minutes(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    for host in 0..5 {
        app.post(format!("/booking/{}", block.id))
            .json(booking_form(
                &massage,
                "2026-11-17T10:00:00Z",
                &started,
                json!({ "name": "" }),
            ))
            .with_ip(ipv6_neighbour(host))
            .await
            .assert_invalid(&["name"]);
    }
    app.post(format!("/booking/{}", block.id))
        .json(booking_form(&massage, "2026-11-17T10:00:00Z", &started, json!({})))
        .with_ip(ipv6_neighbour(5))
        .await
        .assert_invalid_messages(&[("form", "Too many attempts. Please wait a moment and try again.")]);
    assert_eq!(Booking::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn one_address_can_only_make_ten_free_bookings_an_hour(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    let started = site_forms::started_token();
    for _ in 0..10 {
        for network in ["10.0.2.1", "2001:db8:1:2::/64"] {
            rate_limit::hit(&format!("booking-address:{network}"), Limit::per_hour(10))
                .await
                .unwrap();
        }
    }
    app.travel(5.seconds());

    for ip in [[10, 0, 2, 1].into(), ipv6_neighbour(1)] {
        app.post(format!("/booking/{}", block.id))
            .json(booking_form(&massage, "2026-11-17T10:00:00Z", &started, json!({})))
            .with_ip(ip)
            .await
            .assert_invalid_messages(&[(
                "form",
                "Too many bookings were made from here in the last hour. Please try again later.",
            )]);
    }
    app.post(format!("/booking/{}", block.id))
        .json(booking_form(&massage, "2026-11-17T10:00:00Z", &started, json!({})))
        .with_ip([10, 0, 2, 2])
        .await
        .assert_ok();
    assert_eq!(Booking::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn a_failed_turnstile_check_stops_the_booking(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    settings::set([
        ("turnstile_site_key".to_owned(), json!("site-key")),
        ("turnstile_secret_key".to_owned(), json!("secret-key")),
    ])
    .await
    .unwrap();
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    let started = site_forms::started_token();
    let _http = client::fake().with(
        turnstile::VERIFY_URL,
        client::response().json(json!({ "success": false })),
    );
    app.travel(5.seconds());

    app.post(format!("/booking/{}", block.id))
        .json(booking_form(
            &massage,
            "2026-11-17T10:00:00Z",
            &started,
            json!({ "turnstile": "token" }),
        ))
        .await
        .assert_invalid_messages(&[("form", "Please confirm you’re human and try again.")]);
    assert_eq!(Booking::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn a_signed_in_members_booking_is_linked_to_their_account(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    let member = create!(User::factory().role(&Role::preset("member").await.unwrap()) {})
        .await
        .unwrap();
    let started = site_forms::started_token();
    app.travel(5.seconds());

    app.post(format!("/booking/{}", block.id))
        .acting_as(&member)
        .json(booking_form(&massage, "2026-11-17T10:00:00Z", &started, json!({})))
        .await
        .assert_ok();

    assert_eq!(Booking::query().sole().await.unwrap().user_id, Some(member.id));
}

#[laravel::test]
async fn staff_viewing_the_site_as_a_member_cannot_book(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    let admin = create!(User::factory().role(&Role::preset("admin").await.unwrap()) {})
        .await
        .unwrap();
    let member = create!(User::factory().role(&Role::preset("member").await.unwrap()) {})
        .await
        .unwrap();
    let viewing = app
        .post(format!("/admin/users/{}/impersonate", member.id))
        .acting_as(&admin)
        .await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    app.post(format!("/booking/{}", block.id))
        .with_cookies_from(&viewing)
        .json(booking_form(&massage, "2026-11-17T10:00:00Z", &started, json!({})))
        .await
        .assert_invalid_messages(&[("form", "Sorry, your booking could not be made. Please try again.")]);

    assert_eq!(Booking::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn the_calendar_stays_within_the_months_that_can_be_booked(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    app.travel(1.minutes());
    let slots = |month: &str| {
        format!(
            "/booking/{}/slots?service={}&timezone=UTC&month={month}",
            block.id, massage.id
        )
    };

    app.get(slots("2027-06"))
        .await
        .assert_json_path("month", "2027-01")
        .assert_json_path("can_go_forward", false);
    app.get(slots("2025-01"))
        .await
        .assert_json_path("month", "2026-11")
        .assert_json_path("can_go_back", false);
}

#[laravel::test]
async fn the_heading_is_centred_only_when_the_block_asks_for_it(app: Application) {
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id], "heading": { "en": "Book a session" } })).await;

    let left = app.get("/book").await.assert_ok().assert_see("Book a session").text();
    assert!(!left.contains("space-y-4 text-center"));

    let mut centred = block;
    let mut content = centred.content.clone().unwrap();
    content["align"] = json!("center");
    update!(centred { content: Some(content) }).await.unwrap();
    app::services::page_cache::flush().await.unwrap();

    assert!(app.get("/book").await.text().contains("space-y-4 text-center"));
}

#[laravel::test]
async fn no_times_are_offered_until_the_availability_is_saved(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    app.travel(1.minutes());

    app.get(format!(
        "/booking/{}/slots?service={}&timezone=UTC",
        block.id, massage.id
    ))
    .await
    .assert_ok()
    .assert_json_path("days", json!([]));

    open_booking_hours().await;
    app.get(format!(
        "/booking/{}/slots?service={}&timezone=UTC",
        block.id, massage.id
    ))
    .await
    .assert_json_path("days.0.date", "2026-11-16");
}

#[laravel::test]
async fn an_older_time_zone_name_from_the_browser_is_kept(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let massage = bookable_service("Massage").await;
    let (_, block) = booking_page(json!({ "recordIds": [massage.id] })).await;
    app.travel(1.minutes());

    app.get(format!(
        "/booking/{}/slots?service={}&timezone=Asia/Calcutta",
        block.id, massage.id
    ))
    .await
    .assert_json_path("timezone", "Asia/Calcutta");

    let started = site_forms::started_token();
    app.travel(5.seconds());
    app.post(format!("/booking/{}", block.id))
        .json(booking_form(
            &massage,
            "2026-11-17T10:00:00Z",
            &started,
            json!({ "timezone": "Asia/Calcutta" }),
        ))
        .await
        .assert_ok();
    assert_eq!(Booking::query().sole().await.unwrap().timezone, "Asia/Calcutta");
}

#[laravel::test]
fn an_unknown_phone_setting_leaves_the_phone_optional() {
    assert_eq!(booking_block::phone_mode(&json!({ "phone": "sometimes" })), "optional");
    assert_eq!(booking_block::phone_mode(&json!({})), "optional");
    assert_eq!(booking_block::phone_mode(&json!({ "phone": "required" })), "required");
    assert_eq!(booking_block::phone_mode(&json!({ "phone": "off" })), "off");
}
