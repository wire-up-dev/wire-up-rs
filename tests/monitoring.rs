use app::models::{Role, User};
use app::services::error_reports::CapturedError;
use app::services::sentry::{self, Dsn};
use app::services::settings;
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

const DSN: &str = "https://public123@o42.ingest.sentry.io/4507";
const ENVELOPE: &str = "https://o42.ingest.sentry.io/api/4507/envelope/";

async fn developer() -> User {
    let role = Role::preset("developer").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn sentry_fake(status: u16) -> HttpFake {
    client::fake()
        .with("https://o42.ingest.sentry.io/*", move |_: &Request| {
            client::response().status(status).json(json!({ "id": "accepted" }))
        })
        .prevent_stray_requests()
}

fn envelopes(http: &HttpFake) -> Vec<(String, Vec<Value>)> {
    http.sent()
        .iter()
        .filter(|request| request.url() == ENVELOPE)
        .map(|request| {
            let body = String::from_utf8_lossy(request.body()).into_owned();
            let lines = body.lines().map(|line| serde_json::from_str(line).unwrap()).collect();

            (request.header("x-sentry-auth").unwrap_or_default().to_owned(), lines)
        })
        .collect()
}

#[test]
fn a_dsn_turns_into_the_envelope_address() {
    let dsn = Dsn::parse(DSN).unwrap();
    assert_eq!(dsn.public_key, "public123");
    assert_eq!(dsn.envelope_url, ENVELOPE);
    assert_eq!(dsn.hint(), "https://…@o42.ingest.sentry.io/4507");

    let hosted = Dsn::parse("http://key:secret@sentry.example.com:9000/tools/sentry/12/").unwrap();
    assert_eq!(
        hosted.envelope_url,
        "http://sentry.example.com:9000/tools/sentry/api/12/envelope/"
    );

    for invalid in [
        "",
        "not a dsn",
        "ftp://key@host/1",
        "https://host/1",
        "https://key@host/",
        "https://key@host",
    ] {
        assert!(Dsn::parse(invalid).is_none(), "{invalid} should be refused");
    }
}

#[laravel::test]
async fn developers_save_a_dsn_and_sample_rate_and_blank_keeps_the_dsn(app: Application) {
    let developer = developer().await;

    app.put("/admin/settings/monitoring/sentry")
        .acting_as(&developer)
        .form([("sentry_dsn", "nonsense"), ("sentry_traces_sample_rate", "2")])
        .await
        .assert_invalid_messages(&[(
            "sentry_dsn",
            "Enter a valid Sentry DSN, like https://…@o0.ingest.sentry.io/0",
        )]);
    app.put("/admin/settings/monitoring/sentry")
        .acting_as(&developer)
        .form([("sentry_dsn", DSN), ("sentry_traces_sample_rate", "2")])
        .await
        .assert_invalid_messages(&[("sentry_traces_sample_rate", "Enter a number from 0 to 1.")]);

    app.put("/admin/settings/monitoring/sentry")
        .acting_as(&developer)
        .form([("sentry_dsn", DSN), ("sentry_traces_sample_rate", "0.25")])
        .await
        .assert_redirect();
    app.put("/admin/settings/monitoring/sentry")
        .acting_as(&developer)
        .json(json!({ "sentry_dsn": "", "sentry_traces_sample_rate": 0.5 }))
        .await
        .assert_redirect();

    let page = app.get("/admin/settings/monitoring").acting_as(&developer).await;
    let screen = page.assert_inertia();
    screen.component("Settings/Monitoring");
    let sentry = serde_json::to_value(&screen.page().props).unwrap()["sentry"].clone();
    assert_eq!(sentry["hint"], "https://…@o42.ingest.sentry.io/4507");
    assert_eq!(sentry["traces_sample_rate"], "0.5");

    app.delete("/admin/settings/monitoring/sentry")
        .acting_as(&developer)
        .await
        .assert_redirect();
    assert_eq!(settings::get("sentry_dsn").await.unwrap(), Some(json!("")));
}

#[laravel::test]
async fn the_test_event_reaches_sentry_or_explains_why_not(app: Application) {
    let developer = developer().await;

    let unsaved = app
        .post("/admin/settings/monitoring/sentry/test")
        .acting_as(&developer)
        .await;
    assert_eq!(unsaved.session("toast").unwrap()["text"], "Save a Sentry DSN first.");

    settings::update([("sentry_dsn".to_owned(), json!(DSN))]).await.unwrap();
    let http = sentry_fake(200);
    let sent = app
        .post("/admin/settings/monitoring/sentry/test")
        .acting_as(&developer)
        .await;
    let toast = sent.session("toast").unwrap();
    assert_eq!(toast["variant"], "success");
    assert!(
        toast["text"]
            .as_str()
            .unwrap()
            .starts_with("Test event sent to Sentry with the ID ")
    );

    let envelopes = envelopes(&http);
    assert_eq!(envelopes.len(), 1);
    let (auth, lines) = &envelopes[0];
    assert!(auth.contains("sentry_key=public123"));
    assert_eq!(lines[1]["type"], "event");
    assert_eq!(lines[2]["exception"]["values"][0]["type"], "TestEvent");

    let _rejecting = sentry_fake(403);
    let refused = app
        .post("/admin/settings/monitoring/sentry/test")
        .acting_as(&developer)
        .await;
    assert_eq!(
        refused.session("toast").unwrap()["text"],
        "Sentry didn’t take the test event. Check the DSN and try again."
    );
}

#[laravel::test]
async fn reported_errors_go_to_sentry_with_their_location(_app: Application) {
    settings::update([("sentry_dsn".to_owned(), json!(DSN))]).await.unwrap();
    let http = sentry_fake(200);

    sentry::report(&CapturedError {
        r#type: "QueryError".to_owned(),
        message: "no such table: widgets".to_owned(),
        file: "src/services/widgets.rs".to_owned(),
        line: 12,
        address: Some("GET https://site.test/widgets".to_owned()),
        user_id: Some(7),
        trace: vec!["app::widgets::load".to_owned()],
    })
    .await;

    let envelopes = envelopes(&http);
    let event = &envelopes[0].1[2];
    assert_eq!(event["exception"]["values"][0]["value"], "no such table: widgets");
    let frames = event["exception"]["values"][0]["stacktrace"]["frames"]
        .as_array()
        .unwrap();
    assert_eq!(frames.last().unwrap()["filename"], "src/services/widgets.rs");
    assert_eq!(event["user"]["id"], "7");
}

#[laravel::test]
async fn sampled_requests_are_sent_as_transactions_under_their_route(app: Application) {
    settings::update([
        ("sentry_dsn".to_owned(), json!(DSN)),
        ("sentry_traces_sample_rate".to_owned(), json!(1.0)),
    ])
    .await
    .unwrap();
    let http = sentry_fake(200);

    app.get("/robots.txt").await.assert_ok();
    for _ in 0..100 {
        if !envelopes(&http).is_empty() {
            break;
        }
        laravel::task::sleep(std::time::Duration::from_millis(20)).await;
    }

    let sent = envelopes(&http);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1[1]["type"], "transaction");
    assert_eq!(sent[0].1[2]["transaction"], "GET /robots.txt");

    app.get("/booking/manage/not-a-token").await;
    for _ in 0..100 {
        if envelopes(&http).len() > 1 {
            break;
        }
        laravel::task::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(envelopes(&http)[1].1[2]["transaction"], "GET /booking/manage/{token}");
}

fn broken_widget() -> CapturedError {
    CapturedError {
        r#type: "QueryError".to_owned(),
        message: "no such table: widgets".to_owned(),
        file: "src/services/widgets.rs".to_owned(),
        line: 12,
        address: None,
        user_id: None,
        trace: Vec::new(),
    }
}

#[laravel::test]
async fn an_unreachable_sentry_is_logged_instead_of_failing_the_report(_app: Application) {
    settings::update([("sentry_dsn".to_owned(), json!(DSN))]).await.unwrap();
    let logs = support::capture_logs();
    let _http = client::fake()
        .with("https://o42.ingest.sentry.io/*", client::failed_connection())
        .prevent_stray_requests();

    sentry::report(&broken_widget()).await;

    let warnings = logs.lines_containing("Sentry did not take an error event");
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("reason="), "{}", warnings[0]);
}

#[laravel::test]
async fn a_sample_rate_saved_as_text_is_shown_trimmed(_app: Application) {
    settings::update([("sentry_traces_sample_rate".to_owned(), json!(" 0.3 "))])
        .await
        .unwrap();
    let settings = app::services::site_settings::SiteSettings::current().await.unwrap();

    assert_eq!(sentry::traces_sample_rate_text(&settings), "0.3");
}

#[laravel::test]
async fn a_blank_or_missing_sample_rate_is_saved_empty(app: Application) {
    let developer = developer().await;
    settings::update([("sentry_traces_sample_rate".to_owned(), json!(0.4))])
        .await
        .unwrap();

    app.put("/admin/settings/monitoring/sentry")
        .acting_as(&developer)
        .json(json!({ "sentry_dsn": DSN, "sentry_traces_sample_rate": null }))
        .await
        .assert_redirect();
    assert_eq!(
        settings::get("sentry_traces_sample_rate").await.unwrap(),
        Some(json!(""))
    );

    app.put("/admin/settings/monitoring/sentry")
        .acting_as(&developer)
        .json(json!({ "sentry_traces_sample_rate": " " }))
        .await
        .assert_redirect();
    assert_eq!(
        settings::get("sentry_traces_sample_rate").await.unwrap(),
        Some(json!(""))
    );
}

#[laravel::test]
async fn sentry_tests_share_the_integration_test_limit(app: Application) {
    let developer = developer().await;
    settings::update([("sentry_dsn".to_owned(), json!(DSN))]).await.unwrap();
    let http = sentry_fake(200);

    for _ in 0..5 {
        let sent = app
            .post("/admin/settings/monitoring/sentry/test")
            .acting_as(&developer)
            .await;
        assert_eq!(sent.session("toast").unwrap()["variant"], "success");
    }
    let limited = app
        .post("/admin/settings/monitoring/sentry/test")
        .acting_as(&developer)
        .await;

    assert_eq!(limited.session("toast").unwrap()["variant"], "warning");
    assert_eq!(envelopes(&http).len(), 5);
}

fn sentry_from_env() -> Application {
    app::testing::configure().with_env("SENTRY_DSN", DSN).create()
}

#[laravel::test(app = sentry_from_env)]
async fn a_dsn_from_the_environment_is_shown_until_one_is_saved(app: Application) {
    let http = sentry_fake(200);
    let developer = developer().await;
    let sentry = |page: &laravel::testing::TestResponse| {
        serde_json::to_value(&page.assert_inertia().page().props).unwrap()["sentry"].clone()
    };

    let from_env = sentry(&app.get("/admin/settings/monitoring").acting_as(&developer).await);
    assert_eq!(from_env["env_hint"], "https://…@o42.ingest.sentry.io/4507");
    assert_eq!(from_env["hint"], Value::Null);

    settings::update([("sentry_dsn".to_owned(), json!("https://other@o7.ingest.sentry.io/1"))])
        .await
        .unwrap();
    let saved = sentry(&app.get("/admin/settings/monitoring").acting_as(&developer).await);
    assert_eq!(saved["env_hint"], Value::Null);
    assert_eq!(saved["hint"], "https://…@o7.ingest.sentry.io/1");
    assert!(http.sent().is_empty());
}

#[laravel::test]
async fn a_transaction_sentry_refuses_is_logged(app: Application) {
    settings::update([
        ("sentry_dsn".to_owned(), json!(DSN)),
        ("sentry_traces_sample_rate".to_owned(), json!(1.0)),
    ])
    .await
    .unwrap();
    let logs = support::capture_logs();
    let _http = sentry_fake(500);

    app.get("/robots.txt").await.assert_ok();
    for _ in 0..100 {
        if !logs.lines_containing("Sentry did not take a transaction").is_empty() {
            break;
        }
        laravel::task::sleep(std::time::Duration::from_millis(20)).await;
    }

    assert_eq!(logs.lines_containing("Sentry did not take a transaction").len(), 1);
}
