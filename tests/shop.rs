use std::collections::BTreeMap;

use app::jobs::{DeliverWebhook, PostOrderToSlack};
use app::localization;
use app::models::{
    Activity, ContentStatus, HasSlugs, HasTranslations, Locale, Order, OrderItem, OrderStatus, Page, Record,
    RecordType, User, Webhook, WebhookDelivery,
};
use app::services::order_messages::{self, OrderConfirmation, OrderReceived};
use app::services::orders;
use app::services::prices;
use app::services::settings;
use app::services::shop::{self, CartLine};
use app::services::site_settings::SiteSettings;
use app::services::{image_service, stripe, submissions, ui_strings, webhooks};
use laravel::db::Json;
use laravel::http::client::{self, HttpFake, Request};
use laravel::mail;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::support::ipv6_neighbour;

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
                .find(|(route_method, pattern, _, _)| {
                    *route_method == method
                        && pattern.split_once('*').map_or(path == *pattern, |(prefix, suffix)| {
                            path.starts_with(prefix) && path.ends_with(suffix)
                        })
                })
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

fn checkout_session(id: &str, overrides: Value) -> Value {
    let mut session = json!({
        "id": id,
        "object": "checkout.session",
        "status": "complete",
        "payment_status": "paid",
        "amount_subtotal": 2000,
        "amount_total": 2650,
        "total_details": { "amount_shipping": 500, "amount_tax": 150, "amount_discount": 0 },
        "customer_details": { "email": "buyer@example.com", "name": "Sam Buyer" },
        "collected_information": { "shipping_details": { "name": "Sam Buyer", "address": { "line1": "1 Main St", "city": "Toronto", "country": "CA" } } },
        "shipping_cost": { "shipping_rate": { "id": "shr_1", "object": "shipping_rate", "display_name": "Standard delivery" } },
        "payment_intent": "pi_123",
    });
    for (key, value) in overrides.as_object().unwrap() {
        session[key] = value.clone();
    }

    session
}

fn created_session() -> Route {
    (
        "POST",
        "/v1/checkout/sessions",
        200,
        json!({ "id": "cs_test_new", "object": "checkout.session", "url": "https://checkout.stripe.com/c/pay/cs_test_new" }),
    )
}

async fn save(values: Value) {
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
    save(json!({
        "stripe_publishable_key": "pk_test_shop",
        "stripe_secret_key": "sk_test_shop",
        "stripe_webhook_secret": "whsec_shop",
        "currency": "USD",
    }))
    .await;
}

async fn configure_mail() {
    save(json!({
        "mail_host": "smtp.acme.test",
        "mail_username": "postmaster",
        "mail_password": "secret-12345678",
        "mail_from_address": "shop@acme.test",
    }))
    .await;
}

async fn sellable_type(fields: Option<Value>, sellable: bool) -> RecordType {
    RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .sellable(sellable)
                .has_detail_page(true)
                .fields(fields.clone())
        })
        .create()
        .await
        .unwrap()
}

async fn sellable_in(record_type: &RecordType, data: Value, stock: Option<u32>) -> Record {
    let record_type_id = record_type.id;
    let record = Record::factory()
        .published()
        .state(move |record, _| {
            record
                .record_type_id(record_type_id)
                .data(Some(data.clone()))
                .stock(stock)
        })
        .create()
        .await
        .unwrap();
    let title = BTreeMap::from([("en".to_owned(), format!("Item {}", record.id))]);
    record
        .store_translations(&BTreeMap::from([("title".to_owned(), title)]))
        .await
        .unwrap();
    record.set_slugs().await.unwrap();

    record
}

async fn sellable(data: Value, stock: Option<u32>) -> Record {
    sellable_in(&sellable_type(None, true).await, data, stock).await
}

async fn lamp(price: &str, stock: Option<u32>) -> Record {
    sellable(
        json!({ "current_price": price, "heading": { "en": "Walnut lamp" }, "sku": "LAMP-1" }),
        stock,
    )
    .await
}

fn cart(entries: &[(&Record, u32)]) -> Value {
    let map: serde_json::Map<String, Value> = entries
        .iter()
        .map(|(record, quantity)| (record.id.to_string(), json!(quantity)))
        .collect();

    json!({ "cart": map })
}

async fn stock_of(record: &Record) -> Option<u32> {
    Record::find(record.id).await.unwrap().unwrap().stock
}

async fn reload(order: &Order) -> Order {
    Order::find(order.id).await.unwrap().unwrap()
}

async fn order_with(attributes: Value) -> Order {
    Order::factory()
        .state(move |order, _| {
            let mut order = order.stripe_session_id(Some(
                attributes["stripe_session_id"]
                    .as_str()
                    .unwrap_or("cs_test_1")
                    .to_owned(),
            ));
            if let Some(status) = attributes["status"].as_str() {
                order = order.status(serde_json::from_value::<OrderStatus>(json!(status)).unwrap());
            }
            if let Some(reference) = attributes["reference"].as_str() {
                order = order.reference(reference.to_owned());
            }
            if let Some(user_id) = attributes["user_id"].as_i64() {
                order = order.user_id(Some(user_id));
            }
            order
        })
        .create()
        .await
        .unwrap()
}

async fn item_for(order: &Order, record: Option<&Record>, quantity: u32, reserved: u32) -> OrderItem {
    let (order_id, record_id) = (order.id, record.map(|record| record.id));
    OrderItem::factory()
        .state(move |item, _| {
            item.order_id(order_id)
                .record_id(record_id)
                .quantity(quantity)
                .reserved_stock(reserved)
                .name("Walnut lamp".to_owned())
        })
        .create()
        .await
        .unwrap()
}

fn signed(payload: &str) -> String {
    let timestamp = laravel::now().timestamp().as_second();

    format!(
        "t={timestamp},v1={}",
        image_service::signature(b"whsec_shop", &format!("{timestamp}.{payload}"))
    )
}

async fn webhook(app: &Application, kind: &str, session_id: &str) -> TestResponse {
    let payload = json!({ "id": "evt_1", "type": kind, "data": { "object": { "id": session_id } } }).to_string();

    app.post("/stripe/webhook")
        .header("content-type", "application/json")
        .header("stripe-signature", signed(&payload))
        .body(payload)
        .await
}

#[laravel::test]
async fn the_shop_opens_once_stripe_is_connected_and_a_type_is_sellable(_app: Application) {
    let record = lamp("19.99", Some(3)).await;
    let record_type = RecordType::find(record.record_type_id).await.unwrap().unwrap();

    assert!(
        !shop::is_purchasable(&record, &record_type, &SiteSettings::current().await.unwrap())
            .await
            .unwrap()
    );
    connect_stripe().await;
    let settings = SiteSettings::current().await.unwrap();
    assert!(shop::is_open(&settings).await.unwrap());
    assert!(shop::is_purchasable(&record, &record_type, &settings).await.unwrap());
}

#[laravel::test]
async fn prices_billing_shipping_and_stock_follow_the_record(_app: Application) {
    for (stored, expected) in [
        (json!("19.99"), Some("19.99")),
        (json!(25), Some("25")),
        (json!({ "en": "12.50" }), Some("12.50")),
        (json!("0"), None),
        (json!("free"), None),
        (Value::Null, None),
    ] {
        let record = sellable(json!({ "current_price": stored }), None).await;
        assert_eq!(shop::price(&record).as_deref(), expected, "{stored}");
    }
    for (billing, expected) in [
        ("Monthly", shop::MONTHLY),
        (" yearly ", shop::YEARLY),
        ("One-time", shop::ONE_TIME),
        ("Weekly", shop::ONE_TIME),
    ] {
        let record = sellable(json!({ "current_price": "5", "billing": billing }), None).await;
        assert_eq!(shop::billing(&record), expected);
        assert_eq!(shop::is_subscription(&record), expected != shop::ONE_TIME);
    }

    let shipped = sellable(json!({ "current_price": "5", "shippable": true }), Some(3)).await;
    let digital = sellable(json!({ "current_price": "5" }), None).await;
    assert!(shop::needs_shipping(&shipped));
    assert!(!shop::needs_shipping(&digital));
    assert!(shop::in_stock(&shipped, 3));
    assert!(!shop::in_stock(&shipped, 4));
    assert!(shop::in_stock(&digital, 500));
    assert_eq!(shop::max_quantity(&shipped), 3);
    assert_eq!(shop::max_quantity(&digital), shop::MAX_QUANTITY);
    assert_eq!(shop::format_minor(123_456, "USD"), "$1,234.56");
    assert_eq!(shop::format_minor(500, "JPY"), "¥500");
}

#[test]
fn prices_are_written_the_way_each_language_does() {
    for (locale, currency, expected) in [
        ("en", "USD", "$1,234.50"),
        ("en", "SEK", "kr 1,234.50"),
        ("ja", "JPY", "¥1,234"),
        ("fr", "EUR", "1 234,50 €"),
        ("fr-CA", "CAD", "1 234,50 CA$"),
        ("fr", "CHF", "CHF 1'234.50"),
        ("de", "EUR", "1.234,50 €"),
        ("es", "EUR", "1.234,50 €"),
        ("es", "MXN", "MX$1,234.50"),
        ("pt", "EUR", "1 234,50 €"),
        ("pt", "BRL", "R$ 1.234,50"),
        ("nl", "EUR", "€ 1.234,50"),
        ("ro", "RON", "1.234,50 lei"),
        ("sv", "SEK", "1 234,50 kr"),
        ("pl", "PLN", "1 234,50 zł"),
        ("tr", "TRY", "₺1.234,50"),
        ("fr", "XYZ", "1 234,50 XYZ"),
    ] {
        assert_eq!(
            prices::written(1234.5, currency, locale).replace('\u{a0}', " "),
            expected,
            "{locale} {currency}"
        );
    }
}

#[laravel::test]
async fn only_live_priced_sellable_records_in_stock_can_be_bought(_app: Application) {
    connect_stripe().await;
    let settings = SiteSettings::current().await.unwrap();
    let plain_type = sellable_type(None, false).await;
    let cases = [
        (lamp("5", None).await, true),
        (
            sellable_in(&plain_type, json!({ "current_price": "5" }), None).await,
            false,
        ),
        (lamp("", None).await, false),
        (lamp("5", Some(0)).await, false),
    ];
    let mut draft = lamp("5", None).await;
    update!(draft {
        status: ContentStatus::Draft
    })
    .await
    .unwrap();

    for (record, expected) in cases.iter().chain([(draft, false)].iter()) {
        let record_type = RecordType::find(record.record_type_id).await.unwrap().unwrap();
        assert_eq!(
            shop::is_purchasable(record, &record_type, &settings).await.unwrap(),
            *expected
        );
    }
}

#[laravel::test]
async fn adding_to_the_cart_respects_stock_and_availability(app: Application) {
    connect_stripe().await;
    let record = lamp("12.50", Some(3)).await;

    let response = app
        .post(format!("/cart/add/{}", record.id))
        .form([("quantity", "2")])
        .await;
    response
        .assert_redirect()
        .assert_session_has("cart_status", "Added to your cart.");
    assert_eq!(response.session("cart").unwrap()[record.id.to_string()], 2);

    app.post(format!("/cart/add/{}", record.id))
        .form([("quantity", "4")])
        .await
        .assert_invalid_messages(&[("quantity", "Only 3 left in stock.")]);
    app.post(format!("/cart/add/{}", record.id))
        .form([("quantity", "0")])
        .await
        .assert_invalid_messages(&[("quantity", "Choose at least 1.")]);

    let subscription = sellable(json!({ "current_price": "9", "billing": "Monthly" }), None).await;
    app.post(format!("/cart/add/{}", subscription.id))
        .form([("quantity", "1")])
        .await
        .assert_invalid_messages(&[("quantity", "This item is no longer available.")]);
}

#[laravel::test]
async fn the_cart_lists_lines_and_drops_what_can_no_longer_be_bought(app: Application) {
    connect_stripe().await;
    let lamp = lamp("12.50", Some(2)).await;
    let gone = sellable(json!({ "current_price": "4", "heading": { "en": "Old mug" } }), Some(0)).await;

    let response = app
        .get("/cart")
        .with_session(json!({ "cart": { lamp.id.to_string(): 5, gone.id.to_string(): 1, "999999": 1, "junk": "x" } }))
        .await;
    response
        .assert_ok()
        .assert_see("Walnut lamp")
        .assert_see("$25.00")
        .assert_see("Shipping and taxes are worked out at checkout.")
        .assert_dont_see("Old mug");
    assert_eq!(response.session("cart").unwrap(), &json!({ lamp.id.to_string(): 2 }));

    app.get("/cart").await.assert_ok().assert_see("Your cart is empty.");
}

#[laravel::test]
async fn cart_items_stay_when_the_visitor_switches_to_a_language_they_are_not_published_in(app: Application) {
    connect_stripe().await;
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    let http = fake_stripe(vec![created_session()]);
    let mut lamp = sellable(
        json!({ "current_price": "12.50", "heading": { "en": "Walnut lamp", "fr": "Lampe en noyer" } }),
        Some(5),
    )
    .await;
    update!(lamp {
        metadata: Some(json!({ "published_locales": ["en"] }))
    })
    .await
    .unwrap();
    let record_type = RecordType::find(lamp.record_type_id).await.unwrap().unwrap();
    let address = lamp.url(&record_type).await.unwrap();

    app.post(format!("/fr/cart/add/{}", lamp.id))
        .form([("quantity", "1")])
        .await
        .assert_invalid(&["quantity"]);

    let opened = app.get("/fr/cart").with_session(cart(&[(&lamp, 2)])).await;
    opened
        .assert_ok()
        .assert_see_html(&format!(r#"<a href="{address}" class="font-medium"#))
        .assert_see("Walnut lamp")
        .assert_dont_see("Lampe en noyer");
    assert_eq!(opened.session("cart").unwrap(), &json!({ lamp.id.to_string(): 2 }));

    let changed = app
        .post(format!("/fr/cart/{}", lamp.id))
        .with_session(cart(&[(&lamp, 2)]))
        .form([("quantity", "3")])
        .await;
    assert_eq!(changed.session("cart").unwrap(), &json!({ lamp.id.to_string(): 3 }));

    app.post("/fr/checkout")
        .with_session(cart(&[(&lamp, 3)]))
        .await
        .assert_redirect_to("https://checkout.stripe.com/c/pay/cs_test_new");
    let params = &sent(&http, "POST", "/v1/checkout/sessions")[0];
    assert_eq!(params["line_items[0][price_data][product_data][name]"], "Walnut lamp");
    let order = Order::query().sole().await.unwrap();
    assert_eq!(order.line_items().await.unwrap()[0].name, "Walnut lamp");

    update!(lamp {
        metadata: Some(json!({ "published_locales": [] }))
    })
    .await
    .unwrap();
    app.get("/fr/cart")
        .with_session(cart(&[(&lamp, 2)]))
        .await
        .assert_ok()
        .assert_dont_see("Walnut lamp");
}

#[laravel::test]
async fn shoppers_change_and_remove_cart_lines(app: Application) {
    connect_stripe().await;
    let lamp = lamp("12.50", Some(5)).await;
    let mug = lamp_like("Mug").await;

    let changed = app
        .post(format!("/cart/{}", lamp.id))
        .with_session(cart(&[(&lamp, 1), (&mug, 1)]))
        .form([("quantity", "9")])
        .await;
    changed.assert_redirect_to("/cart");
    assert_eq!(changed.session("cart").unwrap()[lamp.id.to_string()], 5);

    let zeroed = app
        .post(format!("/cart/{}", lamp.id))
        .with_session(cart(&[(&lamp, 1), (&mug, 1)]))
        .form([("quantity", "0")])
        .await;
    assert_eq!(zeroed.session("cart").unwrap(), &json!({ mug.id.to_string(): 1 }));

    let removed = app
        .post(format!("/cart/{}/remove", mug.id))
        .with_session(cart(&[(&lamp, 1), (&mug, 1)]))
        .await;
    assert_eq!(removed.session("cart").unwrap(), &json!({ lamp.id.to_string(): 1 }));

    let untouched = app
        .post(format!("/cart/{}", mug.id))
        .with_session(cart(&[(&lamp, 1)]))
        .form([("quantity", "3")])
        .await;
    untouched.assert_redirect_to("/cart");
    assert_eq!(untouched.session("cart").unwrap(), &json!({ lamp.id.to_string(): 1 }));
}

async fn lamp_like(heading: &str) -> Record {
    sellable(json!({ "current_price": "3", "heading": { "en": heading } }), None).await
}

#[laravel::test]
async fn checkout_opens_stripe_and_reserves_the_stock(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![created_session()]);
    let record = lamp("12.50", Some(5)).await;

    let response = app.post("/checkout").with_session(cart(&[(&record, 2)])).await;
    response.assert_redirect_to("https://checkout.stripe.com/c/pay/cs_test_new");

    let order = Order::query().first().await.unwrap().unwrap();
    assert_eq!(order.status, OrderStatus::Pending);
    assert_eq!(order.stripe_session_id.as_deref(), Some("cs_test_new"));
    assert_eq!(order.subtotal_amount, 2500);
    let item = &order.line_items().await.unwrap()[0];
    assert_eq!(
        (
            item.name.as_str(),
            item.sku.as_deref(),
            item.quantity,
            item.unit_amount,
            item.reserved_stock
        ),
        ("Walnut lamp", Some("LAMP-1"), 2, 1250, 2)
    );
    assert_eq!(stock_of(&record).await, Some(3));
    response.assert_session_has(orders::LAST_ORDER_KEY, order.id);

    let params = &sent(&http, "POST", "/v1/checkout/sessions")[0];
    assert_eq!(params["mode"], "payment");
    assert_eq!(params["locale"], "en");
    assert_eq!(params["line_items[0][quantity]"], "2");
    assert_eq!(params["line_items[0][price_data][unit_amount]"], "1250");
    assert_eq!(params["line_items[0][price_data][currency]"], "usd");
    assert_eq!(params["metadata[order_id]"], order.id.to_string());
    assert!(
        params["success_url"]
            .as_str()
            .unwrap()
            .ends_with("/checkout/success?session_id={CHECKOUT_SESSION_ID}")
    );
    assert!(
        params["cancel_url"]
            .as_str()
            .unwrap()
            .ends_with(&format!("/cart?cancelled={}", order.reference))
    );
    for missing in [
        "line_items[0][price_data][tax_behavior]",
        "shipping_address_collection[allowed_countries][0]",
        "automatic_tax[enabled]",
        "customer_email",
    ] {
        assert!(params.get(missing).is_none(), "{missing}");
    }
}

#[laravel::test]
async fn checkout_opens_stripe_in_the_visitors_language(app: Application) {
    connect_stripe().await;
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    let http = fake_stripe(vec![created_session()]);
    let mut record = lamp("12.50", Some(5)).await;
    update!(record {
        metadata: Some(json!({ "published_locales": ["en", "fr"] }))
    })
    .await
    .unwrap();

    app.post("/fr/checkout")
        .with_session(cart(&[(&record, 1)]))
        .await
        .assert_redirect_to("https://checkout.stripe.com/c/pay/cs_test_new");

    assert_eq!(sent(&http, "POST", "/v1/checkout/sessions")[0]["locale"], "fr");
}

#[laravel::test]
async fn checkout_fills_in_a_members_email_and_offers_shipping_with_tax(app: Application) {
    connect_stripe().await;
    save(json!({
        "shop_shipping_countries": ["CA", "US", "IR"],
        "shop_shipping_rates": [{ "name": "Standard delivery", "amount": "5.00" }, { "name": "", "amount": "1" }],
        "shop_automatic_tax": true,
        "shop_prices_include_tax": true,
    }))
    .await;
    let http = fake_stripe(vec![created_session()]);
    let member = create!(User::factory() { email: "member@example.com" }).await.unwrap();
    let record = sellable(json!({ "current_price": "20", "shippable": true }), None).await;

    app.post("/checkout")
        .with_session(cart(&[(&record, 1)]))
        .acting_as(&member)
        .await
        .assert_redirect();

    assert_eq!(Order::query().first().await.unwrap().unwrap().user_id, Some(member.id));
    let params = &sent(&http, "POST", "/v1/checkout/sessions")[0];
    assert_eq!(params["customer_email"], "member@example.com");
    assert_eq!(params["shipping_address_collection[allowed_countries][0]"], "CA");
    assert_eq!(params["shipping_address_collection[allowed_countries][1]"], "US");
    assert!(
        params
            .get("shipping_address_collection[allowed_countries][2]")
            .is_none()
    );
    assert_eq!(
        params["shipping_options[0][shipping_rate_data][fixed_amount][amount]"],
        "500"
    );
    assert_eq!(
        params["shipping_options[0][shipping_rate_data][tax_behavior]"],
        "inclusive"
    );
    assert!(
        params
            .get("shipping_options[1][shipping_rate_data][display_name]")
            .is_none()
    );
    assert_eq!(params["line_items[0][price_data][tax_behavior]"], "inclusive");
    assert_eq!(params["automatic_tax[enabled]"], "true");
}

#[laravel::test]
async fn checkout_is_refused_with_a_friendly_reason(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![]);
    let shipped = sellable(json!({ "current_price": "20", "shippable": true }), None).await;

    app.post("/checkout")
        .await
        .assert_invalid_messages(&[("checkout", "Your cart is empty.")]);
    app.post("/checkout")
        .with_session(cart(&[(&shipped, 1)]))
        .await
        .assert_invalid_messages(&[("checkout", "Checkout is not available yet. Please try again later.")]);

    assert_eq!(Order::query().count().await.unwrap(), 0);
    http.assert_nothing_sent();
}

#[laravel::test]
async fn an_item_that_sells_out_during_checkout_rolls_the_whole_order_back(_app: Application) {
    connect_stripe().await;
    let other = sellable(json!({ "current_price": "5" }), Some(4)).await;
    let record = lamp("10", Some(1)).await;
    let line = |record: &Record, record_type: RecordType, quantity: u32| CartLine {
        record: record.clone(),
        record_type,
        locale: "en".to_owned(),
        quantity,
        unit_amount: 1000,
        line_amount: 1000 * i64::from(quantity),
    };
    let type_of = |record: &Record| RecordType::find(record.record_type_id);
    let lines = [
        line(&other, type_of(&other).await.unwrap().unwrap(), 1),
        line(&record, type_of(&record).await.unwrap().unwrap(), 2),
    ];

    let error = orders::create_order(&lines, None).await.unwrap_err();

    assert_eq!(
        orders::refusal(&error).as_deref(),
        Some("Walnut lamp just sold out, so your cart has been updated.")
    );
    assert_eq!(Order::query().count().await.unwrap(), 0);
    assert_eq!(stock_of(&other).await, Some(4));
    assert_eq!(stock_of(&record).await, Some(1));
}

#[laravel::test]
async fn a_stripe_failure_puts_the_stock_back(app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![(
        "POST",
        "/v1/checkout/sessions",
        400,
        json!({ "error": { "message": "Stripe Tax is not set up" } }),
    )]);
    let record = lamp("5", Some(3)).await;

    app.post("/checkout")
        .with_session(cart(&[(&record, 2)]))
        .await
        .assert_invalid_messages(&[(
            "checkout",
            "Checkout is not available right now. Please try again later.",
        )]);

    assert_eq!(stock_of(&record).await, Some(3));
    assert_eq!(
        Order::query().first().await.unwrap().unwrap().status,
        OrderStatus::Cancelled
    );
}

#[laravel::test]
async fn returning_to_the_cart_gives_back_the_stock_of_an_unpaid_checkout(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![
        created_session(),
        (
            "POST",
            "/v1/checkout/sessions/cs_test_new/expire",
            200,
            json!({ "id": "cs_test_new", "status": "expired" }),
        ),
    ]);
    let record = lamp("12.50", Some(1)).await;

    let response = app.post("/checkout").with_session(cart(&[(&record, 1)])).await;
    assert_eq!(stock_of(&record).await, Some(0));
    let order = Order::query().first().await.unwrap().unwrap();

    app.get("/cart")
        .with_session(json!({ "cart": response.session("cart").unwrap(), orders::LAST_ORDER_KEY: order.id }))
        .await
        .assert_ok()
        .assert_see("Walnut lamp");

    assert_eq!(stock_of(&record).await, Some(1));
    assert_eq!(reload(&order).await.status, OrderStatus::Cancelled);
    assert_eq!(sent(&http, "POST", "/v1/checkout/sessions/cs_test_new/expire").len(), 1);
    assert!(
        Activity::query()
            .filter(Activity::event.eq("order.cancelled".to_owned()))
            .exists()
            .await
            .unwrap()
    );
}

#[laravel::test]
async fn opening_checkout_over_and_over_is_slowed_down(app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![
        created_session(),
        (
            "POST",
            "/v1/checkout/sessions/*/expire",
            200,
            json!({ "status": "expired" }),
        ),
    ]);
    let record = lamp("5", None).await;

    for host in 0..10 {
        app.post("/checkout")
            .with_session(cart(&[(&record, 1)]))
            .with_ip(ipv6_neighbour(host))
            .await
            .assert_redirect_to("https://checkout.stripe.com/c/pay/cs_test_new");
        update!(Order::query() { stripe_session_id: None::<String> })
            .await
            .unwrap();
    }

    app.post("/checkout")
        .with_session(cart(&[(&record, 1)]))
        .with_ip(ipv6_neighbour(10))
        .await
        .assert_invalid(&["checkout"]);
}

#[laravel::test]
async fn fulfilment_marks_the_order_paid_once_with_what_stripe_collected(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_test_1",
        200,
        checkout_session("cs_test_1", json!({})),
    )]);
    let order = order_with(json!({})).await;

    orders::fulfil("cs_test_1").await.unwrap();
    let paid = reload(&order).await;
    assert_eq!(paid.status, OrderStatus::Paid);
    assert_eq!(
        (
            paid.email.as_deref(),
            paid.name.as_deref(),
            paid.subtotal_amount,
            paid.shipping_amount,
            paid.tax_amount,
            paid.total_amount
        ),
        (Some("buyer@example.com"), Some("Sam Buyer"), 2000, 500, 150, 2650)
    );
    assert_eq!(paid.shipping_method.as_deref(), Some("Standard delivery"));
    assert_eq!(paid.stripe_payment_intent.as_deref(), Some("pi_123"));
    assert_eq!(paid.shipping_address.as_ref().unwrap()["address"]["city"], "Toronto");
    assert!(http.sent().iter().any(|request| {
        request.url().contains("/v1/checkout/sessions/cs_test_1?")
            && request.url().contains("=shipping_cost.shipping_rate")
            && request.url().contains("expand")
    }));

    app.travel(1.hours());
    orders::fulfil("cs_test_1").await.unwrap();
    assert_eq!(reload(&order).await.paid_at, paid.paid_at);
    assert!(orders::fulfil("cs_unknown").await.unwrap().is_none());
}

#[laravel::test]
async fn fulfilment_waits_for_delayed_payments_and_open_checkouts(_app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![
        (
            "GET",
            "/v1/checkout/sessions/cs_delayed",
            200,
            checkout_session(
                "cs_delayed",
                json!({ "payment_status": "unpaid", "payment_intent": { "id": "pi_obj", "object": "payment_intent" } }),
            ),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_open",
            200,
            checkout_session("cs_open", json!({ "status": "open" })),
        ),
    ]);
    let delayed = order_with(json!({ "stripe_session_id": "cs_delayed" })).await;
    let open = order_with(json!({ "stripe_session_id": "cs_open" })).await;

    orders::fulfil("cs_delayed").await.unwrap();
    orders::fulfil("cs_open").await.unwrap();

    let delayed = reload(&delayed).await;
    assert_eq!(delayed.status, OrderStatus::Processing);
    assert_eq!(delayed.stripe_payment_intent.as_deref(), Some("pi_obj"));
    assert_eq!(reload(&open).await.status, OrderStatus::Pending);
}

#[laravel::test]
async fn a_late_payment_takes_the_stock_again_or_is_flagged_oversold(_app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/*",
        200,
        checkout_session("cs_late", json!({})),
    )]);
    let plenty = lamp("5", Some(5)).await;
    let scarce = lamp("5", Some(1)).await;
    let untracked = lamp("5", None).await;
    let kept = order_with(json!({ "stripe_session_id": "cs_kept", "status": "cancelled" })).await;
    item_for(&kept, Some(&plenty), 2, 0).await;
    let short = order_with(json!({ "stripe_session_id": "cs_short", "status": "cancelled" })).await;
    item_for(&short, Some(&scarce), 2, 0).await;
    item_for(&short, Some(&untracked), 1, 0).await;
    item_for(&short, None, 1, 0).await;

    orders::fulfil("cs_kept").await.unwrap();
    orders::fulfil("cs_short").await.unwrap();

    let kept = reload(&kept).await;
    assert_eq!(
        (kept.status, kept.oversold, kept.cancelled_at),
        (OrderStatus::Paid, false, None)
    );
    assert_eq!(stock_of(&plenty).await, Some(3));
    assert!(reload(&short).await.oversold);
    assert_eq!(stock_of(&scarce).await, Some(0));
    assert_eq!(stock_of(&untracked).await, None);
}

#[laravel::test]
async fn releasing_returns_reserved_stock_once_and_never_touches_paid_orders(_app: Application) {
    let record = lamp("5", Some(1)).await;
    let pending = order_with(json!({})).await;
    item_for(&pending, Some(&record), 2, 2).await;
    let paid = order_with(json!({ "stripe_session_id": "cs_paid", "status": "paid" })).await;
    item_for(&paid, Some(&record), 2, 2).await;

    orders::release(&pending).await.unwrap();
    orders::release(&pending).await.unwrap();
    orders::release(&paid).await.unwrap();

    assert_eq!(reload(&pending).await.status, OrderStatus::Cancelled);
    assert_eq!(pending.line_items().await.unwrap()[0].reserved_stock, 0);
    assert_eq!(reload(&paid).await.status, OrderStatus::Paid);
    assert_eq!(stock_of(&record).await, Some(3));
}

#[laravel::test]
async fn stripe_webhooks_settle_checkouts(app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_hook",
        200,
        checkout_session("cs_hook", json!({})),
    )]);
    let record = lamp("5", Some(0)).await;
    let paid = order_with(json!({ "stripe_session_id": "cs_hook" })).await;
    let expired = order_with(json!({ "stripe_session_id": "cs_gone" })).await;
    item_for(&expired, Some(&record), 1, 1).await;

    webhook(&app, "checkout.session.completed", "cs_hook").await.assert_ok();
    webhook(&app, "checkout.session.expired", "cs_gone").await.assert_ok();
    webhook(&app, "checkout.session.async_payment_failed", "cs_nobody")
        .await
        .assert_ok();

    assert_eq!(reload(&paid).await.status, OrderStatus::Paid);
    assert_eq!(reload(&expired).await.status, OrderStatus::Cancelled);
    assert_eq!(stock_of(&record).await, Some(1));
}

#[laravel::test]
async fn a_paid_order_tells_the_owner_thanks_the_customer_and_fires_webhooks(_app: Application) {
    connect_stripe().await;
    configure_mail().await;
    save(json!({
        "contact_email": "owner@acme.test",
        "slack_webhook_url": "https://93.184.216.34/services/T/B/x",
    }))
    .await;
    create!(Webhook::factory() {
        name: "CRM",
        url: "https://93.184.216.34/hooks/crm",
        secret: webhooks::encrypted_secret("whsec_orders").unwrap(),
        events: Json(vec!["order.paid".to_owned()]),
        active: true,
    })
    .await
    .unwrap();
    let mail = mail::fake();
    let queue = queue::fake();
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_notify",
        200,
        checkout_session("cs_notify", json!({})),
    )]);
    let order = order_with(json!({ "stripe_session_id": "cs_notify", "reference": "MAIL0001" })).await;
    item_for(&order, None, 2, 0).await;

    orders::fulfil("cs_notify").await.unwrap();
    orders::fulfil("cs_notify").await.unwrap();

    mail.assert_queued_times::<OrderReceived>(1);
    mail.assert_queued_where::<OrderReceived>(|email| {
        email.has_to("owner@acme.test") && email.subject() == "New order MAIL0001"
    });
    mail.assert_queued_times::<OrderConfirmation>(1);
    mail.assert_queued_where::<OrderConfirmation>(|email| {
        email.has_to("buyer@example.com") && email.subject().contains("MAIL0001")
    });
    queue.assert_pushed_times::<PostOrderToSlack>(1);
    queue.assert_pushed_times::<DeliverWebhook>(1);
}

fn app_without_a_sender() -> Application {
    app::testing::configure()
        .with_config(|config, _| config.mail.from = mail::Address::new(""))
        .create()
}

#[laravel::test(app = app_without_a_sender)]
async fn an_order_with_no_owner_address_skips_the_owner_email_and_still_posts_to_slack(_app: Application) {
    connect_stripe().await;
    save(json!({ "slack_webhook_url": "https://93.184.216.34/services/T/B/x" })).await;
    let mail = mail::fake();
    let queue = queue::fake();
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_ownerless",
        200,
        checkout_session("cs_ownerless", json!({})),
    )]);
    let order = order_with(json!({ "stripe_session_id": "cs_ownerless" })).await;

    orders::fulfil("cs_ownerless").await.unwrap();

    assert_eq!(reload(&order).await.status, OrderStatus::Paid);
    mail.assert_queued_times::<OrderReceived>(0);
    mail.assert_queued_times::<OrderConfirmation>(0);
    queue.assert_pushed_times::<PostOrderToSlack>(1);
}

#[laravel::test(app = app_without_a_sender)]
async fn order_emails_send_from_the_saved_mail_address_when_the_server_has_none(_app: Application) {
    connect_stripe().await;
    configure_mail().await;
    let mail = mail::fake();
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_saved_sender",
        200,
        checkout_session("cs_saved_sender", json!({})),
    )]);
    let order = order_with(json!({ "stripe_session_id": "cs_saved_sender" })).await;

    orders::fulfil("cs_saved_sender").await.unwrap();

    assert!(reload(&order).await.followed_up_at.is_some());
    mail.assert_queued_where::<OrderConfirmation>(|email| email.has_to("buyer@example.com"));
    assert_eq!(
        submissions::sender(&SiteSettings::current().await.unwrap()).email(),
        "shop@acme.test"
    );
}

#[laravel::test]
async fn the_customer_is_not_emailed_while_mail_is_not_set_up(_app: Application) {
    connect_stripe().await;
    let mail = mail::fake();
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_quiet",
        200,
        checkout_session("cs_quiet", json!({})),
    )]);
    order_with(json!({ "stripe_session_id": "cs_quiet" })).await;

    orders::fulfil("cs_quiet").await.unwrap();

    mail.assert_queued_times::<OrderConfirmation>(0);
}

#[laravel::test]
async fn order_messages_list_the_items_address_and_link(_app: Application) {
    let mut order = Order::factory().paid().create().await.unwrap();
    update!(order {
        reference: "SLCK0001".to_owned(),
        name: Some("Ada <Shopper>".to_owned()),
        oversold: true,
        shipping_address: Some(
            json!({ "name": "Ada Shopper", "address": { "line1": "1 Main St", "city": "Toronto" } })
        ),
    })
    .await
    .unwrap();
    item_for(&order, None, 2, 0).await;
    update!(OrderItem::query() { name: "Lamp & shade".to_owned() })
        .await
        .unwrap();

    let payload = order_messages::slack_payload(&order).await.unwrap();
    assert_eq!(payload["text"], "New order SLCK0001");
    let summary = payload["blocks"][1]["text"]["text"].as_str().unwrap();
    assert!(summary.contains("Ada &lt;Shopper&gt;") && summary.contains("Lamp &amp; shade × 2"));
    assert_eq!(payload["blocks"][2]["elements"][0]["url"], orders::admin_url(&order));

    let data = orders::order_data(&order).await.unwrap();
    assert_eq!(data["reference"], "SLCK0001");
    assert_eq!(data["items"][0]["quantity"], 2);
    assert_eq!(data["admin_url"], orders::admin_url(&order));
}

#[laravel::test]
async fn the_success_page_confirms_the_order_only_to_whoever_placed_it(app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![
        (
            "GET",
            "/v1/checkout/sessions/cs_done",
            200,
            checkout_session("cs_done", json!({})),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_member",
            200,
            checkout_session("cs_member", json!({ "payment_status": "unpaid" })),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_private",
            200,
            checkout_session("cs_private", json!({})),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_offline",
            500,
            json!({ "error": { "message": "Stripe is down" } }),
        ),
    ]);
    let order = order_with(json!({ "stripe_session_id": "cs_done", "reference": "WXYZ9876" })).await;
    item_for(&order, None, 1, 0).await;

    let response = app
        .get("/checkout/success?session_id=cs_done")
        .with_session(json!({ orders::LAST_ORDER_KEY: order.id, "cart": { "5": 1 } }))
        .await;
    response
        .assert_ok()
        .assert_see("Your order WXYZ9876 is confirmed.")
        .assert_see("Walnut lamp")
        .assert_session_missing("cart");
    assert_eq!(reload(&order).await.status, OrderStatus::Paid);

    let member = create!(User::factory() {}).await.unwrap();
    order_with(json!({ "stripe_session_id": "cs_member", "user_id": member.id })).await;
    app.get("/checkout/success?session_id=cs_member")
        .acting_as(&member)
        .await
        .assert_see("Your payment is being processed. We will email you once it clears.");

    order_with(json!({ "stripe_session_id": "cs_private", "reference": "SECRET01" })).await;
    let stranger = app
        .get("/checkout/success?session_id=cs_private")
        .with_session(json!({ "cart": { "5": 1 } }))
        .await;
    stranger
        .assert_ok()
        .assert_see("Your order has been received.")
        .assert_dont_see("SECRET01");
    assert!(stranger.session("cart").is_some());

    let offline = order_with(json!({ "stripe_session_id": "cs_offline" })).await;
    app.get("/checkout/success?session_id=cs_offline")
        .with_session(json!({ orders::LAST_ORDER_KEY: offline.id }))
        .await
        .assert_ok()
        .assert_see("We are confirming your payment with the bank. This page will show your order once it does.");
}

#[laravel::test]
async fn reconciling_settles_checkouts_that_never_reached_the_site(app: Application) {
    let stale = |session: Option<&'static str>, reference: &'static str| async move {
        let mut order = order_with(json!({ "stripe_session_id": session, "reference": reference })).await;
        update!(order {
            stripe_session_id: session.map(str::to_owned),
            expires_at: Some((laravel::now() - 10.minutes()).timestamp()),
        })
        .await
        .unwrap();
        order
    };
    let untouched = stale(Some("cs_waiting"), "WAIT0001").await;
    app.command("wireup:reconcile-orders").await.assert_successful();
    assert_eq!(reload(&untouched).await.status, OrderStatus::Pending);

    connect_stripe().await;
    let http = fake_stripe(vec![
        (
            "GET",
            "/v1/checkout/sessions/cs_complete",
            200,
            checkout_session("cs_complete", json!({})),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_open",
            200,
            checkout_session("cs_open", json!({ "status": "open" })),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_expired",
            200,
            checkout_session("cs_expired", json!({ "status": "expired" })),
        ),
        (
            "POST",
            "/v1/checkout/sessions/cs_open/expire",
            200,
            checkout_session("cs_open", json!({ "status": "expired" })),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_waiting",
            500,
            json!({ "error": { "message": "Stripe is down" } }),
        ),
    ]);
    let completed = stale(Some("cs_complete"), "DONE0001").await;
    let open = stale(Some("cs_open"), "OPEN0001").await;
    let expired = stale(Some("cs_expired"), "GONE0001").await;
    let orphan = stale(None, "LOST0001").await;
    let recent = order_with(json!({ "stripe_session_id": "cs_recent" })).await;

    app.command("wireup:reconcile-orders")
        .await
        .assert_successful()
        .assert_output_contains("Checked 5 unfinished orders.")
        .assert_error_output_contains("Could not check order WAIT0001 with Stripe.");

    assert_eq!(reload(&completed).await.status, OrderStatus::Paid);
    assert_eq!(reload(&open).await.status, OrderStatus::Cancelled);
    assert_eq!(reload(&expired).await.status, OrderStatus::Cancelled);
    assert_eq!(reload(&orphan).await.status, OrderStatus::Cancelled);
    assert_eq!(reload(&recent).await.status, OrderStatus::Pending);
    assert_eq!(reload(&untouched).await.status, OrderStatus::Pending);
    assert_eq!(sent(&http, "POST", "/v1/checkout/sessions/cs_open/expire").len(), 1);
}

#[laravel::test]
async fn week_old_unpaid_checkouts_are_deleted(app: Application) {
    let record = lamp("5", Some(1)).await;
    let mut make = Vec::new();
    for (status, paid) in [
        ("cancelled", false),
        ("pending", false),
        ("refunded", true),
        ("cancelled", true),
    ] {
        let mut order =
            order_with(json!({ "stripe_session_id": format!("cs_{}", make.len()), "status": status })).await;
        update!(order {
            created_at: laravel::now() - 8.days(),
            paid_at: paid.then(|| laravel::now().timestamp()),
        })
        .await
        .unwrap();
        make.push(order);
    }
    item_for(&make[1], Some(&record), 2, 2).await;
    let recent = order_with(json!({ "stripe_session_id": "cs_recent", "status": "cancelled" })).await;

    app.command("wireup:prune-abandoned-orders")
        .await
        .assert_successful()
        .assert_output_contains("Deleted 2 abandoned checkouts.");

    assert!(Order::find(make[0].id).await.unwrap().is_none());
    assert!(Order::find(make[1].id).await.unwrap().is_none());
    assert!(Order::find(make[2].id).await.unwrap().is_some());
    assert!(Order::find(make[3].id).await.unwrap().is_some());
    assert!(Order::find(recent.id).await.unwrap().is_some());
    assert_eq!(stock_of(&record).await, Some(3));
    assert_eq!(OrderItem::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn record_pages_show_the_buy_box_and_the_header_shows_the_cart(app: Application) {
    let fields = json!([
        { "key": "heading", "type": "text", "translatable": true, "label": { "en": "Heading" }, "placement": "main" },
        { "key": "current_price", "type": "money", "translatable": false, "label": { "en": "Price" }, "placement": "sidebar" },
    ]);
    let record_type = sellable_type(Some(fields), true).await;
    let record = sellable_in(
        &record_type,
        json!({ "heading": { "en": "Walnut lamp" }, "current_price": "12.50" }),
        Some(4),
    )
    .await;
    let url = format!("/{}/{}", record_type.slug_prefix, record.slug().await.unwrap());

    app.get(&url)
        .await
        .assert_ok()
        .assert_dont_see("data-buy-box")
        .assert_dont_see("data-cart-icon");

    connect_stripe().await;
    app.get(&url)
        .with_session(cart(&[(&record, 2)]))
        .await
        .assert_ok()
        .assert_see_html("data-buy-box")
        .assert_see_html(&format!("action=\"/cart/add/{}\"", record.id))
        .assert_see_html("max=\"4\"")
        .assert_see("2 in your cart")
        .assert_see_html("aria-label=\"Cart (2)\"");
}

fn app_with_a_sender() -> Application {
    app::testing::configure()
        .with_config(|config, _| config.mail.from = mail::Address::new("shop@acme.test"))
        .create()
}

#[laravel::test(app = app_with_a_sender)]
async fn without_a_contact_address_the_owner_copy_goes_to_the_sender_and_replies_go_nowhere(_app: Application) {
    connect_stripe().await;
    configure_mail().await;
    let mail = mail::fake();
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_alone",
        200,
        checkout_session("cs_alone", json!({})),
    )]);
    order_with(json!({ "stripe_session_id": "cs_alone" })).await;

    orders::fulfil("cs_alone").await.unwrap();

    mail.assert_queued_where::<OrderReceived>(|email| email.has_to("shop@acme.test"));
    mail.assert_queued_times::<OrderConfirmation>(1);
    mail.assert_queued_where::<OrderConfirmation>(|email| {
        email.has_to("buyer@example.com") && email.reply_to().is_empty()
    });
}

#[laravel::test]
async fn shipping_rates_carry_no_tax_behaviour_when_stripe_does_not_calculate_tax(app: Application) {
    connect_stripe().await;
    save(json!({
        "shop_shipping_countries": ["CA"],
        "shop_shipping_rates": [{ "name": "Standard delivery", "amount": "5.00" }],
    }))
    .await;
    let http = fake_stripe(vec![created_session()]);
    let record = sellable(json!({ "current_price": "20", "shippable": true }), None).await;

    app.post("/checkout")
        .with_session(cart(&[(&record, 1)]))
        .await
        .assert_redirect();

    let params = &sent(&http, "POST", "/v1/checkout/sessions")[0];
    assert_eq!(
        params["shipping_options[0][shipping_rate_data][display_name]"],
        "Standard delivery"
    );
    assert!(
        params
            .get("shipping_options[0][shipping_rate_data][tax_behavior]")
            .is_none()
    );
    assert!(params.get("automatic_tax[enabled]").is_none());
}

#[laravel::test]
async fn a_late_payment_for_a_deleted_product_is_simply_marked_paid(_app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/*",
        200,
        checkout_session("cs_removed", json!({})),
    )]);
    let removed = lamp("5", Some(3)).await;
    let order = order_with(json!({ "stripe_session_id": "cs_removed", "status": "cancelled" })).await;
    item_for(&order, Some(&removed), 1, 0).await;
    Record::query()
        .filter(Record::id.eq(removed.id))
        .delete()
        .await
        .unwrap();

    orders::fulfil("cs_removed").await.unwrap();

    let order = reload(&order).await;
    assert_eq!((order.status, order.oversold), (OrderStatus::Paid, false));
}

#[laravel::test]
async fn returning_to_the_cart_leaves_paid_orders_and_unreachable_checkouts_alone(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![
        (
            "POST",
            "/v1/checkout/sessions/cs_down/expire",
            500,
            json!({ "error": { "message": "Stripe is down" } }),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_down",
            500,
            json!({ "error": { "message": "Stripe is down" } }),
        ),
    ]);
    let paid = order_with(json!({ "stripe_session_id": "cs_paid", "status": "paid" })).await;
    let unreachable = order_with(json!({ "stripe_session_id": "cs_down" })).await;

    app.get("/cart")
        .with_session(json!({ orders::LAST_ORDER_KEY: paid.id }))
        .await
        .assert_ok();
    http.assert_nothing_sent();
    assert_eq!(reload(&paid).await.status, OrderStatus::Paid);

    app.get("/cart")
        .with_session(json!({ orders::LAST_ORDER_KEY: unreachable.id }))
        .await
        .assert_ok();
    assert_eq!(sent(&http, "POST", "/v1/checkout/sessions/cs_down/expire").len(), 1);
    assert_eq!(reload(&unreachable).await.status, OrderStatus::Pending);
}

#[laravel::test]
async fn checkout_is_not_available_while_viewing_as_someone_else(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![created_session()]);
    let record = lamp("12.50", Some(3)).await;
    let admin = create!(User::factory().role(&app::models::Role::preset("admin").await.unwrap()) {})
        .await
        .unwrap();
    let member = create!(User::factory().role(&app::models::Role::preset("member").await.unwrap()) {})
        .await
        .unwrap();
    let started = app
        .post(format!("/admin/users/{}/impersonate", member.id))
        .acting_as(&admin)
        .await;

    app.post("/checkout")
        .with_cookies_from(&started)
        .with_session(json!({ "cart": cart(&[(&record, 1)]) }))
        .from("/cart")
        .await
        .assert_redirect_to("/cart")
        .assert_session_has(
            "warning",
            "This is not available while you view the site as someone else.",
        );

    http.assert_nothing_sent();
    assert_eq!(Order::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn the_success_page_without_a_known_checkout_just_says_thanks(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![]);

    app.get("/checkout/success")
        .await
        .assert_ok()
        .assert_see("Your order has been received.");
    app.get("/checkout/success?session_id=cs_unknown")
        .await
        .assert_ok()
        .assert_see("Your order has been received.");

    http.assert_nothing_sent();
}

#[laravel::test]
async fn new_orders_are_posted_to_slack_when_a_webhook_is_saved(app: Application) {
    let slack_url = "https://93.184.216.34/services/T/B/orders";
    let order = order_with(json!({ "reference": "SLACK001" })).await;
    let http = client::fake().with(
        slack_url,
        client::sequence()
            .push(client::response().status(200))
            .push(client::response().status(500)),
    );

    app.job(PostOrderToSlack { order_id: order.id })
        .await
        .assert_succeeded();
    http.assert_nothing_sent();

    settings::set([("slack_webhook_url".to_owned(), json!(slack_url))])
        .await
        .unwrap();
    app.job(PostOrderToSlack { order_id: 999_999 }).await.assert_succeeded();
    app.job(PostOrderToSlack { order_id: order.id })
        .await
        .assert_succeeded();
    http.assert_sent(|request| {
        request.url() == slack_url
            && serde_json::from_slice::<Value>(request.body()).unwrap()["text"]
                .as_str()
                .is_some_and(|text| text.contains("SLACK001"))
    });

    assert!(
        PostOrderToSlack::dispatch_sync(PostOrderToSlack { order_id: order.id })
            .await
            .unwrap_err()
            .to_string()
            .starts_with("Slack webhook failed: ")
    );
}

async fn fulfilled_order(session: &str, overrides: Value, locale: &str) -> Order {
    connect_stripe().await;
    configure_mail().await;
    save(json!({ "contact_email": "owner@acme.test" })).await;
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/*",
        200,
        checkout_session(session, overrides),
    )]);
    let mut order = order_with(json!({ "stripe_session_id": session, "reference": "MAIL0002" })).await;
    update!(order {
        locale: locale.to_owned()
    })
    .await
    .unwrap();
    item_for(&order, None, 2, 0).await;

    orders::fulfil(session).await.unwrap();

    reload(&order).await
}

#[laravel::test]
async fn order_emails_list_the_items_totals_address_and_who_to_reply_to(_app: Application) {
    let mail = mail::fake();
    let order = fulfilled_order("cs_content", json!({}), "en").await;

    mail.assert_queued_where::<OrderReceived>(|email| {
        let html = email.html().unwrap_or_default();

        email.reply_to().first().map(|address| address.email()) == Some("buyer@example.com")
            && html.contains("Sam Buyer paid $26.50.")
            && html.contains("Walnut lamp")
            && html.contains("1 Main St, Toronto, CA")
            && html.contains(&orders::admin_url(&order))
            && !html.contains("Total")
    });
    mail.assert_queued_where::<OrderConfirmation>(|email| {
        let html = email.html().unwrap_or_default();

        email.reply_to().first().map(|address| address.email()) == Some("owner@acme.test")
            && html.contains("Thank you for your order")
            && html.contains("$5.00")
            && html.contains("$1.50")
            && html.contains("$26.50")
            && html.contains("1 Main St, Toronto, CA")
            && !html.contains(&orders::admin_url(&order))
    });
}

#[laravel::test]
async fn a_guest_order_without_an_email_has_no_reply_address_and_no_receipt(_app: Application) {
    let mail = mail::fake();
    fulfilled_order(
        "cs_guest",
        json!({ "customer_details": { "email": null, "name": null } }),
        "en",
    )
    .await;

    mail.assert_queued_where::<OrderReceived>(|email| {
        email.reply_to().is_empty() && email.html().is_some_and(|html| html.contains("A guest paid $26.50."))
    });
    mail.assert_queued_times::<OrderConfirmation>(0);
}

#[laravel::test]
async fn the_receipt_uses_the_buyers_language_and_the_owners_wording(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    save(json!({ "ui_translations": { "fr": { "Thank you for your order": "Merci pour votre commande" } } })).await;
    let mail = mail::fake();
    fulfilled_order("cs_french", json!({}), "fr").await;

    mail.assert_queued_where::<OrderConfirmation>(|email| {
        email
            .html()
            .is_some_and(|html| html.contains("Merci pour votre commande") && html.contains("26,50\u{a0}$"))
    });
    mail.assert_queued_where::<OrderReceived>(|email| {
        email
            .html()
            .is_some_and(|html| !html.contains("Merci") && html.contains("New order") && html.contains("$26.50"))
    });

    let mut lamp = lamp("12.50", Some(5)).await;
    update!(lamp {
        metadata: Some(json!({ "published_locales": ["en", "fr"] }))
    })
    .await
    .unwrap();
    app.get("/fr/cart")
        .with_session(json!({ "cart": { lamp.id.to_string(): 2 } }))
        .await
        .assert_ok()
        .assert_see("25,00\u{a0}$");
}

#[laravel::test]
async fn adding_the_same_item_again_adds_to_its_quantity(app: Application) {
    connect_stripe().await;
    let record = lamp("12.50", Some(5)).await;

    let first = app
        .post(format!("/cart/add/{}", record.id))
        .form([("quantity", "1")])
        .await;
    let second = app
        .post(format!("/cart/add/{}", record.id))
        .with_cookies_from(&first)
        .form([("quantity", "2")])
        .await;
    assert_eq!(second.session("cart").unwrap()[record.id.to_string()], 3);

    app.get("/cart")
        .with_cookies_from(&second)
        .await
        .assert_ok()
        .assert_see("$37.50");
}

#[laravel::test]
async fn changing_the_quantity_drops_an_item_that_stopped_being_for_sale(app: Application) {
    connect_stripe().await;
    let mut record = lamp("12.50", Some(5)).await;
    update!(record { stock: Some(0) }).await.unwrap();

    let changed = app
        .post(format!("/cart/{}", record.id))
        .with_session(cart(&[(&record, 1)]))
        .form([("quantity", "2")])
        .await;

    changed.assert_redirect_to("/cart");
    assert_eq!(changed.session("cart").unwrap(), &json!({}));
}

#[laravel::test]
async fn an_item_without_its_own_page_is_listed_without_a_link(app: Application) {
    connect_stripe().await;
    let record_type = RecordType::factory()
        .state(|record_type, _| record_type.sellable(true).has_detail_page(false))
        .create()
        .await
        .unwrap();
    let record = sellable_in(
        &record_type,
        json!({ "current_price": "8", "heading": { "en": "Gift card" } }),
        None,
    )
    .await;

    let html = app
        .get("/cart")
        .with_session(cart(&[(&record, 1)]))
        .await
        .assert_ok()
        .text();

    assert!(html.contains("Gift card"));
    assert!(!html.contains("Gift card</a>"));
}

#[laravel::test]
async fn the_cart_wording_is_listed_among_the_editable_strings(_: Application) {
    let cart = ui_strings::catalog()
        .iter()
        .find(|group| group.group == "Cart")
        .unwrap();

    assert!(cart.strings.iter().any(|string| string == "Your cart is empty."));
    assert!(cart.strings.iter().any(|string| string == "Continue shopping"));
    let account = ui_strings::catalog()
        .iter()
        .find(|group| group.group == "Account")
        .unwrap();
    assert!(account.strings.iter().any(|string| string == "My account"));
}

#[laravel::test]
async fn a_cart_address_naming_someone_elses_order_leaves_it_alone(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![]);
    let foreign = order_with(json!({ "stripe_session_id": "cs_foreign", "reference": "THEIRS01" })).await;

    app.get("/cart?cancelled=THEIRS01").await.assert_ok();

    http.assert_nothing_sent();
    assert_eq!(reload(&foreign).await.status, OrderStatus::Pending);
}

#[laravel::test]
async fn a_delayed_payment_that_clears_completes_the_order(app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_cleared",
        200,
        checkout_session("cs_cleared", json!({})),
    )]);
    let order = order_with(json!({ "stripe_session_id": "cs_cleared", "status": "processing" })).await;

    webhook(&app, "checkout.session.async_payment_succeeded", "cs_cleared")
        .await
        .assert_ok();

    assert_eq!(reload(&order).await.status, OrderStatus::Paid);
}

#[laravel::test]
async fn returned_stock_clears_saved_pages_only_when_an_item_was_sold_out(app: Application) {
    let shop = Page::factory().published().create().await.unwrap();
    shop.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Shop".to_owned())]),
    )]))
    .await
    .unwrap();
    shop.set_slugs().await.unwrap();
    let in_stock = lamp("5", Some(3)).await;
    let sold_out = lamp("5", Some(0)).await;
    let first = order_with(json!({ "stripe_session_id": "cs_first" })).await;
    item_for(&first, Some(&in_stock), 1, 1).await;
    let second = order_with(json!({ "stripe_session_id": "cs_second" })).await;
    item_for(&second, Some(&sold_out), 1, 1).await;
    app.get("/shop").await.assert_header("x-page-cache", "miss");
    app.get("/shop").await.assert_header("x-page-cache", "hit");

    orders::release(&first).await.unwrap();
    assert_eq!(stock_of(&in_stock).await, Some(4));
    app.get("/shop").await.assert_header("x-page-cache", "hit");

    orders::release(&second).await.unwrap();
    assert_eq!(stock_of(&sold_out).await, Some(1));
    app.get("/shop").await.assert_header("x-page-cache", "miss");
}

#[laravel::test]
async fn the_buy_box_stays_when_the_price_is_hidden_and_joins_the_sidebar_when_there_is_one(app: Application) {
    connect_stripe().await;
    let hidden_only = sellable_type(
        Some(json!([
            { "key": "heading", "type": "text", "translatable": true, "label": { "en": "Heading" }, "placement": "hidden" },
            { "key": "current_price", "type": "money", "label": { "en": "Price" }, "placement": "hidden" },
        ])),
        true,
    )
    .await;
    let with_sidebar = sellable_type(
        Some(json!([
            { "key": "current_price", "type": "money", "label": { "en": "Price" }, "placement": "hidden" },
            { "key": "sku", "type": "text", "label": { "en": "SKU" }, "placement": "sidebar" },
        ])),
        true,
    )
    .await;
    let lamp = sellable_in(&hidden_only, json!({ "current_price": "12.50" }), Some(4)).await;
    let chair = sellable_in(&with_sidebar, json!({ "current_price": "40", "sku": "ABC-1" }), Some(2)).await;

    let alone = app
        .get(format!("/{}/{}", hidden_only.slug_prefix, lamp.slug().await.unwrap()))
        .await
        .assert_ok()
        .text();
    assert!(alone.contains("data-buy-box"));
    assert!(!alone.contains(r#"data-field="current_price""#));

    let beside = app
        .get(format!("/{}/{}", with_sidebar.slug_prefix, chair.slug().await.unwrap()))
        .await
        .assert_ok()
        .text();
    let sidebar = beside.find(r#"data-placement="sidebar""#).expect("sidebar");
    let sku = beside.find("ABC-1").expect("sku");
    let buy_box = beside.find("data-buy-box").expect("buy box");
    assert!(sidebar < sku && sku < buy_box);
}

#[laravel::test]
async fn an_order_webhook_fires_once_for_each_real_status_change(_app: Application) {
    connect_stripe().await;
    let hook = create!(Webhook::factory() {
        name: "CRM",
        url: "https://93.184.216.34/hooks/crm",
        secret: webhooks::encrypted_secret("whsec_orders").unwrap(),
        events: Json(vec!["order.paid".to_owned(), "order.refunded".to_owned()]),
        active: true,
    })
    .await
    .unwrap();
    let _queue = queue::fake();
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/checkout/sessions/cs_status",
        200,
        checkout_session("cs_status", json!({})),
    )]);
    let order = order_with(json!({ "stripe_session_id": "cs_status", "reference": "HOOK0001" })).await;
    item_for(&order, None, 1, 0).await;

    orders::fulfil("cs_status").await.unwrap();
    let paid = reload(&order).await;
    let intent = paid.stripe_payment_intent.clone().expect("payment intent");
    orders::record_refund(&intent, paid.total_amount, true).await.unwrap();
    orders::record_refund(&intent, paid.total_amount, true).await.unwrap();

    let deliveries = WebhookDelivery::query()
        .filter(WebhookDelivery::webhook_id.eq(hook.id))
        .order_by(WebhookDelivery::id.asc())
        .get()
        .await
        .unwrap();
    let events: Vec<&str> = deliveries.iter().map(|delivery| delivery.event.as_str()).collect();
    assert_eq!(events, ["order.paid", "order.refunded"]);
    let data = &deliveries[1].payload["data"];
    assert_eq!(data["reference"], "HOOK0001");
    assert_eq!(data["status"], "refunded");
    assert_eq!(data["amounts"]["refunded"], paid.total_amount);
}
