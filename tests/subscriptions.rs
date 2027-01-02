use std::collections::BTreeMap;

use app::localization;
use app::models::{
    Booking, BookingStatus, HasSlugs, HasTranslations, Locale, Record, RecordType, Role, Subscription,
    SubscriptionItem, User,
};
use app::services::{image_service, settings, stripe, subscriptions};
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

type Route = (&'static str, &'static str, u16, Value);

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

fn subscription_checkout() -> Vec<Route> {
    vec![
        (
            "POST",
            "/v1/customers",
            200,
            json!({ "id": "cus_new", "object": "customer" }),
        ),
        (
            "POST",
            "/v1/checkout/sessions",
            200,
            json!({ "id": "cs_sub", "object": "checkout.session", "url": "https://checkout.stripe.com/c/pay/cs_sub" }),
        ),
    ]
}

fn stripe_subscription(customer: &str, record: &Record) -> Value {
    let kind = Subscription::record_type_for(record.id);

    json!({
        "id": "sub_123",
        "object": "subscription",
        "customer": customer,
        "status": "active",
        "metadata": { "type": kind, "name": kind },
        "items": { "object": "list", "data": [{ "id": "si_1", "object": "subscription_item", "quantity": 1, "price": { "id": "price_1", "object": "price", "product": "prod_1" } }] },
    })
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

async fn configure_mail() {
    set(json!({
        "mail_host": "smtp.acme.test",
        "mail_username": "postmaster",
        "mail_password": "secret-12345678",
        "mail_from_address": "shop@acme.test",
    }))
    .await;
}

async fn subscription_record(billing: &str) -> (Record, RecordType) {
    let record_type = RecordType::factory()
        .state(|record_type, _| record_type.sellable(true).has_detail_page(true))
        .create()
        .await
        .unwrap();
    let record_type_id = record_type.id;
    let data = json!({ "current_price": "9.00", "billing": billing, "heading": { "en": "Studio membership" } });
    let record = Record::factory()
        .published()
        .state(move |record, _| record.record_type_id(record_type_id).data(Some(data.clone())))
        .create()
        .await
        .unwrap();
    record
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), "Studio membership".to_owned())]),
        )]))
        .await
        .unwrap();
    record.set_slugs().await.unwrap();

    (record, record_type)
}

async fn member(stripe_id: Option<&str>) -> User {
    let role = Role::preset("member").await.unwrap();
    let stripe_id = stripe_id.map(str::to_owned);

    create!(User::factory().role(&role) { password: "password", stripe_id: stripe_id })
        .await
        .unwrap()
}

async fn subscription_of(user: &User, kind: &str, stripe_id: &str, status: &str, ends_at: Option<Timestamp>) {
    create!(Subscription::factory() {
        user_id: user.id,
        r#type: kind,
        stripe_id: stripe_id,
        stripe_status: status,
        ends_at: ends_at,
    })
    .await
    .unwrap();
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

#[laravel::test]
async fn subscription_products_show_a_subscribe_button_with_the_billing_interval(app: Application) {
    connect_stripe().await;
    for (billing, note) in [
        ("Monthly", "Billed every month until you cancel."),
        ("Yearly", "Billed every year until you cancel."),
    ] {
        let (record, record_type) = subscription_record(billing).await;
        app.get(record.url(&record_type).await.unwrap())
            .await
            .assert_ok()
            .assert_see("Subscribe")
            .assert_see(note)
            .assert_see(&format!("/subscribe/{}", record.id))
            .assert_dont_see("Add to cart");
    }
}

#[laravel::test]
async fn a_guest_is_sent_to_sign_in_and_back_to_the_product(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![]);
    let (record, record_type) = subscription_record("Monthly").await;

    app.post(format!("/subscribe/{}", record.id))
        .await
        .assert_redirect_to("/login")
        .assert_session_has("url.intended", record.url(&record_type).await.unwrap());
    assert!(http.sent().is_empty());
}

#[laravel::test]
async fn subscribing_opens_stripe_checkout_for_a_recurring_price(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(subscription_checkout());
    let (record, _) = subscription_record("Monthly").await;
    let user = member(None).await;

    app.post(format!("/subscribe/{}", record.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("https://checkout.stripe.com/c/pay/cs_sub");

    let user = User::find(user.id).await.unwrap().unwrap();
    assert_eq!(user.stripe_id.as_deref(), Some("cus_new"));
    assert_eq!(sent(&http, "POST", "/v1/customers")[0]["email"], user.email.as_str());
    let params = &sent(&http, "POST", "/v1/checkout/sessions")[0];
    assert_eq!(params["mode"], "subscription");
    assert_eq!(params["customer"], "cus_new");
    assert_eq!(params["line_items[0][price_data][unit_amount]"], "900");
    assert_eq!(params["line_items[0][price_data][recurring][interval]"], "month");
    assert_eq!(
        params["subscription_data[metadata][type]"],
        format!("record-{}", record.id).as_str()
    );
    assert!(
        params["success_url"]
            .as_str()
            .unwrap()
            .contains("subscription_session={CHECKOUT_SESSION_ID}")
    );
    assert!(params.get("automatic_tax[enabled]").is_none());
}

#[laravel::test]
async fn subscribing_and_managing_billing_open_in_the_visitors_language(app: Application) {
    connect_stripe().await;
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    let mut routes = subscription_checkout();
    routes.push((
        "POST",
        "/v1/billing_portal/sessions",
        200,
        json!({ "id": "bps_1", "url": "https://billing.stripe.com/p/session/1" }),
    ));
    let http = fake_stripe(routes);
    let (mut record, _) = subscription_record("Monthly").await;
    update!(record {
        metadata: Some(json!({ "published_locales": ["en", "fr"] }))
    })
    .await
    .unwrap();
    let user = member(Some("cus_ada")).await;

    app.post(format!("/fr/subscribe/{}", record.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("https://checkout.stripe.com/c/pay/cs_sub");
    app.post("/fr/account/billing")
        .acting_as(&user)
        .await
        .assert_redirect_to("https://billing.stripe.com/p/session/1");

    assert_eq!(sent(&http, "POST", "/v1/checkout/sessions")[0]["locale"], "fr");
    assert_eq!(sent(&http, "POST", "/v1/billing_portal/sessions")[0]["locale"], "fr");
}

#[laravel::test]
async fn yearly_subscriptions_use_stripe_tax_when_the_shop_calculates_it(_app: Application) {
    connect_stripe().await;
    set(json!({ "shop_automatic_tax": true })).await;
    let http = fake_stripe(subscription_checkout());
    let (record, record_type) = subscription_record("Yearly").await;

    subscriptions::start_checkout(&member(None).await, &record, &record_type)
        .await
        .unwrap();

    let params = &sent(&http, "POST", "/v1/checkout/sessions")[0];
    assert_eq!(params["line_items[0][price_data][recurring][interval]"], "year");
    assert_eq!(params["line_items[0][price_data][tax_behavior]"], "exclusive");
    assert_eq!(params["automatic_tax[enabled]"], "true");
    assert_eq!(params["customer_update[address]"], "auto");
}

#[laravel::test]
async fn subscribing_is_refused_when_it_cannot_go_ahead(app: Application) {
    connect_stripe().await;
    configure_mail().await;
    let http = fake_stripe(vec![]);
    let (record, _) = subscription_record("Monthly").await;
    let role = Role::preset("member").await.unwrap();
    let unverified = create!(User::factory().role(&role).unverified() {}).await.unwrap();
    let subscriber = member(Some("cus_existing")).await;
    subscription_of(
        &subscriber,
        &format!("record-{}", record.id),
        "sub_existing",
        "active",
        None,
    )
    .await;
    let one_off = RecordType::factory()
        .state(|record_type, _| record_type.sellable(true).has_detail_page(true))
        .create()
        .await
        .unwrap();
    let product = Record::factory()
        .published()
        .state(move |record, _| {
            record
                .record_type_id(one_off.id)
                .data(Some(json!({ "current_price": "5" })))
        })
        .create()
        .await
        .unwrap();

    for (user, target, message) in [
        (
            &unverified,
            &record,
            "Confirm your email address from your account page before subscribing.",
        ),
        (&subscriber, &record, "You already subscribe to this."),
        (&subscriber, &product, "This subscription is no longer available."),
    ] {
        app.post(format!("/subscribe/{}", target.id))
            .acting_as(user)
            .from("/")
            .await
            .assert_invalid_messages(&[("subscribe", message)]);
    }
    assert!(http.sent().is_empty());
}

#[laravel::test]
async fn a_customer_stripe_does_not_know_can_subscribe_again_with_live_keys(app: Application) {
    connect_stripe().await;
    set(json!({ "stripe_publishable_key": "pk_live_shop", "stripe_secret_key": "sk_live_shop" })).await;
    let (record, _) = subscription_record("Monthly").await;
    let kind = format!("record-{}", record.id);

    for (status, answer) in [
        (404, json!({ "error": { "message": "No such customer: 'cus_old'" } })),
        (200, json!({ "id": "cus_old", "object": "customer", "deleted": true })),
    ] {
        let user = member(Some("cus_old")).await;
        subscription_of(&user, &kind, &format!("sub_old_{status}"), "active", None).await;
        let mut routes = subscription_checkout();
        routes.push(("GET", "/v1/customers/cus_old", status, answer));
        let http = fake_stripe(routes);

        app.post(format!("/subscribe/{}", record.id))
            .acting_as(&user)
            .await
            .assert_redirect_to("https://checkout.stripe.com/c/pay/cs_sub");

        assert_eq!(sent(&http, "POST", "/v1/checkout/sessions")[0]["customer"], "cus_new");
        let mut user = User::find(user.id).await.unwrap().unwrap();
        assert_eq!(user.stripe_id.as_deref(), Some("cus_new"));
        assert_eq!(subscriptions::of(&user).await.unwrap()[0].stripe_status, "canceled");
        update!(user { stripe_id: None }).await.unwrap();
    }
}

#[laravel::test]
async fn a_customer_is_kept_when_stripe_knows_them_or_cannot_be_reached(app: Application) {
    connect_stripe().await;
    set(json!({ "stripe_publishable_key": "pk_live_shop", "stripe_secret_key": "sk_live_shop" })).await;
    let (record, _) = subscription_record("Monthly").await;
    let user = member(Some("cus_ada")).await;
    subscription_of(&user, &format!("record-{}", record.id), "sub_live", "active", None).await;

    for (status, answer, message) in [
        (
            200,
            json!({ "id": "cus_ada", "object": "customer" }),
            "You already subscribe to this.",
        ),
        (
            500,
            json!({ "error": { "message": "Stripe is down" } }),
            "Subscribing is not available right now. Please try again later.",
        ),
    ] {
        let _http = fake_stripe(vec![("GET", "/v1/customers/cus_ada", status, answer)]);

        app.post(format!("/subscribe/{}", record.id))
            .acting_as(&user)
            .from("/")
            .await
            .assert_invalid_messages(&[("subscribe", message)]);

        let user = User::find(user.id).await.unwrap().unwrap();
        assert_eq!(user.stripe_id.as_deref(), Some("cus_ada"));
        assert_eq!(subscriptions::of(&user).await.unwrap()[0].stripe_status, "active");
    }
}

#[laravel::test]
async fn unverified_members_can_subscribe_while_email_is_not_set_up(_app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(subscription_checkout());
    let (record, record_type) = subscription_record("Monthly").await;
    let role = Role::preset("member").await.unwrap();
    let unverified = create!(User::factory().role(&role).unverified() {}).await.unwrap();

    let url = subscriptions::start_checkout(&unverified, &record, &record_type)
        .await
        .unwrap();
    assert_eq!(url, "https://checkout.stripe.com/c/pay/cs_sub");
}

#[laravel::test]
async fn members_hear_when_stripe_cannot_start_the_subscription(app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![(
        "POST",
        "/v1/customers",
        500,
        json!({ "error": { "message": "Stripe is down" } }),
    )]);
    let (record, _) = subscription_record("Monthly").await;

    app.post(format!("/subscribe/{}", record.id))
        .acting_as(&member(None).await)
        .from("/")
        .await
        .assert_invalid_messages(&[(
            "subscribe",
            "Subscribing is not available right now. Please try again later.",
        )]);
}

#[laravel::test]
async fn the_subscription_is_recorded_when_the_subscriber_comes_back(app: Application) {
    connect_stripe().await;
    let user = member(Some("cus_ada")).await;
    let (record, _) = subscription_record("Monthly").await;
    let http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_sub",
        200,
        json!({ "id": "cs_sub", "object": "checkout.session", "customer": "cus_ada", "subscription": stripe_subscription("cus_ada", &record) }),
    )]);

    app.get("/account?subscription_session=cs_sub")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Studio membership")
        .assert_see("Renews automatically")
        .assert_see("Manage billing");
    app.get("/account?subscription_session=cs_sub")
        .acting_as(&user)
        .await
        .assert_ok();

    let subscription = Subscription::query().sole().await.unwrap();
    assert_eq!(subscription.r#type, format!("record-{}", record.id));
    assert_eq!(subscription.stripe_price.as_deref(), Some("price_1"));
    assert_eq!(SubscriptionItem::query().count().await.unwrap(), 1);
    assert!(
        http.sent()
            .iter()
            .any(|request| request.url().contains("expand") && request.url().contains("subscription"))
    );
}

#[laravel::test]
async fn a_returning_checkout_for_someone_else_or_while_stripe_is_down_only_says_thanks(app: Application) {
    connect_stripe().await;
    let user = member(Some("cus_ada")).await;
    let (record, _) = subscription_record("Monthly").await;
    let _http = fake_stripe(vec![
        (
            "GET",
            "/v1/checkout/sessions/cs_other",
            200,
            json!({ "id": "cs_other", "customer": "cus_someone_else", "subscription": stripe_subscription("cus_someone_else", &record) }),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_down",
            500,
            json!({ "error": { "message": "Stripe is down" } }),
        ),
    ]);

    for session in ["cs_other", "cs_down"] {
        app.get(format!("/account?subscription_session={session}"))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_see("Thank you for subscribing. Your subscription will appear here in a moment.");
    }
    assert_eq!(Subscription::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn the_account_page_describes_each_subscription_and_opens_the_billing_portal(app: Application) {
    connect_stripe().await;
    app.travel_to("2026-11-16T08:00:00Z".parse::<Timestamp>().unwrap());
    let user = member(Some("cus_ada")).await;
    let (record, _) = subscription_record("Monthly").await;
    let now = laravel::now().timestamp();
    subscription_of(&user, &format!("record-{}", record.id), "sub_0", "active", None).await;
    subscription_of(&user, "record-999999", "sub_1", "active", Some(now + 168.hours())).await;
    subscription_of(&user, "record-999998", "sub_2", "canceled", Some(now - 24.hours())).await;
    subscription_of(&user, "record-999997", "sub_3", "past_due", None).await;
    subscription_of(&user, "record-999996", "sub_4", "incomplete", None).await;
    let http = fake_stripe(vec![(
        "POST",
        "/v1/billing_portal/sessions",
        200,
        json!({ "id": "bps_1", "url": "https://billing.stripe.com/p/session/1" }),
    )]);

    app.get("/account")
        .acting_as(&user)
        .await
        .assert_see("Studio membership")
        .assert_see("Ends November 23, 2026")
        .assert_see("Ended")
        .assert_see("Payment failed. Update your card under Manage billing.")
        .assert_see("Waiting for payment");
    app.post("/account/billing")
        .acting_as(&user)
        .await
        .assert_redirect_to("https://billing.stripe.com/p/session/1");
    let portal = &sent(&http, "POST", "/v1/billing_portal/sessions")[0];
    assert_eq!(portal["customer"], "cus_ada");
    assert!(portal["return_url"].as_str().unwrap().ends_with("/account"));
}

#[laravel::test]
async fn members_hear_when_the_billing_portal_is_unavailable(app: Application) {
    connect_stripe().await;
    let user = member(Some("cus_ada")).await;
    subscription_of(&user, "record-1", "sub_1", "active", None).await;
    let _http = fake_stripe(vec![(
        "POST",
        "/v1/billing_portal/sessions",
        400,
        json!({ "error": { "message": "No configuration provided" } }),
    )]);

    app.post("/account/billing")
        .acting_as(&user)
        .from("/account")
        .await
        .assert_invalid_messages(&[(
            "billing",
            "Billing cannot be managed right now. Please try again later.",
        )]);
}

#[laravel::test]
async fn members_who_never_subscribed_see_no_subscriptions_section(app: Application) {
    app.get("/account")
        .acting_as(&member(None).await)
        .await
        .assert_ok()
        .assert_dont_see("Manage billing")
        .assert_dont_see("data-account-subscriptions");
}

#[laravel::test]
async fn running_subscriptions_are_cancelled_before_an_account_is_deleted(app: Application) {
    connect_stripe().await;
    let user = member(Some("cus_ada")).await;
    subscription_of(&user, "record-1", "sub_live", "active", None).await;
    subscription_of(
        &user,
        "record-2",
        "sub_ending",
        "active",
        Some(laravel::now().timestamp() + 24.hours()),
    )
    .await;
    let http = fake_stripe(vec![(
        "DELETE",
        "/v1/subscriptions/sub_live",
        200,
        json!({ "id": "sub_live", "status": "canceled" }),
    )]);

    app.post("/account/delete")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/");

    assert_eq!(sent(&http, "DELETE", "/v1/subscriptions/sub_live").len(), 1);
    assert!(sent(&http, "DELETE", "/v1/subscriptions/sub_ending").is_empty());
    assert!(User::find(user.id).await.unwrap().is_none());
}

#[laravel::test]
async fn the_account_is_kept_when_a_subscription_cannot_be_cancelled(app: Application) {
    connect_stripe().await;
    let user = member(Some("cus_ada")).await;
    subscription_of(&user, "record-1", "sub_live", "active", None).await;
    let _http = fake_stripe(vec![(
        "DELETE",
        "/v1/subscriptions/sub_live",
        500,
        json!({ "error": { "message": "Stripe is down" } }),
    )]);

    app.post("/account/delete")
        .acting_as(&user)
        .from("/account")
        .form([("password", "password")])
        .await
        .assert_invalid_messages(&[(
            "password",
            "Your subscription could not be cancelled, so your account was kept. Please try again later.",
        )]);
    assert!(User::find(user.id).await.unwrap().is_some());
}

#[laravel::test]
async fn stripe_webhooks_keep_subscriptions_in_step(app: Application) {
    connect_stripe().await;
    let user = member(Some("cus_ada")).await;
    let (record, _) = subscription_record("Monthly").await;
    let created = stripe_subscription("cus_ada", &record);

    webhook(&app, "customer.subscription.created", created.clone())
        .await
        .assert_ok();
    webhook(&app, "customer.subscription.created", created.clone())
        .await
        .assert_ok();
    let subscription = Subscription::query().sole().await.unwrap();
    assert_eq!(subscription.stripe_status, "active");
    assert_eq!(subscription.ends_at, None);

    let period_end = laravel::now().timestamp().as_second() + 30 * 24 * 60 * 60;
    let mut cancelling = created.clone();
    cancelling["cancel_at_period_end"] = json!(true);
    cancelling["items"]["data"][0]["current_period_end"] = json!(period_end);
    cancelling["items"]["data"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "si_2", "quantity": 2, "price": { "id": "price_2", "product": "prod_2" } }));
    webhook(&app, "customer.subscription.updated", cancelling)
        .await
        .assert_ok();
    let updated = Subscription::query().sole().await.unwrap();
    assert_eq!(updated.ends_at, Some(Timestamp::from_second(period_end).unwrap()));
    assert_eq!(updated.stripe_price, None);
    assert_eq!(SubscriptionItem::query().count().await.unwrap(), 2);
    assert!(updated.on_grace_period());

    webhook(&app, "customer.subscription.updated", created.clone())
        .await
        .assert_ok();
    assert_eq!(Subscription::query().sole().await.unwrap().ends_at, None);
    assert_eq!(SubscriptionItem::query().count().await.unwrap(), 1);

    webhook(&app, "customer.subscription.deleted", created.clone())
        .await
        .assert_ok();
    let cancelled = Subscription::query().sole().await.unwrap();
    assert_eq!(cancelled.stripe_status, "canceled");
    assert!(cancelled.ends_at.is_some());

    let mut expired = created.clone();
    expired["id"] = json!("sub_expired");
    expired["status"] = json!("incomplete_expired");
    webhook(&app, "customer.subscription.created", json!({ "id": "sub_expired", "customer": "cus_ada", "status": "incomplete", "metadata": {}, "items": { "data": [] } })).await.assert_ok();
    assert_eq!(
        Subscription::query()
            .filter(Subscription::stripe_id.eq("sub_expired".to_owned()))
            .sole()
            .await
            .unwrap()
            .r#type,
        "default"
    );
    webhook(&app, "customer.subscription.updated", expired)
        .await
        .assert_ok();
    assert_eq!(Subscription::query().count().await.unwrap(), 1);

    webhook(
        &app,
        "customer.deleted",
        json!({ "id": "cus_ada", "object": "customer" }),
    )
    .await
    .assert_ok();
    assert_eq!(User::find(user.id).await.unwrap().unwrap().stripe_id, None);
}

#[laravel::test]
async fn the_account_page_lists_upcoming_bookings(app: Application) {
    let user = member(None).await;
    let user_id = user.id;
    let start = laravel::now().timestamp() + 48.hours();
    Booking::factory()
        .starting(start, 60)
        .state(move |booking, _| booking.user_id(Some(user_id)).service_name("Massage".to_owned()))
        .create()
        .await
        .unwrap();
    Booking::factory()
        .starting(start, 60)
        .state(move |booking, _| {
            booking
                .user_id(Some(user_id))
                .service_name("Cancelled call".to_owned())
                .status(BookingStatus::Cancelled)
        })
        .create()
        .await
        .unwrap();

    app.get("/account")
        .acting_as(&user)
        .await
        .assert_see("Upcoming bookings")
        .assert_see("Massage")
        .assert_see("/booking/manage/")
        .assert_dont_see("Cancelled call");
}

#[laravel::test]
async fn returning_customers_are_reused_and_tax_inclusive_prices_are_marked(_app: Application) {
    connect_stripe().await;
    set(json!({ "shop_automatic_tax": true, "shop_prices_include_tax": true })).await;
    let http = fake_stripe(subscription_checkout());
    let (record, record_type) = subscription_record("Monthly").await;

    subscriptions::start_checkout(&member(Some("cus_known")).await, &record, &record_type)
        .await
        .unwrap();

    assert!(sent(&http, "POST", "/v1/customers").is_empty());
    let params = &sent(&http, "POST", "/v1/checkout/sessions")[0];
    assert_eq!(params["customer"], "cus_known");
    assert_eq!(params["line_items[0][price_data][tax_behavior]"], "inclusive");
}

#[laravel::test]
async fn subscription_events_for_unknown_customers_change_nothing(_app: Application) {
    let user = member(Some("cus_ada")).await;
    subscription_of(&user, "default", "sub_kept", "active", None).await;

    for (handler, object) in [
        (
            "created",
            json!({ "id": "sub_new", "customer": "cus_stranger", "status": "active" }),
        ),
        (
            "updated",
            json!({ "id": "sub_new", "customer": "cus_stranger", "status": "active" }),
        ),
        ("deleted", json!({ "id": "sub_kept", "customer": "cus_stranger" })),
        ("customer", json!({ "id": "cus_stranger" })),
        (
            "created",
            json!({ "id": "sub_new", "customer": null, "status": "active" }),
        ),
    ] {
        match handler {
            "created" => subscriptions::record_created(&object).await.unwrap(),
            "updated" => subscriptions::record_updated(&object).await.unwrap(),
            "deleted" => subscriptions::record_deleted(&object).await.unwrap(),
            _ => subscriptions::customer_deleted(&object).await.unwrap(),
        }
    }

    let kept = Subscription::query().sole().await.unwrap();
    assert_eq!(kept.stripe_id, "sub_kept");
    assert_eq!(kept.ends_at, None);
}

#[laravel::test]
async fn a_new_subscription_ends_the_members_generic_trial(_app: Application) {
    let user = member(Some("cus_ada")).await;
    User::query()
        .filter(User::id.eq(user.id))
        .update()
        .trial_ends_at(Some(laravel::now().timestamp() + 72.hours()))
        .await
        .unwrap();

    subscriptions::record_created(&json!({ "id": "sub_1", "customer": "cus_ada", "status": "active" }))
        .await
        .unwrap();

    assert_eq!(User::find(user.id).await.unwrap().unwrap().trial_ends_at, None);
    let subscription = Subscription::query().sole().await.unwrap();
    assert_eq!(subscription.r#type, "default");
    assert_eq!(SubscriptionItem::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn an_update_for_a_subscription_not_seen_yet_records_it(_app: Application) {
    let user = member(Some("cus_ada")).await;
    let trial_end = laravel::now().timestamp().as_second() + 7 * 86_400;

    subscriptions::record_updated(&json!({
        "id": "sub_late",
        "customer": "cus_ada",
        "status": "trialing",
        "trial_end": trial_end,
        "metadata": { "name": "record-5" },
        "items": { "data": [{ "id": "si_9", "quantity": 3, "price": { "id": "price_9", "product": "prod_9" } }] },
    }))
    .await
    .unwrap();
    subscriptions::record_updated(&json!({
        "id": "sub_gone",
        "customer": "cus_ada",
        "status": "incomplete_expired",
    }))
    .await
    .unwrap();

    let recorded = Subscription::query().sole().await.unwrap();
    assert_eq!(recorded.user_id, user.id);
    assert_eq!(recorded.stripe_id, "sub_late");
    assert_eq!(recorded.r#type, "record-5");
    assert_eq!(recorded.stripe_status, "trialing");
    assert_eq!(recorded.stripe_price.as_deref(), Some("price_9"));
    assert_eq!(recorded.quantity, Some(3));
    assert_eq!(recorded.trial_ends_at.map(|at| at.as_second()), Some(trial_end));
    assert_eq!(SubscriptionItem::query().count().await.unwrap(), 1);

    subscriptions::record_updated(&json!({ "id": "sub_quiet", "customer": "cus_ada" }))
        .await
        .unwrap();
    let quiet = Subscription::query()
        .filter(Subscription::stripe_id.eq("sub_quiet".to_owned()))
        .sole()
        .await
        .unwrap();
    assert_eq!(quiet.stripe_status, "incomplete");
}

#[laravel::test]
async fn deleting_an_unknown_subscription_or_a_customer_without_any_only_forgets_the_customer(_app: Application) {
    let user = member(Some("cus_ada")).await;

    subscriptions::record_deleted(&json!({ "id": "sub_never", "customer": "cus_ada" }))
        .await
        .unwrap();
    assert_eq!(
        User::find(user.id).await.unwrap().unwrap().stripe_id.as_deref(),
        Some("cus_ada")
    );

    subscriptions::customer_deleted(&json!({ "id": "cus_ada" }))
        .await
        .unwrap();

    assert_eq!(User::find(user.id).await.unwrap().unwrap().stripe_id, None);
    assert_eq!(Subscription::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn members_who_are_not_stripe_customers_cannot_open_the_billing_portal(app: Application) {
    connect_stripe().await;
    let user = member(None).await;
    let http = fake_stripe(vec![]);

    app.post("/account/billing")
        .acting_as(&user)
        .from("/account")
        .await
        .assert_invalid_messages(&[(
            "billing",
            "Billing cannot be managed right now. Please try again later.",
        )]);
    http.assert_nothing_sent();
}

#[laravel::test]
async fn a_subscription_without_a_product_is_listed_by_a_generic_name(_app: Application) {
    let user = member(Some("cus_ada")).await;
    subscription_of(&user, "default", "sub_1", "active", None).await;

    assert_eq!(
        subscriptions::account_rows(&user).await.unwrap(),
        vec![json!({ "name": "Subscription", "status": "Renews automatically" })]
    );
}

#[laravel::test]
async fn subscribing_is_not_available_while_viewing_as_someone_else(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(subscription_checkout());
    let (record, _) = subscription_record("Monthly").await;
    let admin = create!(User::factory().role(&Role::preset("admin").await.unwrap()) {})
        .await
        .unwrap();
    let user = member(None).await;
    let started = app
        .post(format!("/admin/users/{}/impersonate", user.id))
        .acting_as(&admin)
        .await;

    app.post(format!("/subscribe/{}", record.id))
        .with_cookies_from(&started)
        .from("/studio-membership")
        .await
        .assert_redirect_to("/studio-membership")
        .assert_session_has(
            "warning",
            "This is not available while you view the site as someone else.",
        );

    http.assert_nothing_sent();
}
