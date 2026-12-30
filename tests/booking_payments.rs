use std::collections::BTreeMap;

use app::localization;
use app::models::behaviours::{BlockInput, HasBlocks};
use app::models::{
    Block, Booking, BookingActor, BookingClaim, BookingStatus, HasSlugs, HasTranslations, Order, OrderStatus, Page,
    Record, RecordType,
};
use app::services::booking_actions::{self, BookingDetails};
use app::services::booking_messages::{BookingAlert, BookingUpdate};
use app::services::order_messages::{OrderConfirmation, OrderReceived};
use app::services::orders;
use app::services::{image_service, settings, site_forms, stripe};
use laravel::http::client::{self, HttpFake, Request};
use laravel::mail;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Map, Value, json};

type Route = (&'static str, &'static str, u16, Value);

fn at(time: &str) -> Timestamp {
    format!("{}:00Z", time.replace(' ', "T")).parse().unwrap()
}

fn fake_stripe(routes: Vec<Route>) -> HttpFake {
    client::fake()
        .with("https://api.stripe.com/*", move |request: &Request| {
            let path = request
                .url()
                .trim_start_matches(stripe::API)
                .split('?')
                .next()
                .unwrap_or_default()
                .to_owned();
            let method = request.method().as_str();
            routes
                .iter()
                .find(|(route_method, route_path, _, _)| *route_method == method && path == *route_path)
                .map_or_else(
                    || {
                        client::response().status(599).json(
                            json!({ "error": { "message": format!("Unexpected Stripe request: {method} {path}") } }),
                        )
                    },
                    |(_, _, status, body)| client::response().status(*status).json(body.clone()),
                )
        })
        .prevent_stray_requests()
}

fn sent(http: &HttpFake, method: &str, path: &str) -> Vec<Value> {
    http.sent()
        .iter()
        .filter(|request| {
            request.method().as_str() == method
                && request.url().trim_start_matches(stripe::API).split('?').next() == Some(path)
        })
        .map(Request::data)
        .collect()
}

fn paid_session(id: &str) -> Route {
    let path: &'static str = Box::leak(format!("/v1/checkout/sessions/{id}").into_boxed_str());

    (
        "GET",
        path,
        200,
        json!({
            "id": id,
            "object": "checkout.session",
            "status": "complete",
            "payment_status": "paid",
            "amount_subtotal": 5000,
            "amount_total": 5000,
            "customer_details": { "email": "ada@example.com", "name": "Ada" },
            "payment_intent": "pi_booking",
        }),
    )
}

async fn set(values: Value) {
    settings::set(
        values
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone())),
    )
    .await
    .unwrap();
}

async fn connect_stripe() {
    set(json!({
        "stripe_publishable_key": "pk_test_shop",
        "stripe_secret_key": "sk_test_shop",
        "stripe_webhook_secret": "whsec_shop",
        "currency": "USD",
    }))
    .await;
}

async fn open_booking_hours() {
    let every_day: Map<String, Value> = (1..=7)
        .map(|weekday| (weekday.to_string(), json!([{ "start": "09:00", "end": "12:00" }])))
        .collect();
    set(json!({
        "booking_timezone": "UTC",
        "booking_hours": every_day,
        "booking_interval": 60,
        "booking_notice_hours": 0,
        "booking_days_ahead": 60,
        "booking_cancel_cutoff_hours": 24,
        "mail_host": "smtp.acme.test",
        "mail_username": "postmaster",
        "mail_password": "secret-12345678",
        "mail_from_address": "bookings@acme.test",
        "contact_email": "owner@acme.test",
    }))
    .await;
}

async fn service(charges: bool) -> Record {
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
        "heading": { "en": "Massage" },
        "current_price": "50",
        "charge_when_booking": charges,
    });

    Record::factory()
        .published()
        .state(move |record, _| record.record_type_id(record_type.id).data(Some(data.clone())))
        .create()
        .await
        .unwrap()
}

async fn held_booking(session_id: &str) -> Booking {
    let service = service(true).await;
    let booking = booking_actions::create(
        Some(&service),
        at("2026-11-18 10:00"),
        BookingDetails {
            name: Some("Ada".to_owned()),
            email: Some("ada@example.com".to_owned()),
            ..BookingDetails::default()
        },
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap();
    Order::query()
        .filter(Order::id.eq(booking.order_id.unwrap()))
        .update()
        .stripe_session_id(Some(session_id.to_owned()))
        .await
        .unwrap();

    booking
}

async fn reload(booking: &Booking) -> Booking {
    Booking::find(booking.id).await.unwrap().unwrap()
}

async fn order_of(booking: &Booking) -> Order {
    Order::find(booking.order_id.unwrap()).await.unwrap().unwrap()
}

async fn claims(booking: &Booking) -> u64 {
    BookingClaim::query()
        .filter(BookingClaim::booking_id.eq(booking.id))
        .count()
        .await
        .unwrap()
}

async fn webhook(app: &Application, kind: &str, object: Value) -> TestResponse {
    let payload = json!({ "id": "evt_1", "type": kind, "data": { "object": object } }).to_string();
    let timestamp = laravel::now().timestamp().as_second();
    let signature = image_service::signature(b"whsec_shop", &format!("{timestamp}.{payload}"));

    app.post("/stripe/webhook")
        .header("content-type", "application/json")
        .header("stripe-signature", format!("t={timestamp},v1={signature}"))
        .body(payload)
        .await
}

async fn booking_block(services: &[&Record]) -> Block {
    let page = Page::factory().published().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Book".to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();
    let mut content = app::blocks::BlockType::Booking.default_content();
    content["recordIds"] = json!(services.iter().map(|service| service.id).collect::<Vec<_>>());
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "booking".to_owned(),
        content: content.as_object().cloned().unwrap_or_default(),
    }])
    .await
    .unwrap();

    Block::query().latest(Block::id).first().await.unwrap().unwrap()
}

fn setup(app: &Application) {
    app.travel_to(at("2026-11-16 08:00"));
}

#[laravel::test]
async fn a_paid_service_holds_the_time_and_sends_the_visitor_to_stripe(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let massage = service(true).await;
    let block = booking_block(&[&massage]).await;
    let http = fake_stripe(vec![(
        "POST",
        "/v1/checkout/sessions",
        200,
        json!({ "id": "cs_hold", "object": "checkout.session", "url": "https://checkout.stripe.com/c/pay/cs_hold" }),
    )]);
    let mail = mail::fake();
    let started = site_forms::started_token();
    app.travel(5.seconds());

    let response = app
        .post(format!("/booking/{}", block.id))
        .json(json!({
            "service": massage.id,
            "start": "2026-11-18T10:00:00Z",
            "name": "Ada",
            "email": "ada@example.com",
            "timezone": "UTC",
            "website": "",
            "started": started,
        }))
        .await;
    response
        .assert_ok()
        .assert_json_path("redirect", "https://checkout.stripe.com/c/pay/cs_hold");

    let booking = Booking::query().sole().await.unwrap();
    assert_eq!(booking.status, BookingStatus::PendingPayment);
    assert_eq!(booking.confirmed_at, None);
    assert_eq!(claims(&booking).await, 12);
    let order = order_of(&booking).await;
    assert_eq!((order.status, order.total_amount), (OrderStatus::Pending, 5000));
    assert_eq!(order.stripe_session_id.as_deref(), Some("cs_hold"));
    assert_eq!(order.expires_at, Some(at("2026-11-16 08:35") + 5.seconds()));
    let params = &sent(&http, "POST", "/v1/checkout/sessions")[0];
    assert_eq!(params["line_items[0][price_data][unit_amount]"], "5000");
    assert_eq!(params["metadata[booking_reference]"], booking.reference.as_str());
    assert_eq!(params["locale"], "en");
    assert!(
        params["success_url"]
            .as_str()
            .unwrap()
            .ends_with("?session_id={CHECKOUT_SESSION_ID}")
    );
    assert!(params["cancel_url"].as_str().unwrap().ends_with("?cancelled=1"));
    mail.assert_queued_times::<BookingUpdate>(0);
    mail.assert_queued_times::<BookingAlert>(0);
}

#[laravel::test]
async fn paid_services_ask_for_payment_and_need_the_hold_as_notice(app: Application) {
    open_booking_hours().await;
    connect_stripe().await;
    let massage = service(true).await;
    let free = service(false).await;
    booking_block(&[&massage, &free]).await;

    let html = app.get("/book").await.assert_ok().text();
    let start = html.find("data-props='").unwrap() + "data-props='".len();
    let end = start + html[start..].find('\'').unwrap();
    let props: Value = serde_json::from_str(&html[start..end].replace("&quot;", "\"").replace("&amp;", "&")).unwrap();
    assert_eq!(props["services"][0]["charges"], true);
    assert_eq!(props["services"][0]["charge_price"], "$50.00");
    assert_eq!(props["services"][1]["charges"], false);
    assert_eq!(props["pay"], "Continue to payment");

    app.travel_to(at("2026-11-16 08:30"));
    let error = booking_actions::create(
        Some(&massage),
        at("2026-11-16 09:00"),
        BookingDetails::default(),
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap_err();
    assert!(format!("{error:?}").contains("That time is no longer available."));
}

#[laravel::test]
async fn the_booking_is_confirmed_instead_of_sending_order_emails_once_paid(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let booking = held_booking("cs_hold").await;
    let _http = fake_stripe(vec![paid_session("cs_hold")]);
    let mail = mail::fake();

    webhook(&app, "checkout.session.completed", json!({ "id": "cs_hold" }))
        .await
        .assert_ok();

    let confirmed = reload(&booking).await;
    assert_eq!(confirmed.status, BookingStatus::Confirmed);
    assert!(confirmed.confirmed_at.is_some());
    assert_eq!(order_of(&booking).await.status, OrderStatus::Paid);
    assert_eq!(Order::awaiting_fulfilment_count().await.unwrap(), 0);
    mail.assert_queued_times::<BookingUpdate>(1);
    mail.assert_queued_times::<BookingAlert>(1);
    mail.assert_queued_times::<OrderConfirmation>(0);
    mail.assert_queued_times::<OrderReceived>(0);

    orders::fulfil("cs_hold").await.unwrap();
    mail.assert_queued_times::<BookingUpdate>(1);
}

#[laravel::test]
async fn a_booking_cancelled_before_its_payment_arrived_stays_cancelled(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let booking = held_booking("cs_hold").await;
    Booking::query()
        .filter(Booking::id.eq(booking.id))
        .update()
        .status(BookingStatus::Cancelled)
        .await
        .unwrap();
    let mail = mail::fake();

    assert!(
        booking_actions::confirm_payment(&order_of(&booking).await)
            .await
            .unwrap()
    );
    assert_eq!(reload(&booking).await.status, BookingStatus::Cancelled);
    mail.assert_queued_times::<BookingUpdate>(0);
    mail.assert_queued_times::<BookingAlert>(0);

    let plain = Order::factory().create().await.unwrap();
    assert!(!booking_actions::confirm_payment(&plain).await.unwrap());
}

#[laravel::test]
async fn an_expired_checkout_frees_the_time(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let booking = held_booking("cs_hold").await;

    webhook(
        &app,
        "checkout.session.expired",
        json!({ "id": "cs_hold", "metadata": { "order_id": booking.order_id.unwrap().to_string() } }),
    )
    .await
    .assert_ok();

    let expired = reload(&booking).await;
    assert_eq!(expired.status, BookingStatus::Expired);
    assert_eq!(expired.cancelled_by, Some(BookingActor::System));
    assert_eq!(claims(&booking).await, 0);
    assert_eq!(order_of(&booking).await.status, OrderStatus::Cancelled);
}

#[laravel::test]
async fn a_late_payment_takes_the_time_back_when_it_is_still_free(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let booking = held_booking("cs_hold").await;
    orders::release(&order_of(&booking).await).await.unwrap();
    let _http = fake_stripe(vec![paid_session("cs_hold")]);
    let mail = mail::fake();

    orders::fulfil("cs_hold").await.unwrap();

    let confirmed = reload(&booking).await;
    assert_eq!(confirmed.status, BookingStatus::Confirmed);
    assert!(!confirmed.clashed);
    assert_eq!(confirmed.cancelled_at, None);
    assert_eq!(claims(&booking).await, 12);
    mail.assert_queued_times::<BookingUpdate>(1);
}

#[laravel::test]
async fn a_late_payment_whose_time_was_taken_is_flagged(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let booking = held_booking("cs_hold").await;
    orders::release(&order_of(&booking).await).await.unwrap();
    let other = Booking::factory()
        .starting(at("2026-11-18 10:00"), 60)
        .create()
        .await
        .unwrap();
    booking_actions::claim(&other).await.unwrap();
    let _http = fake_stripe(vec![paid_session("cs_hold")]);
    let mail = mail::fake();

    orders::fulfil("cs_hold").await.unwrap();

    let confirmed = reload(&booking).await;
    assert_eq!(confirmed.status, BookingStatus::Confirmed);
    assert!(confirmed.clashed);
    assert_eq!(claims(&booking).await, 0);
    mail.assert_queued_times::<BookingUpdate>(0);
    mail.assert_queued_where::<BookingAlert>(|email| email.subject().contains("late payment"));
}

#[laravel::test]
async fn the_time_is_let_go_when_stripe_cannot_start_the_checkout(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let booking = held_booking("cs_hold").await;
    let _http = fake_stripe(vec![(
        "POST",
        "/v1/checkout/sessions",
        500,
        json!({ "error": { "message": "Stripe is down" } }),
    )]);

    let error = booking_actions::start_checkout(&booking, None).await.unwrap_err();
    assert!(stripe::is_stripe_error(&error));
    assert_eq!(reload(&booking).await.status, BookingStatus::Expired);
}

#[laravel::test]
async fn unpaid_holds_are_freed_even_while_stripe_is_disconnected(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let booking = held_booking("cs_hold").await;
    set(json!({ "stripe_secret_key": "" })).await;

    app.travel(39.minutes());
    app.command("wireup:send-booking-reminders").await.assert_successful();
    assert_eq!(reload(&booking).await.status, BookingStatus::PendingPayment);

    app.travel(2.minutes());
    app.command("wireup:send-booking-reminders").await.assert_successful();
    assert_eq!(reload(&booking).await.status, BookingStatus::Expired);
}

#[laravel::test]
async fn the_manage_page_confirms_on_return_and_cancels_when_payment_is_abandoned(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let paid = held_booking("cs_paid").await;
    let _http = fake_stripe(vec![
        paid_session("cs_paid"),
        (
            "POST",
            "/v1/checkout/sessions/cs_left/expire",
            200,
            json!({ "id": "cs_left", "status": "expired" }),
        ),
    ]);
    let _mail = mail::fake();

    let waiting = Booking::query().sole().await.unwrap();
    app.get(format!("/booking/manage/{}", waiting.manage_token))
        .await
        .assert_see("We are waiting for your payment to go through.")
        .assert_see("location.replace");

    app.get(format!("/booking/manage/{}?session_id=cs_other", paid.manage_token))
        .await
        .assert_ok();
    assert_eq!(reload(&paid).await.status, BookingStatus::PendingPayment);
    app.get(format!("/booking/manage/{}?session_id=cs_paid", paid.manage_token))
        .await
        .assert_ok()
        .assert_dont_see("location.replace");
    assert_eq!(reload(&paid).await.status, BookingStatus::Confirmed);

    let open_hours_again = at("2026-11-19 10:00");
    let left = booking_actions::create(
        Some(&Record::find(paid.record_id.unwrap()).await.unwrap().unwrap()),
        open_hours_again,
        BookingDetails::default(),
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap();
    Order::query()
        .filter(Order::id.eq(left.order_id.unwrap()))
        .update()
        .stripe_session_id(Some("cs_left".to_owned()))
        .await
        .unwrap();
    app.get(format!("/booking/manage/{}?cancelled=1", left.manage_token))
        .await
        .assert_ok()
        .assert_see("This booking was not paid, so the time was released.");
    assert_eq!(reload(&left).await.status, BookingStatus::Expired);
    assert_eq!(order_of(&left).await.status, OrderStatus::Cancelled);
}

#[laravel::test]
async fn staff_bookings_and_free_services_never_take_payment(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let massage = service(true).await;
    let _mail = mail::fake();

    let by_owner = booking_actions::create(
        Some(&massage),
        at("2026-11-18 10:00"),
        BookingDetails::default(),
        None,
        BookingActor::Owner,
    )
    .await
    .unwrap();
    let free = booking_actions::create(
        Some(&service(false).await),
        at("2026-11-18 11:00"),
        BookingDetails::default(),
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap();

    for booking in [by_owner, free] {
        assert_eq!(booking.status, BookingStatus::Confirmed);
        assert_eq!(booking.order_id, None);
    }
    assert_eq!(Order::query().count().await.unwrap(), 0);
}

async fn unaddressed_hold() -> Booking {
    let booking = booking_actions::create(
        Some(&service(true).await),
        at("2026-11-19 10:00"),
        BookingDetails::default(),
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap();
    Order::query()
        .filter(Order::id.eq(booking.order_id.unwrap()))
        .update()
        .expires_at(None::<Timestamp>)
        .await
        .unwrap();

    booking
}

#[laravel::test]
async fn a_checkout_for_a_hold_follows_the_shops_tax_settings(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    set(json!({ "shop_automatic_tax": true, "shop_prices_include_tax": true })).await;
    let http = fake_stripe(vec![(
        "POST",
        "/v1/checkout/sessions",
        200,
        json!({ "id": "cs_tax", "object": "checkout.session", "url": "https://checkout.stripe.com/c/pay/cs_tax" }),
    )]);
    let booking = unaddressed_hold().await;

    let url = booking_actions::start_checkout(&booking, None).await.unwrap();
    set(json!({ "shop_prices_include_tax": false })).await;
    localization::with_locale("fr", booking_actions::start_checkout(&booking, None))
        .await
        .unwrap();

    assert_eq!(url, "https://checkout.stripe.com/c/pay/cs_tax");
    assert_eq!(order_of(&booking).await.stripe_session_id.as_deref(), Some("cs_tax"));
    let sessions = sent(&http, "POST", "/v1/checkout/sessions");
    assert_eq!(sessions[0]["line_items[0][price_data][tax_behavior]"], "inclusive");
    assert_eq!(sessions[1]["line_items[0][price_data][tax_behavior]"], "exclusive");
    assert_eq!(sessions[1]["locale"], "fr");
    assert_eq!(sessions[0]["automatic_tax[enabled]"], "true");
    assert!(sessions[0].get("customer_email").is_none());
    assert!(sessions[0].get("expires_at").is_none());
}

#[laravel::test]
async fn a_booking_without_an_order_has_no_checkout(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let http = fake_stripe(vec![]);
    let _mail = mail::fake();
    let free = booking_actions::create(
        Some(&service(false).await),
        at("2026-11-18 10:00"),
        BookingDetails::default(),
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap();

    let error = booking_actions::start_checkout(&free, None).await.unwrap_err();

    assert!(!stripe::is_stripe_error(&error));
    http.assert_nothing_sent();
}

#[laravel::test]
async fn booking_again_lets_go_of_the_visitors_previous_unpaid_hold(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let massage = service(true).await;
    let block = booking_block(&[&massage]).await;
    let earlier = held_booking("cs_earlier").await;
    let stuck = held_booking_at("cs_stuck", "2026-11-20 10:00").await;
    let down = || {
        client::response()
            .status(500)
            .json(json!({ "error": { "message": "Stripe is down" } }))
    };
    let http = client::fake()
        .with(
            &format!("{}/v1/checkout/sessions/cs_earlier/expire", stripe::API),
            client::response().json(json!({ "id": "cs_earlier", "status": "expired" })),
        )
        .with(&format!("{}/v1/checkout/sessions/cs_stuck/expire", stripe::API), down())
        .with(&format!("{}/v1/checkout/sessions/cs_stuck*", stripe::API), down())
        .with(
            &format!("{}/v1/checkout/sessions", stripe::API),
            client::sequence()
                .push(
                    client::response()
                        .json(json!({ "id": "cs_next_1", "url": "https://checkout.stripe.com/c/pay/cs_next_1" })),
                )
                .push(
                    client::response()
                        .json(json!({ "id": "cs_next_2", "url": "https://checkout.stripe.com/c/pay/cs_next_2" })),
                ),
        )
        .prevent_stray_requests();
    let started = site_forms::started_token();
    app.travel(5.seconds());
    let book = |start: &str| {
        json!({
            "service": massage.id,
            "start": start,
            "name": "Ada",
            "email": "ada@example.com",
            "timezone": "UTC",
            "website": "",
            "started": started,
        })
    };

    app.post(format!("/booking/{}", block.id))
        .with_session(json!({ booking_actions::HOLD_SESSION_KEY: earlier.id }))
        .json(book("2026-11-21T10:00:00Z"))
        .await
        .assert_ok();
    app.post(format!("/booking/{}", block.id))
        .with_session(json!({ booking_actions::HOLD_SESSION_KEY: stuck.id }))
        .json(book("2026-11-22T10:00:00Z"))
        .await
        .assert_ok();

    assert_eq!(reload(&earlier).await.status, BookingStatus::Expired);
    assert_eq!(order_of(&earlier).await.status, OrderStatus::Cancelled);
    assert_eq!(reload(&stuck).await.status, BookingStatus::PendingPayment);
    assert_eq!(sent(&http, "POST", "/v1/checkout/sessions").len(), 2);
}

async fn held_booking_at(session_id: &str, start: &str) -> Booking {
    let booking = booking_actions::create(
        Some(&service(true).await),
        at(start),
        BookingDetails::default(),
        None,
        BookingActor::Customer,
    )
    .await
    .unwrap();
    Order::query()
        .filter(Order::id.eq(booking.order_id.unwrap()))
        .update()
        .stripe_session_id(Some(session_id.to_owned()))
        .await
        .unwrap();

    booking
}

#[laravel::test]
async fn a_payment_confirmed_twice_at_once_is_announced_once(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let booking = held_booking("cs_twice").await;
    let order = order_of(&booking).await;
    let mail = mail::fake();

    let (first, second) = tokio::join!(
        booking_actions::confirm_payment(&order),
        booking_actions::confirm_payment(&order)
    );

    assert!(first.unwrap() && second.unwrap());
    assert_eq!(reload(&booking).await.status, BookingStatus::Confirmed);
    mail.assert_queued_times::<BookingUpdate>(1);
}

#[laravel::test]
async fn lapsed_holds_are_left_to_stripe_while_it_is_connected(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let booking = held_booking("cs_lapsed").await;
    app.travel(41.minutes());

    assert_eq!(booking_actions::release_lapsed_holds().await.unwrap(), 0);
    assert_eq!(reload(&booking).await.status, BookingStatus::PendingPayment);
}

#[laravel::test]
async fn the_visitor_is_told_when_stripe_cannot_take_the_payment(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let massage = service(true).await;
    let block = booking_block(&[&massage]).await;
    let _http = fake_stripe(vec![(
        "POST",
        "/v1/checkout/sessions",
        500,
        json!({ "error": { "message": "Stripe is down" } }),
    )]);
    let _mail = mail::fake();
    let started = site_forms::started_token();
    app.travel(5.seconds());

    app.post(format!("/booking/{}", block.id))
        .json(json!({
            "service": massage.id,
            "start": "2026-11-18T10:00:00Z",
            "name": "Ada",
            "email": "ada@example.com",
            "timezone": "UTC",
            "website": "",
            "started": started,
        }))
        .await
        .assert_invalid_messages(&[("form", "Payment is not available right now. Please try again later.")]);

    assert_eq!(Booking::query().sole().await.unwrap().status, BookingStatus::Expired);
}

#[laravel::test]
async fn the_manage_page_still_opens_while_stripe_is_unreachable(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let held = held_booking("cs_down").await;
    let http = fake_stripe(Vec::new());
    let _mail = mail::fake();

    app.get(format!("/booking/manage/{}?session_id=cs_down", held.manage_token))
        .await
        .assert_ok()
        .assert_see("We are waiting for your payment to go through.");
    app.get(format!("/booking/manage/{}?cancelled=1", held.manage_token))
        .await
        .assert_ok()
        .assert_see("We are waiting for your payment to go through.");

    assert_eq!(reload(&held).await.status, BookingStatus::PendingPayment);
    assert_eq!(order_of(&held).await.status, OrderStatus::Pending);
    assert_eq!(sent(&http, "POST", "/v1/checkout/sessions/cs_down/expire").len(), 1);
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_failure_after_the_payment_is_checked_is_not_hidden_and_is_retried(app: Application) {
    setup(&app);
    open_booking_hours().await;
    connect_stripe().await;
    let returned = held_booking("cs_paid").await;
    let abandoned = held_booking_at("cs_late", "2026-11-19 10:00").await;
    let _http = fake_stripe(vec![paid_session("cs_paid"), paid_session("cs_late")]);
    let _mail = mail::fake();
    laravel::db::query!("ALTER TABLE webhooks RENAME TO webhooks_away")
        .statement()
        .await
        .unwrap();

    app.get(format!("/booking/manage/{}?session_id=cs_paid", returned.manage_token))
        .await
        .assert_status(500);
    app.get(format!("/booking/manage/{}?cancelled=1", abandoned.manage_token))
        .await
        .assert_status(500);

    assert_eq!(order_of(&returned).await.status, OrderStatus::Paid);
    assert_eq!(order_of(&abandoned).await.status, OrderStatus::Paid);
    assert_eq!(order_of(&returned).await.followed_up_at, None);
    assert_eq!(reload(&returned).await.status, BookingStatus::PendingPayment);
    assert_eq!(reload(&abandoned).await.status, BookingStatus::PendingPayment);

    laravel::db::query!("ALTER TABLE webhooks_away RENAME TO webhooks")
        .statement()
        .await
        .unwrap();

    app.get(format!("/booking/manage/{}?session_id=cs_paid", returned.manage_token))
        .await
        .assert_ok();

    assert_eq!(reload(&returned).await.status, BookingStatus::Confirmed);
    assert!(order_of(&returned).await.followed_up_at.is_some());
}
