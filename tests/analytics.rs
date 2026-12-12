use std::process::Command;

use app::models::{Booking, BookingStatus, Order, OrderStatus, Role, Setting, User};
use app::services::google_analytics::{self, Analytics, Credentials, DATA_BASE, TOKEN_URL};
use app::services::site_activity::Window;
use app::services::{admin_shell, settings};
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use rsa::pkcs1v15::{Signature, VerifyingKey};
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::sha2::Sha256;
use rsa::signature::Verifier as _;
use serde_json::{Value, json};

const PROPERTY: &str = "123456789";
const EMAIL: &str = "reports@example-project.iam.gserviceaccount.com";

async fn staff(preset: &str) -> User {
    let role = Role::preset(preset).await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn private_key() -> String {
    let output = Command::new("openssl")
        .args(["genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048"])
        .output()
        .unwrap();
    assert!(output.status.success());

    String::from_utf8(output.stdout).unwrap()
}

fn key_file(private_key: &str) -> String {
    json!({ "type": "service_account", "client_email": EMAIL, "private_key": private_key }).to_string()
}

async fn connect_reports() {
    settings::update([
        ("google_analytics_id".to_owned(), json!("G-TEST123")),
        ("google_analytics_property_id".to_owned(), json!(PROPERTY)),
        (
            "google_analytics_credentials".to_owned(),
            json!(key_file(&private_key())),
        ),
    ])
    .await
    .unwrap();
}

fn report_url() -> String {
    format!("{DATA_BASE}/properties/{PROPERTY}:runReport")
}

fn row(dimensions: &[&str], metrics: &[&str]) -> Value {
    json!({
        "dimensionValues": dimensions.iter().map(|value| json!({ "value": value })).collect::<Vec<_>>(),
        "metricValues": metrics.iter().map(|value| json!({ "value": value })).collect::<Vec<_>>(),
    })
}

fn google() -> HttpFake {
    client::fake()
        .with(TOKEN_URL, |_: &Request| {
            client::response().json(json!({ "access_token": "token-1", "expires_in": 3599 }))
        })
        .with(&report_url(), |request: &Request| {
            let payload: Value = serde_json::from_slice(request.body()).unwrap();
            let dimensions: Vec<&str> = payload["dimensions"]
                .as_array()
                .map(|list| list.iter().filter_map(|item| item["name"].as_str()).collect())
                .unwrap_or_default();
            let rows = match dimensions.as_slice() {
                [] => vec![row(&[], &["120", "80", "150", "420"])],
                ["date"] => vec![row(&["20261202"], &["7"]), row(&["bad"], &["9"])],
                ["country"] => vec![row(&["Canada"], &["60"]), row(&["Romania"], &["12"])],
                _ => vec![row(&["/about", ""], &["33"]), row(&["/", "Home"], &["90"])],
            };

            client::response().json(json!({ "rows": rows }))
        })
        .prevent_stray_requests()
}

async fn analytics_props(response: &TestResponse) -> Value {
    let page = response.assert_inertia();
    page.component("Analytics");
    let loaded = page.load_deferred_props().await;
    let mut props = page.page().props.clone();
    props.extend(loaded.page().props.clone());

    Value::Object(props)
}

#[test]
fn the_service_account_token_is_signed_with_rs256() {
    assert_eq!(google_analytics::base64_url(b""), "");
    assert_eq!(google_analytics::base64_url(b"f"), "Zg");
    assert_eq!(google_analytics::base64_url(b"fo"), "Zm8");
    assert_eq!(google_analytics::base64_url(b"foo"), "Zm9v");
    assert_eq!(google_analytics::base64_url(&[251, 255]), "-_8");

    let pem = private_key();
    let credentials = Credentials {
        client_email: EMAIL.to_owned(),
        private_key: pem.clone(),
    };
    let assertion = google_analytics::signed_assertion(&credentials, 1_700_000_000).unwrap();
    let parts: Vec<&str> = assertion.split('.').collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(
        parts[0],
        google_analytics::base64_url(br#"{"alg":"RS256","typ":"JWT"}"#)
    );

    let private = rsa::PrivateKey::from_pkcs8_pem(&pem).unwrap();
    let verifying = VerifyingKey::<Sha256>::new(private.to_public_key());
    let signature = decode(parts[2]);
    verifying
        .verify(
            format!("{}.{}", parts[0], parts[1]).as_bytes(),
            &Signature::try_from(signature.as_slice()).unwrap(),
        )
        .unwrap();

    let claims: Value = serde_json::from_slice(&decode(parts[1])).unwrap();
    assert_eq!(claims["iss"], EMAIL);
    assert_eq!(claims["aud"], TOKEN_URL);
    assert_eq!(claims["exp"], 1_700_003_600);

    let broken = Credentials {
        client_email: EMAIL.to_owned(),
        private_key: "not a key".to_owned(),
    };
    assert!(google_analytics::signed_assertion(&broken, 0).is_err());
}

fn decode(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let values: Vec<u32> = text
        .bytes()
        .map(|byte| u32::try_from(ALPHABET.iter().position(|candidate| *candidate == byte).unwrap()).unwrap())
        .collect();

    values
        .chunks(4)
        .flat_map(|chunk| {
            let triple = chunk
                .iter()
                .enumerate()
                .fold(0_u32, |triple, (index, value)| triple | (value << (18 - 6 * index)));

            (0..chunk.len() - 1).map(move |index| u8::try_from((triple >> (16 - 8 * index)) & 255).unwrap())
        })
        .collect()
}

#[laravel::test]
async fn site_activity_shows_without_google_for_the_areas_staff_can_see(app: Application) {
    settings::set([("currency".to_owned(), json!("USD"))]).await.unwrap();
    app.travel_to("2026-10-01T12:00:00Z".parse::<Timestamp>().unwrap());
    create!(Order::factory() {
        reference: "OLD00001",
        status: OrderStatus::Paid,
        currency: "USD",
        total_amount: 9900,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await
    .unwrap();
    app.travel_to("2026-12-09T12:00:00Z".parse::<Timestamp>().unwrap());
    create!(Order::factory() {
        reference: "PAID0001",
        status: OrderStatus::Paid,
        currency: "USD",
        total_amount: 2500,
        refunded_amount: 500,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await
    .unwrap();
    app.travel_to("2026-12-10T12:00:00Z".parse::<Timestamp>().unwrap());

    let owner = staff("owner").await;
    let props = analytics_props(&app.get("/admin/analytics").acting_as(&owner).await).await;
    assert_eq!(props["google"], false);
    assert_eq!(props["can_connect"], true);
    assert!(props.get("totals").is_none());
    let activity = &props["activity"];
    assert_eq!(activity["orders"]["total"], 1);
    assert_eq!(activity["orders"]["revenue"], "$20.00");
    assert_eq!(activity["orders"]["series"].as_array().unwrap().len(), 31);
    assert_eq!(
        activity["orders"]["series"][29],
        json!({ "date": "2026-12-09", "value": 20.0 })
    );
    assert!(
        admin_shell::navigation(&owner, None)
            .await
            .unwrap()
            .to_string()
            .contains("/admin/analytics")
    );

    let editor = staff("editor").await;
    let props = analytics_props(&app.get("/admin/analytics").acting_as(&editor).await).await;
    assert_eq!(props["can_connect"], false);
    assert_eq!(props["activity"], json!({}));
}

#[laravel::test]
async fn reports_are_read_with_a_service_account_token_and_cached(app: Application) {
    connect_reports().await;
    let editor = staff("editor").await;
    let http = google();

    let response = app
        .get("/admin/analytics?start=2026-12-01&end=2026-12-03")
        .acting_as(&editor)
        .await;
    let props = analytics_props(&response).await;

    assert_eq!(props["period"], json!({ "start": "2026-12-01", "end": "2026-12-03" }));
    assert_eq!(
        props["totals"],
        json!({ "active_users": 120, "new_users": 80, "sessions": 150, "page_views": 420 })
    );
    assert_eq!(
        props["timeseries"],
        json!([
            { "date": "2026-12-01", "users": 0 },
            { "date": "2026-12-02", "users": 7 },
            { "date": "2026-12-03", "users": 0 },
        ])
    );
    assert_eq!(props["countries"][0], json!({ "country": "Canada", "users": 60 }));
    assert_eq!(
        props["pages"][0],
        json!({ "path": "/about", "title": "/about", "views": 33 })
    );
    assert_eq!(props["pages"][1]["title"], "Home");

    let reports = || {
        http.sent()
            .iter()
            .filter(|sent| sent.url().ends_with(":runReport"))
            .count()
    };
    assert_eq!(reports(), 4);
    assert!(
        http.sent()
            .iter()
            .any(|sent| { sent.url() == report_url() && sent.header("authorization") == Some("Bearer token-1") })
    );
    let tokens = || http.sent().iter().filter(|sent| sent.url() == TOKEN_URL).count();
    let first_tokens = tokens();
    assert!((1..=4).contains(&first_tokens));

    analytics_props(
        &app.get("/admin/analytics?start=2026-12-01&end=2026-12-03")
            .acting_as(&editor)
            .await,
    )
    .await;
    assert_eq!(reports(), 4);
    assert_eq!(tokens(), first_tokens);
}

#[laravel::test]
async fn a_refused_report_shows_as_unavailable(app: Application) {
    connect_reports().await;
    let editor = staff("editor").await;
    let _http = client::fake()
        .with(TOKEN_URL, |_: &Request| {
            client::response().status(400).json(json!({ "error": "invalid_grant" }))
        })
        .prevent_stray_requests();

    let props = analytics_props(&app.get("/admin/analytics").acting_as(&editor).await).await;

    assert_eq!(props["totals"], Value::Null);
    assert_eq!(props["pages"], Value::Null);
}

#[laravel::test]
async fn the_integration_checks_ids_keeps_the_key_file_and_disconnects(app: Application) {
    let owner = staff("owner").await;

    app.put("/admin/settings/integrations/google-analytics")
        .json(json!({ "google_analytics_id": "UA-1", "google_analytics_property_id": "abc", "google_analytics_credentials": "{}" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            (
                "google_analytics_id",
                "Enter a valid Google Analytics measurement ID, like G-XXXXXXXXXX.",
            ),
            (
                "google_analytics_property_id",
                "Enter the numeric GA4 property ID, like 123456789.",
            ),
            (
                "google_analytics_credentials",
                "Paste the full service account JSON key file.",
            ),
        ]);

    app.put("/admin/settings/integrations/google-analytics")
        .json(json!({ "google_analytics_id": "G-ABC123", "google_analytics_property_id": PROPERTY }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[(
            "google_analytics_credentials",
            "Add the service account JSON to enable analytics reports.",
        )]);

    app.put("/admin/settings/integrations/google-analytics")
        .json(json!({ "google_analytics_id": "G-ABC123", "google_analytics_property_id": PROPERTY, "google_analytics_credentials": key_file("-----BEGIN PRIVATE KEY-----") }))
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.put("/admin/settings/integrations/google-analytics")
        .json(json!({ "google_analytics_id": "G-ABC123", "google_analytics_property_id": PROPERTY, "google_analytics_credentials": "" }))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let stored = Setting::query()
        .filter(Setting::key.eq("google_analytics_credentials"))
        .first()
        .await
        .unwrap()
        .and_then(|setting| setting.value)
        .unwrap();
    assert!(!stored.to_string().contains(EMAIL));
    assert!(
        settings::uncached(&["google_analytics_credentials"]).await.unwrap()["google_analytics_credentials"]
            .as_str()
            .unwrap()
            .contains(EMAIL)
    );

    let page = app.get("/admin/settings/integrations").acting_as(&owner).await;
    let props = serde_json::to_value(&page.assert_inertia().page().props).unwrap();
    assert_eq!(
        props["cards"]["google_analytics"],
        json!({ "connected": true, "measurement_id": "G-ABC123", "property_id": PROPERTY, "hint": EMAIL })
    );

    app.put("/admin/settings/integrations/google-analytics")
        .json(json!({ "google_analytics_id": "G-ABC123", "google_analytics_property_id": "" }))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(
        settings::uncached(&["google_analytics_credentials"]).await.unwrap()["google_analytics_credentials"],
        ""
    );

    app.delete("/admin/settings/integrations/google-analytics")
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(
        settings::uncached(&["google_analytics_id"]).await.unwrap()["google_analytics_id"],
        ""
    );
}

fn connected_through_the_environment() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_ANALYTICS_PROPERTY_ID", PROPERTY)
        .with_env("GOOGLE_ANALYTICS_CREDENTIALS", r#"{"type":"service_account"}"#)
        .create()
}

#[laravel::test(app = connected_through_the_environment)]
async fn reports_can_be_connected_through_the_environment(app: Application) {
    let editor = staff("editor").await;

    app.get("/admin/analytics").acting_as(&editor).await.assert_ok();
    let navigation = admin_shell::navigation(&editor, None).await.unwrap();
    assert!(navigation.to_string().contains("/admin/analytics"));
}

#[laravel::test]
async fn the_default_period_ends_on_the_viewers_local_day(app: Application) {
    connect_reports().await;
    let editor = staff("editor").await;
    let _http = google();
    app.travel_to("2026-12-11T02:00:00Z".parse::<Timestamp>().unwrap());

    let toronto = app
        .get("/admin/analytics")
        .acting_as(&editor)
        .cookie("admin_timezone", "America/Toronto")
        .await;
    assert_eq!(
        toronto.assert_inertia().page().props["period"],
        json!({ "start": "2026-11-10", "end": "2026-12-10" })
    );

    let utc = app.get("/admin/analytics").acting_as(&editor).await;
    assert_eq!(
        utc.assert_inertia().page().props["period"],
        json!({ "start": "2026-11-11", "end": "2026-12-11" })
    );
}

fn analytics_for(credentials: &str) -> Analytics {
    Analytics::new(PROPERTY.to_owned(), credentials.to_owned())
}

#[laravel::test]
async fn the_google_analytics_test_reads_a_report_with_the_typed_key(app: Application) {
    let owner = staff("owner").await;
    let _http = google();

    let response = app
        .post("/admin/settings/integrations/google-analytics/test")
        .json(json!({
            "google_analytics_id": "G-ABC123",
            "google_analytics_property_id": PROPERTY,
            "google_analytics_credentials": key_file(&private_key()),
        }))
        .acting_as(&owner)
        .await;

    assert_eq!(
        response.session("toast").unwrap()["text"],
        "Google Analytics answered for property 123456789."
    );
}

#[laravel::test]
async fn google_analytics_failures_say_which_step_went_wrong(_: Application) {
    let today = laravel::now().date();
    assert_eq!(
        analytics_for("{}").totals(today, today).await.unwrap_err(),
        "The Google Analytics service account credentials are incomplete."
    );

    let analytics = analytics_for(&key_file(&private_key()));
    let _refused = client::fake()
        .with(TOKEN_URL, client::response().status(401))
        .prevent_stray_requests();
    let refused = analytics.totals(today, today).await.unwrap_err();
    assert!(refused.contains("401"), "{refused}");

    let _tokenless = client::fake()
        .with(TOKEN_URL, client::response().json(json!({ "expires_in": 3599 })))
        .prevent_stray_requests();
    assert_eq!(
        analytics.totals(today, today).await.unwrap_err(),
        "Google sent no access token."
    );

    let _unreachable = client::fake()
        .with(TOKEN_URL, client::response().json(json!({ "access_token": "token-1" })))
        .with(&report_url(), client::failed_connection())
        .prevent_stray_requests();
    assert!(!analytics.totals(today, today).await.unwrap_err().is_empty());

    let _garbled = client::fake()
        .with(&report_url(), client::response().body("<html>"))
        .prevent_stray_requests();
    assert!(!analytics.totals(today, today).await.unwrap_err().is_empty());

    let _failing = client::fake()
        .with(&report_url(), client::response().status(500))
        .prevent_stray_requests();
    let failing = analytics.totals(today, today).await.unwrap_err();
    assert!(failing.contains("500"), "{failing}");
}

#[laravel::test]
async fn the_daily_series_stops_at_the_last_representable_day(_: Application) {
    let _http = google();
    let last = laravel::time::civil::Date::MAX;

    let series = analytics_for(&key_file(&private_key()))
        .users_over_time(last, last)
        .await
        .unwrap();

    assert_eq!(series.len(), 1);
    assert_eq!(series[0].date, last.to_string());
}

#[laravel::test]
async fn site_activity_counts_bookings_by_service_and_new_members(app: Application) {
    app.travel_to("2026-12-10T12:00:00Z".parse::<Timestamp>().unwrap());
    Booking::factory().create().await.unwrap();
    Booking::factory().create().await.unwrap();
    Booking::factory()
        .state(|booking, _| booking.service_name("Massage").status(BookingStatus::Cancelled))
        .create()
        .await
        .unwrap();
    Booking::factory().pending_payment().create().await.unwrap();
    staff("member").await;

    let owner = staff("owner").await;
    let activity = analytics_props(&app.get("/admin/analytics").acting_as(&owner).await).await["activity"].clone();

    assert_eq!(activity["bookings"]["total"], 3);
    assert_eq!(activity["bookings"]["cancelled"], 1);
    assert_eq!(
        activity["bookings"]["by_service"],
        json!([{ "name": "Coaching session", "count": 2 }, { "name": "Massage", "count": 1 }])
    );
    assert_eq!(
        activity["bookings"]["series"][30],
        json!({ "date": "2026-12-10", "value": 3 })
    );
    assert_eq!(activity["members"]["total"], 1);
    assert_eq!(
        activity["members"]["series"][30],
        json!({ "date": "2026-12-10", "value": 1 })
    );
}

#[test]
fn activity_series_ignore_moments_outside_the_window() {
    let window = Window::new(
        "2026-12-01".parse().unwrap(),
        "2026-12-02".parse().unwrap(),
        TimeZone::UTC,
    );
    let moments = [
        ("2026-11-30T12:00:00Z".parse::<Timestamp>().unwrap(), 5_u64),
        ("2026-12-02T08:00:00Z".parse::<Timestamp>().unwrap(), 1_u64),
    ];

    assert_eq!(
        window.series(moments),
        vec![
            json!({ "date": "2026-12-01", "value": 0 }),
            json!({ "date": "2026-12-02", "value": 1 }),
        ]
    );
}
