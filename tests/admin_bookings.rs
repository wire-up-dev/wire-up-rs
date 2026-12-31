use app::localization;
use app::models::{
    Activity, Booking, BookingActor, BookingClaim, BookingStatus, Locale, Order, OrderStatus, Record, RecordType, Role,
    User,
};
use app::services::booking_actions;
use app::services::booking_messages::BookingUpdate;
use app::services::settings;
use laravel::db::Json;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Map, Value, json};

fn at(time: &str) -> Timestamp {
    format!("{}:00Z", time.replace(' ', "T")).parse().unwrap()
}

async fn owner() -> User {
    let role = Role::preset("owner").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn user_with(abilities: &[&str]) -> User {
    let role = create!(Role::factory() {
        key: "limited",
        name: "Limited",
        abilities: Json(abilities.iter().map(|ability| (*ability).to_owned()).collect::<Vec<_>>()),
    })
    .await
    .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn toast(response: &TestResponse) -> String {
    response.session("toast").unwrap()["text"].as_str().unwrap().to_owned()
}

async fn open_booking_hours() {
    let every_day: Map<String, Value> = (1..=7)
        .map(|weekday| (weekday.to_string(), json!([{ "start": "09:00", "end": "17:00" }])))
        .collect();
    settings::set([
        ("booking_timezone".to_owned(), json!("UTC")),
        ("booking_hours".to_owned(), Value::Object(every_day)),
        ("booking_interval".to_owned(), json!(60)),
        ("booking_notice_hours".to_owned(), json!(0)),
    ])
    .await
    .unwrap();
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

async fn bookable_service() -> Record {
    let record_type = RecordType::factory()
        .state(|record_type, _| record_type.key("services".to_owned()).bookable(true))
        .create()
        .await
        .unwrap();

    Record::factory()
        .published()
        .state(move |record, _| {
            record.record_type_id(record_type.id).data(Some(
                json!({ "heading": { "en": "Coaching call" }, "duration_minutes": 60 }),
            ))
        })
        .create()
        .await
        .unwrap()
}

async fn booking(name: &str, start: &str) -> Booking {
    let booking = Booking::factory()
        .starting(at(start), 60)
        .state({
            let name = name.to_owned();
            move |booking, _| booking.name(Some(name.clone()))
        })
        .create()
        .await
        .unwrap();
    booking_actions::claim(&booking).await.unwrap();

    booking
}

async fn reload(booking: &Booking) -> Option<Booking> {
    Booking::find(booking.id).await.unwrap()
}

async fn events(event: &str) -> u64 {
    Activity::query()
        .filter(Activity::event.eq(event))
        .count()
        .await
        .unwrap()
}

fn names(response: &TestResponse) -> Vec<String> {
    response
        .assert_inertia()
        .prop("bookings.data")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap_or("Blocked time").to_owned())
        .collect()
}

#[laravel::test]
async fn bookings_list_upcoming_first_and_past_ones_on_their_own(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let owner = owner().await;
    booking("Next Week", "2026-11-23 10:00").await;
    let tomorrow = booking("Tomorrow", "2026-11-17 10:00").await;
    Booking::query()
        .filter(Booking::id.eq(tomorrow.id))
        .update()
        .clashed(true)
        .await
        .unwrap();
    booking("Last Month", "2026-10-10 10:00").await;
    create!(Booking::factory().cancelled().starting(at("2026-11-25 10:00"), 60) {
        name: Some("Called Off".to_owned()),
    })
    .await
    .unwrap();

    let list = app.get("/admin/bookings").acting_as(&owner).await;
    assert_eq!(names(&list), ["Tomorrow", "Next Week", "Called Off"]);
    list.assert_inertia()
        .component("Bookings/Index")
        .equals("bookings.data.0.when", "Tue, Nov 17, 2026, 10:00 AM")
        .equals("bookings.data.0.clashed", true)
        .equals("bookings.data.0.status.label", "Confirmed")
        .equals("availability_set", true)
        .equals("can.edit", true);

    let cancelled = app.get("/admin/bookings?status=cancelled").acting_as(&owner).await;
    assert_eq!(names(&cancelled), ["Called Off"]);
    let searched = app.get("/admin/bookings?q=next").acting_as(&owner).await;
    assert_eq!(names(&searched), ["Next Week"]);
    let past = app.get("/admin/bookings?when=past").acting_as(&owner).await;
    assert_eq!(names(&past), ["Last Month"]);
    past.assert_inertia().equals("filters.when", "past");
}

#[laravel::test]
async fn bookings_appear_in_the_sidebar_search_and_settings_once_a_type_takes_them(app: Application) {
    open_booking_hours().await;
    let owner = owner().await;
    let has = |items: Vec<Value>, label: &str| items.iter().any(|item| item["label"] == label);

    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| !has(items, "Bookings"))
        .satisfies::<Vec<Value>>("admin.settings", |sections| !has(sections, "Availability"));

    bookable_service().await;
    let ada = booking("Ada Lovelace", "2026-12-20 10:00").await;

    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| {
            items
                .iter()
                .any(|item| item["label"] == "Bookings" && item["href"] == "/admin/bookings")
        })
        .satisfies::<Vec<Value>>("admin.settings", |sections| {
            sections
                .iter()
                .any(|section| section["label"] == "Availability" && section["href"] == "/admin/settings/bookings")
        });

    let search: Value = app.get("/admin/search?q=ada").acting_as(&owner).await.json();
    let bookings = search["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["heading"] == "Bookings")
        .unwrap()
        .clone();
    assert_eq!(bookings["items"][0]["label"], "Ada Lovelace");
    assert_eq!(bookings["items"][0]["url"], format!("/admin/bookings/{}", ada.id));

    let places: Value = app.get("/admin/search?q=hours").acting_as(&owner).await.json();
    assert!(places.to_string().contains("/admin/settings/bookings"));

    app.get("/admin")
        .acting_as(&user_with(&["pages.view"]).await)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| !has(items, "Bookings"));
}

#[laravel::test]
async fn staff_add_bookings_or_block_time_without_overlapping(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    configure_mail().await;
    let mail = mail::fake();
    let owner = owner().await;
    let service = bookable_service().await;

    let added = app
        .post("/admin/bookings")
        .json(json!({
            "service": service.id,
            "day": "2026-11-18",
            "time": "19:00",
            "name": "Phone Caller",
            "email": "caller@example.com",
        }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&added), "Booking added.");
    let first = Booking::query().first().await.unwrap().unwrap();
    assert_eq!(
        added.session("toast").unwrap()["link"],
        json!({ "label": "View booking", "href": format!("/admin/bookings/{}", first.id) })
    );

    app.post("/admin/bookings")
        .json(json!({ "service": "blocked", "day": "2026-11-18", "time": "19:30", "duration": 30 }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("time", "That time was just taken. Please pick another.")]);
    app.post("/admin/bookings")
        .json(json!({ "service": "blocked", "day": "2026-11-18", "time": "7pm", "duration": 30 }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("time", "Pick a time.")]);
    app.post("/admin/bookings")
        .json(json!({ "service": "blocked", "day": "", "time": "21:00", "duration": 33, "email": "nope" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            ("day", "Pick a day."),
            ("duration", "Use steps of 5 minutes."),
            ("email", "Enter a valid email address, such as name@example.com."),
        ]);
    app.post("/admin/bookings")
        .json(json!({ "service": "blocked", "day": "2026-11-18", "time": "21:00", "duration": 120 }))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let bookings = Booking::query().order_by(Booking::starts_at.asc()).get().await.unwrap();
    assert_eq!(bookings.len(), 2);
    assert_eq!(bookings[0].source, BookingActor::Owner);
    assert_eq!(bookings[0].service_name, "Coaching call");
    assert_eq!(bookings[0].starts_at, at("2026-11-18 19:00"));
    assert_eq!(bookings[1].service_name, "Busy");
    assert_eq!(bookings[1].duration_minutes, 120);
    assert_eq!(bookings[1].name, None);
    assert_eq!(events("booking.created").await, 2);
    mail.assert_queued_times::<BookingUpdate>(1);
}

#[laravel::test]
async fn staff_cancel_and_move_a_booking_from_its_page(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let owner = owner().await;
    let booking = create!(Booking::factory().starting(at("2026-11-18 10:00"), 60) {
        timezone: "Asia/Tokyo",
        notes: Some("Bring notes".to_owned()),
        phone: Some("555".to_owned()),
    })
    .await
    .unwrap();
    booking_actions::claim(&booking).await.unwrap();
    let url = format!("/admin/bookings/{}", booking.id);

    app.get(&url)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Bookings/Show")
        .equals("booking.notes", "Bring notes")
        .equals("booking.phone", "555")
        .equals("booking.length", "60 minutes")
        .equals("booking.their_time", "Wed, Nov 18, 2026, 7:00 PM (Asia/Tokyo)")
        .equals("move_to", json!({ "day": "2026-11-18", "time": "10:00" }))
        .equals("open_move", false);

    app.post(format!("{url}/move"))
        .json(json!({ "day": "2026-11-18", "time": "6am" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("time", "Pick a time.")]);
    let moved = app
        .post(format!("{url}/move"))
        .json(json!({ "day": "2026-11-18", "time": "21:00" }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&moved), "Booking moved.");
    let cancelled = app.post(format!("{url}/cancel")).acting_as(&owner).await;
    assert_eq!(toast(&cancelled), "Booking cancelled.");

    let stored = reload(&booking).await.unwrap();
    assert_eq!(stored.status, BookingStatus::Cancelled);
    assert_eq!(stored.cancelled_by, Some(BookingActor::Owner));
    assert_eq!(stored.starts_at, at("2026-11-18 21:00"));
    assert_eq!(events("booking.rescheduled").await, 1);

    app.post(format!("{url}/cancel"))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(events("booking.cancelled").await, 1);
    app.post(format!("{url}/move"))
        .json(json!({ "day": "2026-11-19", "time": "10:00" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("time", "This booking can no longer be moved.")]);
}

#[laravel::test]
async fn moving_onto_taken_time_is_refused(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    let owner = owner().await;
    let first = booking("First", "2026-11-18 10:00").await;
    booking("Second", "2026-11-18 12:00").await;

    app.post(format!("/admin/bookings/{}/move", first.id))
        .json(json!({ "day": "2026-11-18", "time": "12:30" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("time", "That time was just taken. Please pick another.")]);
    assert_eq!(reload(&first).await.unwrap().starts_at, at("2026-11-18 10:00"));
}

async fn taken(app: &Application, user: &User, query: &str) -> Vec<String> {
    let response = app
        .get(format!("/admin/bookings/taken?{query}"))
        .acting_as(user)
        .await
        .assert_ok()
        .json();

    serde_json::from_value(response["times"].clone()).unwrap()
}

#[laravel::test]
async fn taken_times_follow_the_length_the_break_and_the_booking_being_moved(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let owner = owner().await;
    let service = bookable_service().await;
    let morning = booking("Morning", "2026-11-18 10:00").await;
    booking("Late", "2026-11-18 23:30").await;

    let short = taken(&app, &owner, "day=2026-11-18&service=blocked&minutes=30").await;
    assert_eq!(short.first().unwrap(), "09:35");
    assert!(short.contains(&"10:55".to_owned()));
    assert!(!short.contains(&"11:00".to_owned()));

    let hour = taken(&app, &owner, &format!("day=2026-11-18&service={}", service.id)).await;
    assert_eq!(hour.first().unwrap(), "09:05");
    assert_eq!(hour.last().unwrap(), "23:55");
    let next_day = taken(&app, &owner, &format!("day=2026-11-19&service={}", service.id)).await;
    assert_eq!(next_day.last().unwrap(), "00:25");

    let moving = taken(&app, &owner, &format!("day=2026-11-18&booking={}", morning.id)).await;
    assert_eq!(moving.first().unwrap(), "22:35");

    settings::set([("booking_buffer".to_owned(), json!(15))]).await.unwrap();
    let with_break = taken(&app, &owner, "day=2026-11-18&service=blocked&minutes=30").await;
    assert_eq!(with_break.first().unwrap(), "09:20");

    for query in [
        "",
        "day=soon&service=blocked&minutes=30",
        "day=2026-11-18&service=999",
        "day=2026-11-18&service=blocked&minutes=x",
    ] {
        assert!(taken(&app, &owner, query).await.is_empty(), "{query}");
    }
}

#[laravel::test]
async fn the_row_menu_opens_the_move_form_and_viewers_cannot_change_anything(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    let owner = owner().await;
    let upcoming = booking("Row Person", "2026-11-20 10:00").await;
    let cancelled = create!(Booking::factory().cancelled() {}).await.unwrap();

    app.get(format!("/admin/bookings/{}?move=1", upcoming.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("open_move", true);
    app.get(format!("/admin/bookings/{}?move=1", cancelled.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("open_move", false);

    let viewer = user_with(&["bookings.view"]).await;
    app.get(format!("/admin/bookings/{}?move=1", upcoming.id))
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("open_move", false)
        .equals("can", json!({ "edit": false, "delete": false }));
    app.post(format!("/admin/bookings/{}/cancel", upcoming.id))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.post(format!("/admin/bookings/{}/move", upcoming.id))
        .json(json!({ "day": "2026-11-21", "time": "10:00" }))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.post("/admin/bookings")
        .json(json!({ "day": "2026-11-21", "time": "10:00", "duration": 60 }))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.delete(format!("/admin/bookings/{}", cancelled.id))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    assert_eq!(reload(&upcoming).await.unwrap().status, BookingStatus::Confirmed);
    assert!(reload(&cancelled).await.is_some());

    app.post("/admin/bookings/999999/cancel")
        .acting_as(&owner)
        .await
        .assert_redirect();
}

#[laravel::test]
async fn past_and_cancelled_bookings_can_be_deleted_but_not_upcoming_ones(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    let owner = owner().await;
    let past = booking("Past", "2026-11-10 15:00").await;
    let cancelled = create!(Booking::factory().cancelled() {}).await.unwrap();
    let upcoming = booking("Upcoming", "2026-11-20 10:00").await;

    app.get("/admin/bookings?when=past")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("bookings.data.0.can_delete", true);

    app.delete(format!("/admin/bookings/{}?from=show", past.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/admin/bookings");
    let refused = app
        .delete(format!("/admin/bookings/{}?from=show", upcoming.id))
        .from(&format!("/admin/bookings/{}", upcoming.id))
        .acting_as(&owner)
        .await;
    refused.assert_redirect_to(format!("/admin/bookings/{}", upcoming.id));
    app.delete(format!("/admin/bookings/{}", cancelled.id))
        .from("/admin/bookings?when=past")
        .acting_as(&owner)
        .await
        .assert_redirect_to("/admin/bookings?when=past");
    app.delete("/admin/bookings/999999")
        .acting_as(&owner)
        .await
        .assert_redirect();

    let left: Vec<i64> = Booking::query()
        .get()
        .await
        .unwrap()
        .iter()
        .map(|booking| booking.id)
        .collect();
    assert_eq!(left, [upcoming.id]);
    assert_eq!(
        BookingClaim::query()
            .filter(BookingClaim::booking_id.eq(past.id))
            .count()
            .await
            .unwrap(),
        0
    );
    assert_eq!(events("booking.deleted").await, 2);

    let activity = app.get("/admin/settings/activity").acting_as(&owner).await;
    activity
        .assert_inertia()
        .satisfies::<Vec<Value>>("activities.data", |rows| {
            rows.iter()
                .all(|row| row["subject_type"] != "booking" || row["subject_url"].is_null())
        });
}

#[laravel::test]
async fn the_list_reminds_the_owner_to_set_availability(app: Application) {
    let owner = owner().await;

    app.get("/admin/bookings")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("availability_set", false);

    open_booking_hours().await;

    app.get("/admin/bookings")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("availability_set", true);
}

#[laravel::test]
async fn availability_starts_in_the_owners_time_zone_until_one_is_saved(app: Application) {
    let owner = owner().await;
    let shown = async || {
        app.get("/admin/settings/bookings")
            .cookie("admin_timezone", "America/Toronto")
            .acting_as(&owner)
            .await
            .assert_inertia()
            .prop("form.timezone")
            .unwrap()
            .clone()
    };

    assert_eq!(shown().await, "America/Toronto");

    settings::set([("booking_timezone".to_owned(), json!("Europe/Lisbon"))])
        .await
        .unwrap();
    assert_eq!(shown().await, "Europe/Lisbon");
}

#[laravel::test]
async fn cancelling_from_the_list_knows_about_emails_and_payments(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let owner = owner().await;
    let paid =
        create!(Order::factory() { status: OrderStatus::Paid, stripe_payment_intent: Some("pi_paid".to_owned()) })
            .await
            .unwrap();
    let free = create!(Order::factory() { status: OrderStatus::Paid }).await.unwrap();
    let pending = create!(Order::factory() { status: OrderStatus::Pending })
        .await
        .unwrap();
    for (start, order_id) in [
        ("2026-11-17 10:00", Some(paid.id)),
        ("2026-11-18 10:00", Some(pending.id)),
        ("2026-11-19 10:00", None),
        ("2026-11-20 10:00", Some(free.id)),
    ] {
        create!(Booking::factory().starting(at(start), 60) { order_id: order_id })
            .await
            .unwrap();
    }

    app.get("/admin/bookings")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("emails_customers", false)
        .equals("bookings.data.0.refundable", true)
        .equals("bookings.data.1.refundable", false)
        .equals("bookings.data.2.refundable", false)
        .equals("bookings.data.3.refundable", false);

    configure_mail().await;
    app.get("/admin/bookings")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("emails_customers", true);
}

#[laravel::test]
async fn availability_settings_save_the_hours_rules_and_closed_days(app: Application) {
    let owner = owner().await;

    app.get("/admin/settings/bookings")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Settings/Bookings")
        .equals("form.hours.1", json!([{ "start": "09:00", "end": "17:00" }]))
        .equals("form.hours.6", json!([]))
        .equals("form.timezone", "UTC")
        .equals("feed_url", "")
        .satisfies::<Vec<String>>("timezones", |zones| zones.iter().any(|zone| zone == "Europe/Lisbon"));

    let mut hours: Map<String, Value> = (1..=4)
        .map(|weekday| (weekday.to_string(), json!([{ "start": "09:00", "end": "17:00" }])))
        .collect();
    hours.insert("5".to_owned(), json!([]));
    hours.insert("6".to_owned(), json!([{ "start": "10:00", "end": "24:00" }]));
    let saved = app
        .put("/admin/settings/bookings")
        .json(json!({
            "timezone": "Europe/Lisbon",
            "hours": hours,
            "interval": 15,
            "buffer": 10,
            "notice": 12,
            "days_ahead": 90,
            "cutoff": 48,
            "reminder": 0,
            "closed": [{ "from": "2026-12-24", "to": "2026-12-26" }],
        }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&saved), "Settings saved.");

    app.get("/admin/settings/bookings")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("form.timezone", "Europe/Lisbon")
        .equals("form.hours.5", json!([]))
        .equals("form.hours.6", json!([{ "start": "10:00", "end": "24:00" }]))
        .equals("form.interval", 15)
        .equals("form.buffer", 10)
        .equals("form.notice", 12)
        .equals("form.days_ahead", 90)
        .equals("form.cutoff", 48)
        .equals("form.reminder", 0)
        .equals("form.closed", json!([{ "from": "2026-12-24", "to": "2026-12-26" }]));
}

#[laravel::test]
async fn availability_settings_explain_hours_and_closed_days_that_do_not_work(app: Application) {
    let owner = owner().await;
    let form = |start: &str, closed: Value| {
        json!({
            "timezone": "UTC",
            "hours": { "1": [{ "start": start, "end": "17:00" }] },
            "interval": 30,
            "buffer": 0,
            "notice": 24,
            "days_ahead": 60,
            "cutoff": 24,
            "reminder": 24,
            "closed": closed,
        })
    };

    app.put("/admin/settings/bookings")
        .json(form("09:07", json!([])))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[(
            "hours.1.0.start",
            "Use a start time on a 5-minute step, like 09:00 or 09:15.",
        )]);
    app.put("/admin/settings/bookings")
        .json(form("18:00", json!([])))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("hours.1.0.end", "The end time must be after the start time.")]);
    app.put("/admin/settings/bookings")
        .json(form("09:00", json!([{ "from": "2026-12-26", "to": "2026-12-24" }])))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("closed.0.to", "The last closed day can’t be before the first.")]);
    let mut bad = form("09:00", json!([]));
    bad["timezone"] = json!("Mars/Base");
    bad["interval"] = json!(7);
    bad["days_ahead"] = json!(0);
    app.put("/admin/settings/bookings")
        .json(bad)
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            ("timezone", "Select a time zone."),
            ("interval", "Select how often start times come."),
            ("days_ahead", "Enter a whole number from 1 to 365."),
        ]);
}

#[laravel::test]
async fn the_private_calendar_link_can_be_made_replaced_and_served(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    let owner = owner().await;
    app.get(format!("/booking/feed/{}.ics", "b".repeat(48)))
        .await
        .assert_not_found();

    let made = app.post("/admin/settings/bookings/feed").acting_as(&owner).await;
    assert_eq!(
        toast(&made),
        "New calendar link made. Subscribe to it again in your calendar app."
    );
    let page = app.get("/admin/settings/bookings").acting_as(&owner).await;
    let url: String = page
        .assert_inertia()
        .prop("feed_url")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();
    let path = &url[url.find("/booking/feed/").unwrap()..];
    let token = path.trim_start_matches("/booking/feed/").trim_end_matches(".ics");
    assert_eq!(token.len(), 48);

    create!(Booking::factory().starting(at("2026-11-20 10:00"), 60) {
        name: Some("Ada Lovelace".to_owned()),
    })
    .await
    .unwrap();
    create!(Booking::factory().cancelled() { name: Some("Cancelled Person".to_owned()) })
        .await
        .unwrap();
    create!(Booking::factory().starting(at("2026-09-01 10:00"), 60) {
        name: Some("Long Ago".to_owned()),
    })
    .await
    .unwrap();

    let feed = app.get(path).await;
    feed.assert_ok()
        .assert_header_contains("content-type", "text/calendar")
        .assert_header_contains("cache-control", "private")
        .assert_see("Ada Lovelace")
        .assert_see("DTSTART:20261120T100000Z")
        .assert_dont_see("Cancelled Person")
        .assert_dont_see("Long Ago");
    feed.assert_cookie_missing("laravel_session");

    app.post("/admin/settings/bookings/feed").acting_as(&owner).await;
    app.get(path).await.assert_not_found();
    app.get("/booking/feed/short.ics").await.assert_not_found();

    let viewer = user_with(&["settings.view"]).await;
    app.post("/admin/settings/bookings/feed")
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.put("/admin/settings/bookings")
        .json(json!({}))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.get("/admin/settings/bookings")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("can_edit", false);
}

#[laravel::test]
async fn booking_activity_links_to_the_booking_while_it_exists(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    let owner = owner().await;
    let kept = booking("Kept", "2026-11-20 10:00").await;
    booking_actions::cancel(&kept, BookingActor::Owner).await.unwrap();
    app.travel(1.minutes());

    app.get("/admin/settings/activity")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("activities.data", |rows| {
            rows.iter().any(|row| {
                row["subject_type"] == "booking" && row["subject_url"] == format!("/admin/bookings/{}", kept.id)
            })
        });
}

#[laravel::test]
async fn an_expired_booking_is_kept_while_its_checkout_could_still_be_paid(app: Application) {
    let owner = owner().await;
    let order = create!(Order::factory() {
        status: OrderStatus::Cancelled,
        expires_at: Some((laravel::now() + 5.minutes()).timestamp()),
    })
    .await
    .unwrap();
    let expired = create!(Booking::factory() {
        status: BookingStatus::Expired,
        order_id: Some(order.id),
    })
    .await
    .unwrap();

    app.delete(format!("/admin/bookings/{}", expired.id))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert!(reload(&expired).await.is_some());

    app.travel(16.minutes());
    app.delete(format!("/admin/bookings/{}", expired.id))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert!(reload(&expired).await.is_none());
}

#[laravel::test]
async fn adding_a_booking_checks_the_service_length_and_details(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let owner = owner().await;
    let service = bookable_service().await;

    app.post("/admin/bookings")
        .json(json!({
            "service": (service.id + 100).to_string(),
            "day": "2026-11-18",
            "time": "9:00",
            "name": "N".repeat(121),
            "email": format!("{}@example.com", "a".repeat(250)),
            "phone": "5".repeat(41),
            "notes": "n".repeat(2001),
        }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            ("service", "Select a service."),
            ("time", "Pick a time."),
            ("name", "Use 120 characters or fewer."),
            ("email", "Use 255 characters or fewer."),
            ("phone", "Use 40 characters or fewer."),
            ("notes", "Use 2000 characters or fewer."),
        ]);
    app.post("/admin/bookings")
        .json(json!({ "service": "blocked", "day": "2026-11-18", "time": "10:00", "duration": "725" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("duration", "Enter a length from 5 to 720 minutes.")]);
    app.post("/admin/bookings")
        .json(json!({ "service": "blocked", "day": "2026-11-18", "time": "10:00", "duration": null }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("duration", "Enter a length in minutes.")]);
    app.post("/admin/bookings")
        .json(json!({ "service": "", "day": "2026-11-18", "time": "10:00", "duration": 60 }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("service", "Select a service.")]);
    let added = app
        .post("/admin/bookings")
        .json(json!({ "service": service.id.to_string(), "day": "2026-11-18", "time": "10:00" }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&added), "Booking added.");
    assert_eq!(Booking::query().sole().await.unwrap().service_name, "Coaching call");
}

#[laravel::test]
async fn times_skipped_by_a_clock_change_are_refused(app: Application) {
    app.travel_to(at("2026-03-01 08:00"));
    settings::set([("booking_timezone".to_owned(), json!("America/Toronto"))])
        .await
        .unwrap();
    let owner = owner().await;
    let gap = "That time doesn’t exist on that day because the clocks change.";

    app.post("/admin/bookings")
        .json(json!({ "service": "blocked", "day": "2026-03-08", "time": "02:30", "duration": 30 }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("time", gap)]);
    let booking = booking("Ada", "2026-03-05 15:00").await;
    app.post(format!("/admin/bookings/{}/move", booking.id))
        .json(json!({ "day": "2026-03-08", "time": "02:15" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("time", gap)]);
    assert_eq!(Booking::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn the_list_offers_services_and_the_booking_page_shows_its_language(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    let owner = owner().await;
    let service = bookable_service().await;
    let untitled_type = service.record_type_id;
    Record::factory()
        .published()
        .state(move |record, _| record.record_type_id(untitled_type).data(Some(json!({}))))
        .create()
        .await
        .unwrap();
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    let short = create!(Booking::factory().starting(at("2026-11-18 10:00"), 1) { locale: "fr" })
        .await
        .unwrap();

    let list = app.get("/admin/bookings").acting_as(&owner).await;
    let titles: Vec<Value> = list
        .assert_inertia()
        .prop("services")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|option| option["title"].clone())
        .collect();
    assert_eq!(titles, [json!("Coaching call"), json!("Untitled")]);

    app.get(format!("/admin/bookings/{}", short.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("booking.length", "1 minute")
        .equals("booking.locale", "FR");
}

#[laravel::test]
async fn availability_settings_explain_bad_end_times_breaks_and_missing_closed_days(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/bookings")
        .json(json!({
            "timezone": "UTC",
            "hours": { "2": [{ "start": "09:00", "end": "17:03" }] },
            "interval": "30",
            "buffer": [],
            "notice": 24,
            "days_ahead": 60,
            "cutoff": 24,
            "reminder": 24,
            "closed": [{ "from": "", "to": "" }],
        }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            (
                "hours.2.0.end",
                "Use an end time on a 5-minute step, like 17:00, or 24:00 for midnight.",
            ),
            ("buffer", "Select a break length."),
            ("closed.0.from", "Pick the first closed day."),
            ("closed.0.to", "Pick the last closed day."),
        ]);
    assert!(settings::uncached(&["booking_hours"]).await.unwrap().is_empty());
}

#[laravel::test]
async fn moving_or_cancelling_a_booking_clears_its_clash(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let _mail = mail::fake();
    let moving = booking("Ada", "2026-11-18 10:00").await;
    let cancelling = booking("Grace", "2026-11-19 10:00").await;
    for clashing in [&moving, &cancelling] {
        let mut flagged = clashing.clone();
        update!(flagged { clashed: true }).await.unwrap();
    }
    assert!(reload(&moving).await.unwrap().clashed);

    let moved = booking_actions::reschedule(
        &reload(&moving).await.unwrap(),
        at("2026-11-18 14:00"),
        BookingActor::Owner,
    )
    .await
    .unwrap();
    assert!(
        booking_actions::cancel(&reload(&cancelling).await.unwrap(), BookingActor::Owner)
            .await
            .unwrap()
    );

    assert!(!moved.clashed);
    assert!(!reload(&cancelling).await.unwrap().clashed);
}

#[laravel::test]
async fn a_booking_cancelled_in_the_meantime_cannot_be_moved(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let _mail = mail::fake();
    let opened = booking("Ada", "2026-11-18 10:00").await;
    assert!(booking_actions::cancel(&opened, BookingActor::Customer).await.unwrap());

    let refused = booking_actions::reschedule(&opened, at("2026-11-18 14:00"), BookingActor::Owner)
        .await
        .unwrap_err();

    assert!(
        refused.to_string().contains("This booking can no longer be moved."),
        "{refused}"
    );
    let kept = reload(&opened).await.unwrap();
    assert_eq!(kept.status, BookingStatus::Cancelled);
    assert_eq!(kept.starts_at, at("2026-11-18 10:00"));
}

#[laravel::test]
async fn admin_search_leaves_bookings_out_until_used_and_from_roles_without_access(app: Application) {
    open_booking_hours().await;
    let owner = owner().await;

    let before: Value = app.get("/admin/search?q=book").acting_as(&owner).await.json();
    assert!(!before.to_string().contains("/admin/bookings"));
    let hours: Value = app.get("/admin/search?q=availability").acting_as(&owner).await.json();
    assert!(!hours.to_string().contains("/admin/settings/bookings"));

    bookable_service().await;
    booking("Grace Hopper", "2026-12-20 10:00").await;

    let found: Value = app.get("/admin/search?q=grace").acting_as(&owner).await.json();
    assert!(found.to_string().contains("Grace Hopper"));
    let hidden: Value = app
        .get("/admin/search?q=grace")
        .acting_as(&user_with(&["pages.view"]).await)
        .await
        .json();
    assert!(!hidden.to_string().contains("Grace Hopper"));
    assert!(!hidden.to_string().contains("/admin/bookings"));
}

#[laravel::test]
async fn only_time_blocked_by_staff_is_called_blocked(app: Application) {
    app.travel_to(at("2026-11-16 08:00"));
    open_booking_hours().await;
    let owner = owner().await;
    let mut visit = booking("Visitor", "2026-11-17 10:00").await;
    update!(visit { name: None }).await.unwrap();
    app.post("/admin/bookings")
        .acting_as(&owner)
        .json(json!({ "service": "blocked", "day": "2026-11-18", "time": "10:00", "duration": 30 }))
        .await
        .assert_valid(&[]);

    app.get("/admin/bookings")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("bookings.data", |rows| {
            rows.iter().map(|row| row["blocked"] == true).eq([false, true])
        });
    app.get(format!("/admin/bookings/{}", visit.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("booking.blocked", false);
}
