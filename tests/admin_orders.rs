use std::collections::BTreeMap;

use app::models::{
    Activity, Booking, BookingClaim, BookingStatus, HasSlugs, HasTranslations, Order, OrderItem, OrderStatus, Record,
    RecordType, Role, User,
};
use app::services::site_settings::SiteSettings;
use app::services::{booking_actions, orders, settings, shop, stripe};
use laravel::db::Json;
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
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

fn refunds_ok() -> Route {
    (
        "POST",
        "/v1/refunds",
        200,
        json!({ "id": "re_1", "object": "refund", "status": "succeeded" }),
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

async fn owner() -> User {
    let role = Role::preset("owner").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn user_with(abilities: &[&str]) -> User {
    let role = create!(Role::factory() {
        key: format!("limited-{}", laravel::str::random(6).to_lowercase()),
        name: "Limited",
        abilities: Json(abilities.iter().map(|ability| (*ability).to_owned()).collect::<Vec<_>>()),
    })
    .await
    .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn member() -> User {
    let role = Role::preset("member").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn toast(response: &TestResponse) -> String {
    response.session("toast").unwrap()["text"].as_str().unwrap().to_owned()
}

async fn paid(reference: &str) -> Order {
    let mut order = Order::factory().paid().create().await.unwrap();
    update!(order {
        reference: reference.to_owned()
    })
    .await
    .unwrap();

    order
}

async fn refundable(record: Option<&Record>) -> Order {
    let mut order = paid("REFUND01").await;
    update!(order {
        stripe_payment_intent: Some("pi_refund".to_owned()),
        total_amount: 3000,
    })
    .await
    .unwrap();
    item(&order, record, 2, 0).await;

    order
}

async fn item(order: &Order, record: Option<&Record>, quantity: u32, reserved: u32) -> OrderItem {
    let (order_id, record_id) = (order.id, record.map(|record| record.id));
    OrderItem::factory()
        .state(move |item, _| {
            item.order_id(order_id)
                .record_id(record_id)
                .quantity(quantity)
                .reserved_stock(reserved)
        })
        .create()
        .await
        .unwrap()
}

async fn stocked(stock: u32) -> Record {
    let record_type = RecordType::factory()
        .state(|record_type, _| record_type.sellable(true).has_detail_page(true))
        .create()
        .await
        .unwrap();
    let record = Record::factory()
        .published()
        .state(move |record, _| {
            record
                .record_type_id(record_type.id)
                .data(Some(json!({ "current_price": "15" })))
                .stock(Some(stock))
        })
        .create()
        .await
        .unwrap();
    let title = BTreeMap::from([("en".to_owned(), "Lamp".to_owned())]);
    record
        .store_translations(&BTreeMap::from([("title".to_owned(), title)]))
        .await
        .unwrap();
    record.set_slugs().await.unwrap();

    record
}

async fn stock_of(record: &Record) -> Option<u32> {
    Record::find(record.id).await.unwrap().unwrap().stock
}

async fn reload(order: &Order) -> Order {
    Order::find(order.id).await.unwrap().unwrap()
}

async fn events(event: &str) -> Vec<Activity> {
    Activity::query().filter(Activity::event.eq(event)).get().await.unwrap()
}

fn references(response: &TestResponse) -> Vec<String> {
    response
        .assert_inertia()
        .prop("orders.data")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["reference"].as_str().unwrap().to_owned())
        .collect()
}

async fn upcoming_booking(order: &Order) -> Booking {
    let order_id = order.id;
    let booking = Booking::factory()
        .starting(laravel::now().timestamp() + 48.hours(), 60)
        .state(move |booking, _| booking.order_id(Some(order_id)))
        .create()
        .await
        .unwrap();
    booking_actions::claim(&booking).await.unwrap();

    booking
}

#[laravel::test]
async fn staff_list_filter_search_and_sort_orders(app: Application) {
    let owner = owner().await;
    let mut small = paid("PAID0001").await;
    update!(small {
        total_amount: 900,
        name: Some("Ada Shopper".to_owned()),
        oversold: true
    })
    .await
    .unwrap();
    let mut big = paid("PAID0002").await;
    update!(big {
        total_amount: 5000,
        email: Some("big@example.com".to_owned())
    })
    .await
    .unwrap();
    create!(Order::factory() { reference: "WAIT0001" }).await.unwrap();

    let list = app.get("/admin/orders").acting_as(&owner).await;
    list.assert_inertia()
        .component("Orders/Index")
        .equals("can.edit", true)
        .equals("filters.sort", "created_at")
        .equals("filters.direction", "desc");
    assert_eq!(references(&list).len(), 3);
    let row = list
        .assert_inertia()
        .prop("orders.data")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["reference"] == "PAID0001")
        .unwrap()
        .clone();
    assert_eq!(row["name"], "Ada Shopper");
    assert_eq!(row["status"]["label"], "Paid");
    assert_eq!(row["total"], "$9.00");
    assert_eq!(
        (
            row["oversold"].clone(),
            row["can_fulfil"].clone(),
            row["can_refund"].clone()
        ),
        (json!(true), json!(true), json!(true))
    );

    let paid_only = app.get("/admin/orders?status=paid").acting_as(&owner).await;
    assert!(!references(&paid_only).contains(&"WAIT0001".to_owned()));
    let searched = app.get("/admin/orders?status=paid&q=big@").acting_as(&owner).await;
    assert_eq!(references(&searched), ["PAID0002"]);
    let by_total = app
        .get("/admin/orders?status=paid&sort=total_amount&direction=desc")
        .acting_as(&owner)
        .await;
    assert_eq!(references(&by_total), ["PAID0002", "PAID0001"]);
    let ascending = app
        .get("/admin/orders?status=paid&sort=total_amount&direction=asc")
        .acting_as(&owner)
        .await;
    assert_eq!(references(&ascending), ["PAID0001", "PAID0002"]);
    app.get("/admin/orders?sort=email")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("filters.sort", "created_at");
}

#[laravel::test]
async fn items_on_an_order_link_to_the_product_for_staff_who_can_edit_it(app: Application) {
    let shop = RecordType::factory()
        .state(|record_type, _| record_type.key("shop").sellable(true))
        .create()
        .await
        .unwrap();
    let lamp = Record::factory()
        .state(move |record, _| record.record_type_id(shop.id))
        .create()
        .await
        .unwrap();
    let order = paid("LINK0001").await;
    for record_id in [Some(lamp.id), Some(lamp.id + 1), None] {
        create!(OrderItem::factory() { order_id: order.id, record_id })
            .await
            .unwrap();
    }

    let address = format!("/admin/records/shop/{}/edit", lamp.id);
    for (viewer, url) in [
        (owner().await, json!(address)),
        (user_with(&["orders.view"]).await, Value::Null),
    ] {
        let response = app.get(format!("/admin/orders/{}", order.id)).acting_as(&viewer).await;
        response
            .assert_inertia()
            .equals("order.items.0.url", url)
            .equals("order.items.1.url", Value::Null)
            .equals("order.items.2.url", Value::Null);
    }
}

#[laravel::test]
async fn the_to_ship_filter_lists_paid_orders_that_are_not_bookings(app: Application) {
    let owner = owner().await;
    paid("SHIP0001").await;
    let booked = paid("BOOKPAID").await;
    upcoming_booking(&booked).await;
    create!(Order::factory() { reference: "WAIT0001" }).await.unwrap();
    create!(Order::factory() { reference: "SENT0001", status: OrderStatus::Fulfilled })
        .await
        .unwrap();

    let list = app.get("/admin/orders?status=to_ship").acting_as(&owner).await;
    list.assert_inertia()
        .equals("filters.status", "to_ship")
        .equals("statuses.0", json!({ "value": "to_ship", "label": "To ship" }));
    assert_eq!(references(&list), ["SHIP0001"]);

    let csv = app
        .get("/admin/orders/export?status=to_ship")
        .acting_as(&owner)
        .await
        .text();
    assert!(csv.contains("SHIP0001") && !csv.contains("BOOKPAID") && !csv.contains("SENT0001"));

    app.get("/admin/orders?status=nonsense")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("filters.status", "");
}

#[laravel::test]
async fn orders_stay_away_from_staff_without_the_ability_and_from_members(app: Application) {
    let order = paid("HIDE0001").await;

    app.get("/admin/orders")
        .acting_as(&user_with(&["pages.view"]).await)
        .await
        .assert_forbidden();
    app.get(format!("/admin/orders/{}", order.id))
        .acting_as(&member().await)
        .await
        .assert_redirect_to("/");
    app.post(format!("/admin/orders/{}/fulfil", order.id))
        .acting_as(&user_with(&["orders.view"]).await)
        .await
        .assert_forbidden();
    assert_eq!(reload(&order).await.status, OrderStatus::Paid);
}

#[laravel::test]
async fn an_order_page_shows_its_items_totals_address_and_stripe_link(app: Application) {
    connect_stripe().await;
    let owner = owner().await;
    let buyer = member().await;
    let mut order = paid("SHOW0001").await;
    update!(order {
        shipping_amount: 500,
        tax_amount: 150,
        discount_amount: 100,
        refunded_amount: 200,
        shipping_method: Some("Standard delivery".to_owned()),
        shipping_address: Some(
            json!({ "name": "Ada Shopper", "address": { "line1": "1 Main St", "city": "Toronto", "state": "ON" } })
        ),
        oversold: true,
        stripe_payment_intent: Some("pi_show".to_owned()),
        user_id: Some(buyer.id),
    })
    .await
    .unwrap();
    create!(OrderItem::factory() { order_id: order.id, name: "Walnut lamp", sku: Some("LAMP-1".to_owned()) })
        .await
        .unwrap();

    app.get(format!("/admin/orders/{}", order.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Orders/Show")
        .equals("order.reference", "SHOW0001")
        .equals("order.items.0.name", "Walnut lamp")
        .equals("order.items.0.sku", "LAMP-1")
        .equals("order.shipping", "$5.00")
        .equals("order.shipping_method", "Standard delivery")
        .equals("order.discount", "$1.00")
        .equals("order.refunded", "$2.00")
        .equals("order.ship_to.name", "Ada Shopper")
        .equals("order.ship_to.lines", json!(["1 Main St", "Toronto ON"]))
        .equals("order.oversold", true)
        .equals("order.member", true)
        .equals("order.remaining", "18.00")
        .equals("order.stripe_url", "https://dashboard.stripe.com/test/payments/pi_show")
        .equals("open_refund", false);

    save(json!({ "stripe_secret_key": "" })).await;
    app.get(format!("/admin/orders/{}", order.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("order.stripe_url", "https://dashboard.stripe.com/payments/pi_show");
    let unpaid = Order::factory().create().await.unwrap();
    assert!(unpaid.stripe_dashboard_url("sk_live_1").is_none());
}

#[laravel::test]
async fn staff_mark_paid_orders_fulfilled_but_not_booking_payments(app: Application) {
    let owner = owner().await;
    let order = paid("SHIP0001").await;
    let unpaid = create!(Order::factory() { reference: "WAIT0001" }).await.unwrap();
    let booked = paid("BOOKPAID").await;
    let booking = upcoming_booking(&booked).await;
    let clearing = create!(Order::factory() { reference: "BANK0001", status: OrderStatus::Processing })
        .await
        .unwrap();
    for (shown, processing) in [(&clearing, true), (&order, false)] {
        app.get(format!("/admin/orders/{}", shown.id))
            .acting_as(&owner)
            .await
            .assert_inertia()
            .equals("order.processing", processing)
            .equals("order.can_fulfil", !processing);
    }

    let response = app
        .post(format!("/admin/orders/{}/fulfil", order.id))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&response), "Order marked as fulfilled.");
    let fulfilled = reload(&order).await;
    assert_eq!(fulfilled.status, OrderStatus::Fulfilled);
    assert!(fulfilled.fulfilled_at.is_some());
    assert_eq!(events("order.fulfilled").await.len(), 1);

    let undone = app
        .post(format!("/admin/orders/{}/unfulfil", order.id))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&undone), "Order marked as not fulfilled.");
    let reopened = reload(&order).await;
    assert_eq!(reopened.status, OrderStatus::Paid);
    assert!(reopened.fulfilled_at.is_none());
    assert_eq!(events("order.reopened").await.len(), 1);
    app.post(format!("/admin/orders/{}/unfulfil", unpaid.id))
        .acting_as(&owner)
        .await;

    app.post(format!("/admin/orders/{}/fulfil", unpaid.id))
        .acting_as(&owner)
        .await;
    app.post(format!("/admin/orders/{}/fulfil", booked.id))
        .acting_as(&owner)
        .await;
    app.post("/admin/orders/999999/fulfil")
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(reload(&unpaid).await.status, OrderStatus::Pending);
    assert_eq!(reload(&booked).await.status, OrderStatus::Paid);

    app.get(format!("/admin/orders/{}", booked.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("order.can_fulfil", false)
        .equals("order.booking.url", format!("/admin/bookings/{}", booking.id));
    app.get(format!("/admin/bookings/{}", booking.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("booking.order.reference", "BOOKPAID")
        .equals("booking.order.url", format!("/admin/orders/{}", booked.id))
        .equals("booking.order.refundable", true);
    let rows = app.get("/admin/orders").acting_as(&owner).await;
    let booked_row = rows
        .assert_inertia()
        .prop("orders.data")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["reference"] == "BOOKPAID")
        .unwrap()
        .clone();
    assert_eq!(booked_row["can_fulfil"], false);
}

#[laravel::test]
async fn staff_mark_several_orders_at_once_and_hear_which_were_skipped(app: Application) {
    let owner = owner().await;
    let first = paid("SHIP0001").await;
    let second = paid("SHIP0002").await;
    let untouched = paid("SHIP0003").await;
    let unpaid = create!(Order::factory() { reference: "WAIT0001" }).await.unwrap();
    let booked = paid("BOOKPAID").await;
    upcoming_booking(&booked).await;
    let bulk = async |action: &str, orders: &[&Order]| {
        let ids: Vec<i64> = orders.iter().map(|order| order.id).collect();

        app.post("/admin/orders/bulk")
            .json(json!({ "action": action, "ids": ids }))
            .acting_as(&owner)
            .await
    };

    assert_eq!(
        toast(&bulk("fulfil", &[&first, &second, &unpaid, &booked]).await),
        "2 orders marked as fulfilled. 2 orders were skipped because they aren’t waiting to be shipped."
    );
    for (order, status) in [
        (&first, OrderStatus::Fulfilled),
        (&second, OrderStatus::Fulfilled),
        (&untouched, OrderStatus::Paid),
        (&unpaid, OrderStatus::Pending),
        (&booked, OrderStatus::Paid),
    ] {
        assert_eq!(reload(order).await.status, status, "{}", order.reference);
    }
    assert_eq!(events("order.fulfilled").await.len(), 2);
    assert_eq!(
        toast(&bulk("fulfil", &[&first]).await),
        "1 order was skipped because it isn’t waiting to be shipped."
    );

    assert_eq!(
        toast(&bulk("unfulfil", &[&first, &untouched]).await),
        "1 order marked as not fulfilled."
    );
    assert_eq!(reload(&first).await.status, OrderStatus::Paid);
    assert_eq!(
        toast(&bulk("unfulfil", &[&first]).await),
        "None of the selected orders were marked as fulfilled."
    );
    assert_eq!(bulk("refund", &[&second]).await.status(), 422);
}

#[laravel::test]
async fn the_sidebar_shows_orders_once_the_shop_is_in_use_with_a_count_to_ship(app: Application) {
    let owner = owner().await;
    let orders_item = |items: &[Value]| items.iter().find(|item| item["label"] == "Orders").cloned();

    let before = app.get("/admin").acting_as(&owner).await;
    let items: Vec<Value> =
        serde_json::from_value(before.assert_inertia().prop("admin.items").unwrap().clone()).unwrap();
    assert!(orders_item(&items).is_none());

    Order::factory().paid().count(2).create().await.unwrap();
    create!(Order::factory() { status: OrderStatus::Fulfilled })
        .await
        .unwrap();
    let booked = paid("BOOKPAID").await;
    upcoming_booking(&booked).await;

    let after = app.get("/admin").acting_as(&owner).await;
    let items: Vec<Value> =
        serde_json::from_value(after.assert_inertia().prop("admin.items").unwrap().clone()).unwrap();
    let item = orders_item(&items).unwrap();
    assert_eq!(item["href"], "/admin/orders");
    assert_eq!(item["badge"], 2);

    let places: Value = app.get("/admin/search?q=sales").acting_as(&owner).await.json();
    assert!(places.to_string().contains("/admin/orders"));
}

#[laravel::test]
async fn orders_export_with_plain_amounts_the_address_and_items(app: Application) {
    app.travel_to("2026-10-29T09:30:00Z".parse::<laravel::time::Timestamp>().unwrap());
    let mut order = paid("EXPORT01").await;
    update!(order {
        subtotal_amount: 123_456,
        shipping_amount: 500,
        total_amount: 123_956,
        shipping_method: Some("Courier".to_owned()),
        shipping_address: Some(json!({ "name": "Sam Buyer", "address": { "line1": "1 Main St", "city": "Toronto", "state": "ON", "postal_code": "M5V 2T6", "country": "CA" } })),
    })
    .await
    .unwrap();
    create!(OrderItem::factory() { order_id: order.id, name: "Desk lamp", quantity: 2_u32 })
        .await
        .unwrap();
    create!(OrderItem::factory() { order_id: order.id, name: "Bulb", quantity: 1_u32 })
        .await
        .unwrap();
    create!(Order::factory() { reference: "PENDING1" }).await.unwrap();

    let response = app
        .get("/admin/orders/export?status=paid")
        .acting_as(&user_with(&["orders.view"]).await)
        .await;
    response.assert_ok();
    assert!(
        response
            .header("content-disposition")
            .unwrap()
            .contains("orders-2026-10-29.csv")
    );
    let csv = response.text();
    let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').trim_end().split('\n').collect();
    assert_eq!(
        lines[0],
        "Order,\"Placed on\",Status,Customer,Email,Currency,Subtotal,Shipping,Tax,Discount,Total,Refunded,\"Shipping method\",\"Shipping address\",Items"
    );
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[1],
        "EXPORT01,\"2026-10-29 09:30\",Paid,\"Sam Buyer\",buyer@example.com,USD,1234.56,5.00,0.00,0.00,1239.56,0.00,Courier,\"Sam Buyer, 1 Main St, Toronto ON M5V 2T6, CA\",\"Desk lamp × 2; Bulb × 1\""
    );
}

#[laravel::test]
async fn refunds_go_through_stripe_and_can_restock_once(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![refunds_ok()]);
    let record = stocked(1).await;
    let order = refundable(Some(&record)).await;

    orders::issue_refund(&order, 1000, true).await.unwrap();
    orders::issue_refund(&reload(&order).await, 500, true).await.unwrap();
    let partly = reload(&order).await;
    assert_eq!((partly.status, partly.refunded_amount), (OrderStatus::Paid, 1500));
    assert!(partly.restocked_at.is_some());
    assert_eq!(stock_of(&record).await, Some(3));

    orders::issue_refund(&partly, 1500, true).await.unwrap();
    assert_eq!(reload(&order).await.status, OrderStatus::Refunded);
    assert_eq!(stock_of(&record).await, Some(3));
    assert_eq!(
        sent(&http, "POST", "/v1/refunds")[0],
        json!({ "payment_intent": "pi_refund", "amount": "1000" })
    );
    let keys = http
        .sent()
        .iter()
        .filter_map(|request| request.header("idempotency-key").map(str::to_owned))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(keys.len(), 3);
    let logged = events("order.refunded").await;
    assert_eq!(logged.len(), 3);
    assert_eq!(
        logged[0].properties.as_ref().unwrap(),
        &json!({ "amount": 1000, "currency": "USD" })
    );

    let owner = owner().await;
    let activity: Value = app
        .get("/admin/settings/activity")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .prop("activities")
        .unwrap()
        .clone();
    assert!(activity.to_string().contains("$10.00"));
    assert!(activity.to_string().contains(&format!("/admin/orders/{}", order.id)));
}

#[laravel::test]
async fn refunds_that_are_too_large_or_for_unpaid_orders_are_refused(_app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![refunds_ok()]);
    let order = refundable(None).await;
    let unpaid = Order::factory().create().await.unwrap();

    for (target, amount, message) in [
        (&order, 3001, "Enter an amount up to what is left to refund."),
        (&order, 0, "Enter an amount up to what is left to refund."),
        (&unpaid, 100, "This order cannot be refunded."),
    ] {
        let error = orders::issue_refund(target, amount, false).await.unwrap_err();
        assert_eq!(orders::refusal(&error).as_deref(), Some(message));
        assert_eq!(error.to_string(), message);
    }
    assert!(sent(&http, "POST", "/v1/refunds").is_empty());
}

#[laravel::test]
async fn staff_refund_from_the_order_page(app: Application) {
    connect_stripe().await;
    let owner = owner().await;
    let order = refundable(Some(&stocked(0).await)).await;

    app.get(format!("/admin/orders/{}?refund=1", order.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("open_refund", true)
        .equals("order.remaining", "30.00")
        .equals("order.restockable", true);

    let _http = fake_stripe(vec![refunds_ok()]);
    let response = app
        .post(format!("/admin/orders/{}/refund", order.id))
        .acting_as(&owner)
        .json(json!({ "amount": "12.50", "restock": false }))
        .await;
    assert_eq!(toast(&response), "Refund issued.");
    assert_eq!(reload(&order).await.refunded_amount, 1250);

    app.post(format!("/admin/orders/{}/refund", order.id))
        .acting_as(&owner)
        .json(json!({ "amount": "" }))
        .await
        .assert_invalid_messages(&[("amount", "Enter an amount up to what is left to refund.")]);
    app.post(format!("/admin/orders/{}/refund", order.id))
        .acting_as(&user_with(&["orders.view"]).await)
        .json(json!({ "amount": "1" }))
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn staff_see_what_stripe_said_when_a_refund_fails(app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![(
        "POST",
        "/v1/refunds",
        400,
        json!({ "error": { "message": "Charge has already been refunded" } }),
    )]);
    let order = refundable(None).await;

    app.post(format!("/admin/orders/{}/refund", order.id))
        .acting_as(&owner().await)
        .json(json!({ "amount": "30" }))
        .await
        .assert_invalid_messages(&[("amount", "Stripe said: Charge has already been refunded")]);
    assert_eq!(reload(&order).await.refunded_amount, 0);
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_refund_stripe_took_but_the_shop_cannot_record_is_retried_without_refunding_twice(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![refunds_ok()]);
    let order = refundable(Some(&stocked(0).await)).await;
    let owner = owner().await;
    laravel::db::query!("ALTER TABLE order_items RENAME TO order_items_away")
        .statement()
        .await
        .unwrap();

    app.post(format!("/admin/orders/{}/refund", order.id))
        .acting_as(&owner)
        .json(json!({ "amount": "10", "restock": true }))
        .await
        .assert_status(500);

    assert_eq!(reload(&order).await.refunded_amount, 0);

    laravel::db::query!("ALTER TABLE order_items_away RENAME TO order_items")
        .statement()
        .await
        .unwrap();
    app.post(format!("/admin/orders/{}/refund", order.id))
        .acting_as(&owner)
        .json(json!({ "amount": "10", "restock": true }))
        .await
        .assert_redirect();

    let keys = http
        .sent()
        .iter()
        .filter(|request| request.url().ends_with("/v1/refunds"))
        .map(|request| request.header("idempotency-key").unwrap_or_default().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(keys.len(), 2);
    assert!(!keys[0].is_empty());
    assert_eq!(keys[0], keys[1]);
    assert_eq!(reload(&order).await.refunded_amount, 1000);
}

#[laravel::test]
async fn staff_cancel_unpaid_orders_unless_they_were_just_paid(app: Application) {
    connect_stripe().await;
    let owner = owner().await;
    let record = stocked(0).await;
    let open = create!(Order::factory() { stripe_session_id: Some("cs_cancel".to_owned()) })
        .await
        .unwrap();
    item(&open, Some(&record), 2, 2).await;
    let just_paid = create!(Order::factory() { stripe_session_id: Some("cs_paid".to_owned()) })
        .await
        .unwrap();
    let unreachable = create!(Order::factory() { stripe_session_id: Some("cs_down".to_owned()) })
        .await
        .unwrap();
    let _http = fake_stripe(vec![
        (
            "POST",
            "/v1/checkout/sessions/cs_cancel/expire",
            200,
            json!({ "id": "cs_cancel", "status": "expired" }),
        ),
        (
            "POST",
            "/v1/checkout/sessions/cs_paid/expire",
            400,
            json!({ "error": { "message": "Session is already complete" } }),
        ),
        (
            "GET",
            "/v1/checkout/sessions/cs_paid",
            200,
            json!({ "id": "cs_paid", "status": "complete", "payment_status": "paid", "amount_subtotal": 2000, "amount_total": 2000, "payment_intent": "pi_paid" }),
        ),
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

    let cancelled = app
        .post(format!("/admin/orders/{}/cancel", open.id))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&cancelled), "Order cancelled and its stock released.");
    assert_eq!(reload(&open).await.status, OrderStatus::Cancelled);
    assert_eq!(stock_of(&record).await, Some(2));
    assert_eq!(events("order.cancelled").await[0].subject_id, Some(open.id));

    let kept = app
        .post(format!("/admin/orders/{}/cancel", just_paid.id))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&kept), "This order was paid in the meantime, so it was kept.");
    assert_eq!(reload(&just_paid).await.status, OrderStatus::Paid);

    let down = app
        .post(format!("/admin/orders/{}/cancel", unreachable.id))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&down), "Stripe could not be reached. Try again in a moment.");
    assert_eq!(reload(&unreachable).await.status, OrderStatus::Pending);

    app.post("/admin/orders/999999/cancel")
        .acting_as(&owner)
        .await
        .assert_redirect();
}

#[laravel::test]
async fn a_full_refund_cancels_an_upcoming_booking(app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![refunds_ok()]);
    let order = refundable(None).await;
    let booking = upcoming_booking(&order).await;

    app.get(format!("/admin/orders/{}", order.id))
        .acting_as(&owner().await)
        .await
        .assert_inertia()
        .equals("order.refund_cancels_booking", true);

    orders::issue_refund(&order, 1000, false).await.unwrap();
    assert_eq!(
        Booking::find(booking.id).await.unwrap().unwrap().status,
        BookingStatus::Confirmed
    );
    orders::issue_refund(&reload(&order).await, 2000, false).await.unwrap();
    assert_eq!(
        Booking::find(booking.id).await.unwrap().unwrap().status,
        BookingStatus::Cancelled
    );
    assert_eq!(
        BookingClaim::query()
            .filter(BookingClaim::booking_id.eq(booking.id))
            .count()
            .await
            .unwrap(),
        0
    );
}

#[laravel::test]
async fn refunds_made_in_the_stripe_dashboard_are_recorded_once(_app: Application) {
    connect_stripe().await;
    let order = refundable(None).await;
    let booking = upcoming_booking(&order).await;
    let past = paid("PAST0001").await;
    update!(Order::query().filter(Order::id.eq(past.id)) { stripe_payment_intent: Some("pi_past".to_owned()) })
        .await
        .unwrap();
    let past_order_id = past.id;
    let finished = Booking::factory()
        .starting(laravel::now().timestamp() - 48.hours(), 60)
        .state(move |booking, _| booking.order_id(Some(past_order_id)))
        .create()
        .await
        .unwrap();

    orders::record_refund("pi_refund", 2000, false).await.unwrap();
    orders::record_refund("pi_refund", 1000, false).await.unwrap();
    assert_eq!(reload(&order).await.refunded_amount, 2000);
    assert_eq!(events("order.refunded").await.len(), 1);

    orders::record_refund("pi_refund", 3000, true).await.unwrap();
    assert_eq!(reload(&order).await.status, OrderStatus::Refunded);
    assert_eq!(
        Booking::find(booking.id).await.unwrap().unwrap().status,
        BookingStatus::Cancelled
    );

    orders::record_refund("pi_past", 2000, true).await.unwrap();
    assert_eq!(
        Booking::find(finished.id).await.unwrap().unwrap().status,
        BookingStatus::Confirmed
    );
    assert!(orders::record_refund("pi_unknown", 100, true).await.unwrap().is_none());

    let settled = orders::record_refund("pi_refund", 3000, true).await.unwrap().unwrap();
    assert_eq!(settled.status, OrderStatus::Refunded);
    assert_eq!(events("order.refunded").await.len(), 3);
}

#[laravel::test]
async fn shop_settings_save_shipping_and_tax_once_stripe_is_connected(app: Application) {
    let owner = owner().await;
    let has_shop = |sections: Vec<Value>| {
        sections
            .to_vec()
            .iter()
            .any(|section| section.to_string().contains("/admin/settings/shop"))
    };

    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.settings", |sections| !has_shop(sections));
    connect_stripe().await;
    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.settings", has_shop);

    save(
        json!({ "shop_shipping_countries": ["GB"], "shop_shipping_rates": [{ "name": "Royal Mail", "amount": "3" }] }),
    )
    .await;
    app.get("/admin/settings/shop")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Shop")
        .equals("form.countries", json!(["GB"]))
        .equals("form.rates", json!([{ "name": "Royal Mail", "amount": "3" }]))
        .equals("max_rates", 5);

    let response = app
        .put("/admin/settings/shop")
        .acting_as(&owner)
        .json(json!({
            "countries": ["CA", "US"],
            "rates": [{ "name": "  Standard delivery ", "amount": "5.50" }],
            "automatic_tax": true,
            "prices_include_tax": true,
        }))
        .await;
    assert_eq!(toast(&response), "Settings saved.");
    let settings = SiteSettings::current().await.unwrap();
    assert_eq!(shop::shipping_countries(&settings), ["CA", "US"]);
    assert_eq!(shop::shipping_rates(&settings)[0].name, "Standard delivery");
    assert_eq!(shop::shipping_rates(&settings)[0].amount, "5.50");
    assert!(shop::calculates_tax(&settings) && shop::prices_include_tax(&settings));
}

#[laravel::test]
async fn shop_settings_refuse_unknown_countries_and_incomplete_rates(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/shop")
        .acting_as(&owner)
        .json(json!({ "countries": ["XX"], "rates": [{ "name": "", "amount": "-1" }] }))
        .await
        .assert_invalid_messages(&[
            ("countries", "Choose countries from the list."),
            ("rates.0.name", "Enter a name for this rate."),
            ("rates.0.amount", "Enter a price from 0 to 100000."),
        ]);
    let six: Vec<Value> = (0..6).map(|_| json!({ "name": "Extra", "amount": "1" })).collect();
    app.put("/admin/settings/shop")
        .acting_as(&owner)
        .json(json!({ "rates": six }))
        .await
        .assert_invalid_messages(&[("rates", "Add at most 5 shipping rates.")]);
    app.put("/admin/settings/shop")
        .acting_as(&user_with(&["settings.view"]).await)
        .json(json!({}))
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn the_stripe_webhook_records_a_dashboard_refund(app: Application) {
    connect_stripe().await;
    let order = refundable(None).await;
    let payload = json!({
        "id": "evt_refund",
        "type": "charge.refunded",
        "data": { "object": { "id": "ch_1", "payment_intent": "pi_refund", "amount_refunded": 3000, "refunded": true } },
    })
    .to_string();
    let timestamp = laravel::now().timestamp().as_second();
    let signature = app::services::image_service::signature(b"whsec_shop", &format!("{timestamp}.{payload}"));

    app.post("/stripe/webhook")
        .header("content-type", "application/json")
        .header("stripe-signature", format!("t={timestamp},v1={signature}"))
        .body(payload)
        .await
        .assert_ok();

    let refunded = reload(&order).await;
    assert_eq!(
        (refunded.status, refunded.refunded_amount),
        (OrderStatus::Refunded, 3000)
    );
}

#[laravel::test]
async fn a_restocking_refund_skips_items_that_are_not_products(_app: Application) {
    connect_stripe().await;
    let _http = fake_stripe(vec![refunds_ok()]);
    let order = refundable(None).await;

    orders::issue_refund(&order, 3000, true).await.unwrap();

    let refunded = reload(&order).await;
    assert_eq!(refunded.status, OrderStatus::Refunded);
    assert!(refunded.restocked_at.is_some());
}

#[laravel::test]
async fn only_pending_orders_are_cancelled_and_manual_ones_skip_stripe(_app: Application) {
    let http = fake_stripe(vec![]);
    let record = stocked(0).await;
    let manual = create!(Order::factory() { stripe_session_id: None::<String> })
        .await
        .unwrap();
    item(&manual, Some(&record), 1, 1).await;
    let paid = paid("PAID0001").await;

    assert!(orders::cancel(&manual).await.unwrap());
    assert!(!orders::cancel(&paid).await.unwrap());

    http.assert_nothing_sent();
    assert_eq!(reload(&manual).await.status, OrderStatus::Cancelled);
    assert_eq!(stock_of(&record).await, Some(1));
    assert_eq!(reload(&paid).await.status, OrderStatus::Paid);
}

#[laravel::test]
async fn orders_sort_by_reference(app: Application) {
    let owner = owner().await;
    paid("BBBB0002").await;
    paid("AAAA0001").await;

    let ascending = app
        .get("/admin/orders?sort=reference&direction=asc")
        .acting_as(&owner)
        .await;
    assert_eq!(references(&ascending), ["AAAA0001", "BBBB0002"]);
    let descending = app
        .get("/admin/orders?sort=reference&direction=desc")
        .acting_as(&owner)
        .await;
    assert_eq!(references(&descending), ["BBBB0002", "AAAA0001"]);
    let oldest_first = app.get("/admin/orders?direction=asc").acting_as(&owner).await;
    assert_eq!(references(&oldest_first).len(), 2);
}

#[laravel::test]
async fn a_refund_amount_sent_as_a_number_is_checked_against_what_is_left(app: Application) {
    connect_stripe().await;
    let http = fake_stripe(vec![refunds_ok()]);
    let owner = owner().await;
    let order = refundable(None).await;

    app.post(format!("/admin/orders/{}/refund", order.id))
        .acting_as(&owner)
        .json(json!({ "amount": 30.01 }))
        .await
        .assert_invalid_messages(&[("amount", "Enter an amount up to what is left to refund.")]);
    assert!(sent(&http, "POST", "/v1/refunds").is_empty());

    let response = app
        .post(format!("/admin/orders/{}/refund", order.id))
        .acting_as(&owner)
        .json(json!({ "amount": 5 }))
        .await;
    assert_eq!(toast(&response), "Refund issued.");
    assert_eq!(reload(&order).await.refunded_amount, 500);
}

#[laravel::test]
async fn shop_settings_drop_repeated_countries_take_numeric_prices_and_limit_rate_names(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/shop")
        .acting_as(&owner)
        .json(json!({ "rates": [{ "name": "n".repeat(101), "amount": 4 }] }))
        .await
        .assert_invalid_messages(&[("rates.0.name", "Keep the rate name under 100 characters.")]);

    app.put("/admin/settings/shop")
        .acting_as(&owner)
        .json(json!({
            "countries": ["CA", "CA", "US"],
            "rates": [{ "name": "Courier", "amount": 7.5 }],
        }))
        .await
        .assert_redirect();

    let settings = SiteSettings::current().await.unwrap();
    assert_eq!(shop::shipping_countries(&settings), ["CA", "US"]);
    assert_eq!(shop::shipping_rates(&settings)[0].amount, "7.5");
}

#[laravel::test]
fn every_order_status_has_a_label_and_a_colour() {
    for status in OrderStatus::ALL {
        assert!(!status.label().is_empty(), "{status:?}");
        assert!(!status.color().is_empty(), "{status:?}");
    }
}

#[laravel::test]
async fn saved_shop_values_that_are_no_longer_valid_are_ignored(_app: Application) {
    let mut rates = vec![
        json!({ "name": "Ok", "amount": "1" }),
        json!({ "name": "", "amount": "2" }),
        json!("junk"),
    ];
    rates.extend(std::iter::repeat_n(json!({ "name": "Extra", "amount": "1" }), 6));
    settings::set([
        ("shop_shipping_countries".to_owned(), json!(["CA", "XX", 7])),
        ("shop_shipping_rates".to_owned(), Value::Array(rates)),
    ])
    .await
    .unwrap();
    let settings = SiteSettings::current().await.unwrap();

    assert_eq!(shop::shipping_countries(&settings), ["CA"]);
    let saved = shop::shipping_rates(&settings);
    assert_eq!(saved.len(), shop::MAX_SHIPPING_RATES);
    assert_eq!((saved[0].name.as_str(), saved[0].amount.as_str()), ("Ok", "1"));
}

#[laravel::test]
async fn an_order_outlives_its_deleted_customer(_app: Application) {
    let customer = create!(User::factory() {}).await.unwrap();
    let order = create!(Order::factory() { user_id: Some(customer.id) }).await.unwrap();

    customer.delete().await.unwrap();

    let kept = reload(&order).await;
    assert_eq!(kept.user_id, None);
    assert_eq!(kept.reference, order.reference);
}

#[laravel::test]
async fn a_paid_order_without_a_stripe_payment_offers_no_refund(app: Application) {
    let owner = owner().await;
    let mut order = paid("NOPAY001").await;
    update!(order {
        stripe_payment_intent: None
    })
    .await
    .unwrap();

    app.get("/admin/orders")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("orders.data.0.can_refund", false);
    app.get(format!("/admin/orders/{}", order.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("order.can_refund", false);
}

#[laravel::test]
async fn the_shop_settings_stay_listed_while_products_can_be_sold(app: Application) {
    let owner = owner().await;
    RecordType::factory()
        .state(|record_type, _| record_type.sellable(true))
        .create()
        .await
        .unwrap();

    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.settings", |sections| {
            sections
                .iter()
                .any(|section| section.to_string().contains("/admin/settings/shop"))
        });
}
