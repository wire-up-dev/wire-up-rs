use app::localization;
use app::models::{Role, User};
use app::services::site_settings::SiteSettings;
use app::services::{image_service, settings, stripe};
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

type Route = (&'static str, &'static str, u16, Value);

fn public_app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://8.8.8.8")
        .create()
}

async fn owner() -> User {
    let role = Role::preset("owner").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn settings_viewer() -> User {
    let role = create!(Role::factory() {
        key: "viewer",
        name: "Viewer",
        abilities: laravel::db::Json(vec!["settings.view".to_owned()]),
    })
    .await
    .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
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
                .find(|(route_method, pattern, _, _)| {
                    *route_method == method
                        && pattern
                            .strip_suffix('*')
                            .map_or(path == *pattern, |prefix| path.starts_with(prefix))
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

fn account() -> Route {
    (
        "GET",
        "/v1/account",
        200,
        json!({ "id": "acct_123", "object": "account", "business_profile": { "name": "Acme Studio" } }),
    )
}

fn endpoint_routes(existing: Value) -> Vec<Route> {
    vec![
        (
            "GET",
            "/v1/webhook_endpoints",
            200,
            json!({ "object": "list", "data": existing, "has_more": false }),
        ),
        (
            "POST",
            "/v1/webhook_endpoints",
            200,
            json!({ "id": "we_new", "object": "webhook_endpoint", "secret": "whsec_created" }),
        ),
        (
            "DELETE",
            "/v1/webhook_endpoints/*",
            200,
            json!({ "id": "we_old", "object": "webhook_endpoint", "deleted": true }),
        ),
    ]
}

async fn saved(key: &str) -> Value {
    settings::uncached(&[key])
        .await
        .unwrap()
        .get(key)
        .cloned()
        .unwrap_or(Value::Null)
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

fn toast(response: &TestResponse) -> Value {
    response.session("toast").unwrap().clone()
}

#[laravel::test(app = public_app)]
async fn connecting_registers_the_webhook_when_the_site_is_public(app: Application) {
    let mut routes = vec![account()];
    routes.extend(endpoint_routes(json!([
        { "id": "we_stale", "url": "https://8.8.8.8/stripe/webhook" },
        { "id": "we_other", "url": "https://elsewhere.example/hook" },
    ])));
    let http = fake_stripe(routes);

    let connected = app
        .put("/admin/settings/integrations/stripe")
        .json(json!({
            "stripe_publishable_key": "  pk_test_abc  ",
            "stripe_secret_key": "  sk_test_secret1234  ",
        }))
        .acting_as(&owner().await)
        .await;
    assert_eq!(toast(&connected)["text"], "Stripe connected to Acme Studio.");

    assert_eq!(saved("stripe_publishable_key").await, "pk_test_abc");
    assert_eq!(saved("stripe_secret_key").await, "sk_test_secret1234");
    assert_eq!(saved("stripe_webhook_secret").await, "whsec_created");
    assert_eq!(saved("stripe_webhook_endpoint_id").await, "we_new");
    assert_eq!(sent(&http, "DELETE", "/v1/webhook_endpoints/we_stale").len(), 1);
    assert!(sent(&http, "DELETE", "/v1/webhook_endpoints/we_other").is_empty());
    let created = &sent(&http, "POST", "/v1/webhook_endpoints")[0];
    assert_eq!(created["url"], "https://8.8.8.8/stripe/webhook");
    assert_eq!(created["api_version"], stripe::API_VERSION);
    assert_eq!(created["enabled_events[0]"], "checkout.session.completed");
    assert_eq!(created["enabled_events[11]"], "invoice.payment_succeeded");
    http.assert_sent(|request| {
        request.has_header("authorization", "Bearer sk_test_secret1234")
            && request.has_header("stripe-version", stripe::API_VERSION)
    });
}

#[laravel::test]
async fn a_private_site_uses_the_pasted_signing_secret(app: Application) {
    let http = fake_stripe(vec![account()]);
    let owner = owner().await;

    app.put("/admin/settings/integrations/stripe")
        .json(json!({
            "stripe_publishable_key": "pk_test_abc",
            "stripe_secret_key": "sk_test_secret1234",
            "stripe_webhook_secret": "whsec_pasted",
        }))
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert_eq!(saved("stripe_webhook_secret").await, "whsec_pasted");
    assert_eq!(saved("stripe_webhook_endpoint_id").await, "");
    assert!(sent(&http, "POST", "/v1/webhook_endpoints").is_empty());
    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("cards.stripe.webhook_url", stripe::webhook_url())
        .equals("cards.stripe.webhook_automatic", false);
}

#[laravel::test]
async fn the_saved_secret_key_stays_on_the_server_and_is_kept_when_left_blank(app: Application) {
    save(json!({
        "stripe_publishable_key": "pk_live_saved",
        "stripe_secret_key": "sk_live_savedsecret9876",
        "stripe_webhook_secret": "whsec_saved",
    }))
    .await;
    let _http = fake_stripe(vec![account()]);
    let owner = owner().await;

    let page = app.get("/admin/settings/integrations").acting_as(&owner).await;
    page.assert_dont_see("sk_live_savedsecret9876");
    page.assert_inertia().equals(
        "cards.stripe",
        json!({
            "connected": true,
            "live": true,
            "publishable_key": "pk_live_saved",
            "hint": "sk_live_…9876",
            "webhook_automatic": false,
            "webhook_url": stripe::webhook_url(),
        }),
    );

    app.put("/admin/settings/integrations/stripe")
        .json(json!({ "stripe_publishable_key": "pk_live_saved", "stripe_secret_key": "" }))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(saved("stripe_secret_key").await, "sk_live_savedsecret9876");
    assert_eq!(saved("stripe_webhook_secret").await, "whsec_saved");
}

#[laravel::test(app = public_app)]
async fn reconnecting_replaces_the_webhook_it_registered_before(app: Application) {
    save(json!({
        "stripe_publishable_key": "pk_test_saved",
        "stripe_secret_key": "sk_test_saved",
        "stripe_webhook_secret": "whsec_saved",
        "stripe_webhook_endpoint_id": "we_previous",
    }))
    .await;
    let mut routes = vec![account()];
    routes.extend(endpoint_routes(json!([])));
    let http = fake_stripe(routes);
    let owner = owner().await;

    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("cards.stripe.webhook_automatic", true);
    app.put("/admin/settings/integrations/stripe")
        .json(json!({ "stripe_publishable_key": "pk_test_saved" }))
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert_eq!(sent(&http, "DELETE", "/v1/webhook_endpoints/we_previous").len(), 1);
    assert_eq!(saved("stripe_webhook_endpoint_id").await, "we_new");
}

#[laravel::test]
async fn connecting_explains_keys_that_cannot_work(app: Application) {
    let http = fake_stripe(vec![]);
    let owner = owner().await;
    let connect = |publishable: &str, secret: &str, webhook: &str| {
        app.put("/admin/settings/integrations/stripe")
            .json(json!({
                "stripe_publishable_key": publishable,
                "stripe_secret_key": secret,
                "stripe_webhook_secret": webhook,
            }))
            .acting_as(&owner)
    };

    connect("pk_test_abc", "", "")
        .await
        .assert_invalid_messages(&[("stripe_secret_key", "Enter your Stripe secret key.")]);
    connect("pk_test_abc", "sk_live_secret", "")
        .await
        .assert_invalid_messages(&[("stripe_secret_key", "Both keys must be test keys, or both live keys.")]);
    connect("", "pk_test_abc", "secret_abc")
        .await
        .assert_invalid_messages(&[
            ("stripe_publishable_key", "Enter your Stripe publishable key."),
            (
                "stripe_secret_key",
                "The secret key starts with sk_ or rk_, followed by test_ or live_.",
            ),
            ("stripe_webhook_secret", "The signing secret starts with whsec_."),
        ]);
    connect("sk_test_abc", "rk_test_abc", "")
        .await
        .assert_invalid_messages(&[(
            "stripe_publishable_key",
            "The publishable key starts with pk_test_ or pk_live_.",
        )]);
    http.assert_nothing_sent();
}

#[laravel::test]
async fn a_key_stripe_rejects_is_reported_and_nothing_is_saved(app: Application) {
    let _http = fake_stripe(vec![(
        "GET",
        "/v1/account",
        401,
        json!({ "error": { "message": "Invalid API Key provided", "type": "invalid_request_error" } }),
    )]);

    app.put("/admin/settings/integrations/stripe")
        .json(json!({ "stripe_publishable_key": "pk_test_abc", "stripe_secret_key": "sk_test_wrong" }))
        .acting_as(&owner().await)
        .await
        .assert_invalid_messages(&[("stripe_secret_key", "Stripe said: Invalid API Key provided")]);

    assert_eq!(saved("stripe_secret_key").await, Value::Null);
}

#[laravel::test]
async fn only_people_who_edit_settings_can_connect_stripe(app: Application) {
    let http = fake_stripe(vec![account()]);
    let viewer = settings_viewer().await;

    app.put("/admin/settings/integrations/stripe")
        .json(json!({ "stripe_publishable_key": "pk_test_abc", "stripe_secret_key": "sk_test_abc" }))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.delete("/admin/settings/integrations/stripe")
        .acting_as(&viewer)
        .await
        .assert_forbidden();

    assert_eq!(saved("stripe_secret_key").await, Value::Null);
    http.assert_nothing_sent();
}

#[laravel::test]
async fn disconnecting_removes_the_webhook_it_registered(app: Application) {
    save(json!({
        "stripe_publishable_key": "pk_test_saved",
        "stripe_secret_key": "sk_test_saved",
        "stripe_webhook_secret": "whsec_saved",
        "stripe_webhook_endpoint_id": "we_saved",
    }))
    .await;
    let http = fake_stripe(vec![(
        "DELETE",
        "/v1/webhook_endpoints/we_saved",
        200,
        json!({ "id": "we_saved", "deleted": true }),
    )]);

    let disconnected = app
        .delete("/admin/settings/integrations/stripe")
        .acting_as(&owner().await)
        .await;
    assert_eq!(toast(&disconnected)["text"], "Disconnected.");

    assert_eq!(sent(&http, "DELETE", "/v1/webhook_endpoints/we_saved").len(), 1);
    for key in [
        "stripe_publishable_key",
        "stripe_secret_key",
        "stripe_webhook_secret",
        "stripe_webhook_endpoint_id",
    ] {
        assert_eq!(saved(key).await, "");
    }
}

#[laravel::test]
async fn disconnecting_still_works_when_stripe_cannot_remove_the_webhook(app: Application) {
    save(json!({
        "stripe_publishable_key": "pk_test_saved",
        "stripe_secret_key": "sk_test_revoked",
        "stripe_webhook_endpoint_id": "we_saved",
    }))
    .await;
    let _http = fake_stripe(vec![(
        "DELETE",
        "/v1/webhook_endpoints/we_saved",
        401,
        json!({ "error": { "message": "Expired API Key provided" } }),
    )]);

    let disconnected = app
        .delete("/admin/settings/integrations/stripe")
        .acting_as(&owner().await)
        .await;
    assert_eq!(toast(&disconnected)["variant"], "warning");
    assert_eq!(saved("stripe_secret_key").await, "");
}

#[laravel::test]
async fn disconnecting_a_manual_setup_does_not_call_stripe(app: Application) {
    save(json!({
        "stripe_publishable_key": "pk_test_saved",
        "stripe_secret_key": "sk_test_saved",
        "stripe_webhook_secret": "whsec_pasted",
    }))
    .await;
    let http = fake_stripe(vec![]);

    app.delete("/admin/settings/integrations/stripe")
        .acting_as(&owner().await)
        .await
        .assert_redirect();

    http.assert_nothing_sent();
    assert_eq!(saved("stripe_webhook_secret").await, "");
}

fn signed(payload: &str, secret: &str, seconds_ago: i64) -> String {
    let timestamp = laravel::now().timestamp().as_second() - seconds_ago;

    format!(
        "t={timestamp},v1={}",
        image_service::signature(secret.as_bytes(), &format!("{timestamp}.{payload}"))
    )
}

async fn webhook(app: &Application, payload: &str, signature: &str) -> TestResponse {
    app.post("/stripe/webhook")
        .header("content-type", "application/json")
        .header("stripe-signature", signature)
        .body(payload.to_owned())
        .await
}

#[laravel::test]
async fn webhooks_need_a_valid_recent_signature(app: Application) {
    let payload =
        json!({ "id": "evt_1", "type": "product.created", "data": { "object": { "id": "prod_1" } } }).to_string();

    webhook(&app, &payload, &signed(&payload, "whsec_anything", 0))
        .await
        .assert_forbidden();

    save(json!({ "stripe_webhook_secret": "whsec_real" })).await;

    webhook(&app, &payload, &signed(&payload, "whsec_forged", 0))
        .await
        .assert_forbidden();
    webhook(&app, &payload, &signed(&payload, "whsec_real", 301))
        .await
        .assert_forbidden();
    webhook(&app, &payload, "t=1,v0=abc").await.assert_forbidden();
    webhook(&app, &payload, &signed(&payload, "whsec_real", 0))
        .await
        .assert_ok()
        .assert_cookie_missing("laravel_session");
}

#[laravel::test]
async fn webhook_signatures_follow_stripes_scheme(_app: Application) {
    let payload = br#"{"id":"evt_1"}"#;
    let expected = image_service::signature(b"whsec_test", r#"1700000000.{"id":"evt_1"}"#);

    assert!(stripe::verify_signature(
        payload,
        &format!("t=1700000000,v1=bad,v1={expected}"),
        "whsec_test",
        1_700_000_100,
    ));
    assert!(!stripe::verify_signature(
        payload,
        &format!("t=1700000000,v1={expected}"),
        "whsec_test",
        1_700_000_301,
    ));
    assert_eq!(
        stripe::form_pairs(
            &json!({ "line_items": [{ "price_data": { "currency": "cad" }, "quantity": 2 }], "tax": true, "skip": null })
        ),
        vec![
            ("line_items[0][price_data][currency]".to_owned(), "cad".to_owned()),
            ("line_items[0][quantity]".to_owned(), "2".to_owned()),
            ("tax".to_owned(), "true".to_owned()),
        ]
    );
}

#[laravel::test]
async fn malformed_signatures_and_payloads_are_refused(_app: Application) {
    let expected = image_service::signature(b"whsec_test", "1700000000.x");

    assert!(!stripe::verify_signature(
        &[0xff, 0xfe],
        &format!("t=1700000000,v1={expected}"),
        "whsec_test",
        1_700_000_000,
    ));
    assert!(!stripe::verify_signature(
        b"x",
        &format!("v1={expected}"),
        "whsec_test",
        1_700_000_000,
    ));
}

#[laravel::test]
async fn the_account_is_named_by_the_best_label_stripe_has(_app: Application) {
    for (account, expected) in [
        (
            json!({ "id": "acct_1", "settings": { "dashboard": { "display_name": "Acme Dash" } } }),
            "Acme Dash",
        ),
        (
            json!({ "id": "acct_1", "business_profile": { "name": "" }, "email": "owner@acme.test" }),
            "owner@acme.test",
        ),
        (json!({ "id": "acct_1" }), "acct_1"),
    ] {
        let _http = fake_stripe(vec![("GET", "/v1/account", 200, account)]);

        assert_eq!(stripe::account_name("sk_test_123").await.unwrap(), expected);
    }
}

#[laravel::test]
async fn an_unreachable_stripe_is_an_error_without_a_status(_app: Application) {
    let _http = client::fake()
        .with("https://api.stripe.com/*", client::failed_connection())
        .prevent_stray_requests();

    let error = stripe::call("sk_test_123", "GET", "/v1/account", &json!({}))
        .await
        .unwrap_err();

    assert_eq!(error.status, None);
    assert!(!error.message.is_empty());

    let _http = fake_stripe(vec![("GET", "/v1/account", 502, json!({}))]);
    let error = stripe::call("sk_test_123", "GET", "/v1/account", &json!({}))
        .await
        .unwrap_err();

    assert_eq!(error.status, Some(502));
    assert_eq!(error.message, "Stripe answered with status 502.");
}

#[laravel::test]
async fn events_without_the_ids_they_need_are_ignored(_app: Application) {
    let http = fake_stripe(vec![]);

    for event in [
        json!({ "type": "checkout.session.completed", "data": { "object": {} } }),
        json!({ "type": "checkout.session.async_payment_succeeded", "data": { "object": {} } }),
        json!({ "type": "checkout.session.expired", "data": { "object": {} } }),
        json!({ "type": "charge.refunded", "data": { "object": { "amount_refunded": 500 } } }),
    ] {
        stripe::handle_event(&event).await.unwrap();
    }

    http.assert_nothing_sent();
}

#[laravel::test]
async fn overlong_stripe_keys_are_refused(app: Application) {
    let http = fake_stripe(vec![]);
    let long = format!("pk_test_{}", "a".repeat(250));

    app.put("/admin/settings/integrations/stripe")
        .json(json!({
            "stripe_publishable_key": long,
            "stripe_secret_key": format!("sk_test_{}", "a".repeat(250)),
            "stripe_webhook_secret": format!("whsec_{}", "a".repeat(250)),
        }))
        .acting_as(&owner().await)
        .await
        .assert_invalid_messages(&[
            ("stripe_publishable_key", "The key is too long."),
            ("stripe_secret_key", "The key is too long."),
            ("stripe_webhook_secret", "The key is too long."),
        ]);
    http.assert_nothing_sent();
}

#[laravel::test(app = public_app)]
async fn a_webhook_stripe_refuses_to_register_is_reported_and_nothing_is_saved(app: Application) {
    let _http = fake_stripe(vec![
        account(),
        (
            "GET",
            "/v1/webhook_endpoints",
            200,
            json!({ "object": "list", "data": [], "has_more": false }),
        ),
        (
            "POST",
            "/v1/webhook_endpoints",
            400,
            json!({ "error": { "message": "Too many endpoints", "type": "invalid_request_error" } }),
        ),
    ]);

    app.put("/admin/settings/integrations/stripe")
        .json(json!({ "stripe_publishable_key": "pk_test_abc", "stripe_secret_key": "sk_test_secret1234" }))
        .acting_as(&owner().await)
        .await
        .assert_invalid_messages(&[("stripe_secret_key", "Stripe said: Too many endpoints")]);

    assert_eq!(saved("stripe_secret_key").await, Value::Null);
}

#[laravel::test]
async fn stripe_counts_as_connected_only_with_all_three_keys(_app: Application) {
    let keys = [
        ("stripe_publishable_key", "pk_test_abc"),
        ("stripe_secret_key", "sk_test_abc"),
        ("stripe_webhook_secret", "whsec_abc"),
    ];

    for missing in 0..keys.len() {
        settings::set(
            keys.iter()
                .enumerate()
                .map(|(index, (key, value))| ((*key).to_owned(), json!(if index == missing { "" } else { value }))),
        )
        .await
        .unwrap();

        assert!(!stripe::configured(&SiteSettings::current().await.unwrap()));
    }

    settings::set(keys.map(|(key, value)| (key.to_owned(), json!(value))))
        .await
        .unwrap();
    assert!(stripe::configured(&SiteSettings::current().await.unwrap()));
}

#[laravel::test]
async fn a_webhook_endpoint_stripe_no_longer_has_counts_as_removed(_app: Application) {
    for (status, removed) in [(200, true), (400, true), (404, true), (401, false), (500, false)] {
        let _http = fake_stripe(vec![(
            "DELETE",
            "/v1/webhook_endpoints/we_old",
            status,
            json!({ "error": { "message": "No such webhook endpoint" } }),
        )]);

        assert_eq!(
            stripe::delete_webhook_endpoint("sk_test_abc", "we_old").await.is_ok(),
            removed,
            "status {status}"
        );
    }
}

#[laravel::test]
async fn stripe_pages_follow_the_site_language_when_stripe_supports_it(_app: Application) {
    for (locale, expected) in [
        ("fr", "fr"),
        ("fr-CA", "fr-CA"),
        ("no", "nb"),
        ("uk", "auto"),
        ("ar", "auto"),
    ] {
        let language = localization::with_locale(locale, async { stripe::page_language() }).await;
        assert_eq!(language, expected, "{locale}");
    }
}
