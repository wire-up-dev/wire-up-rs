use app::models::{ErrorLog, Role, Setting, User};
use app::services::error_reports::{self, CapturedError, ErrorReportEmail};
use app::services::settings;
use laravel::http::client;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

const SLACK: &str = "https://93.184.216.34/services/T/B/x";

async fn developer() -> User {
    let role = Role::preset("developer").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn save(values: Value) {
    settings::set(
        values
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<Vec<_>>(),
    )
    .await
    .unwrap();
}

fn captured(r#type: &str, line: u32) -> CapturedError {
    CapturedError {
        r#type: r#type.to_owned(),
        message: "Something broke".to_owned(),
        file: "src/http/handlers/pages.rs".to_owned(),
        line,
        address: Some("GET https://example.test/about".to_owned()),
        user_id: Some(7),
        trace: vec!["Caused by: disk full".to_owned()],
    }
}

fn toast(response: &TestResponse) -> Value {
    response.session("toast").unwrap().clone()
}

async fn reload(error: &ErrorLog) -> ErrorLog {
    ErrorLog::find(error.id).await.unwrap().unwrap()
}

#[laravel::test]
async fn errors_are_captured_with_their_type_place_and_causes(_: Application) {
    error_reports::remember_address("POST", "https://example.test/forms/3?draft=1");
    let line = line!() + 1;
    let error = laravel::Error::msg("Disk is full");
    let report = error_reports::capture(&error);

    assert_eq!(report.r#type, "laravel::error::Message");
    assert_eq!(report.message, "Disk is full");
    assert_eq!((report.file.as_str(), report.line), ("tests/error_reports.rs", line));
    assert_eq!(report.address.as_deref(), Some("POST https://example.test/forms/3"));

    let panic = error_reports::capture(&laravel::Error::msg(
        "panic at src/services/seo.rs:12:5: index out of bounds",
    ));
    assert_eq!(
        (
            panic.r#type.as_str(),
            panic.message.as_str(),
            panic.file.as_str(),
            panic.line
        ),
        ("panic", "index out of bounds", "src/services/seo.rs", 12)
    );
}

#[laravel::test]
async fn reported_failures_land_in_the_error_log(_: Application) {
    laravel::report(laravel::Error::msg("The cache went away"));

    let mut recorded = None;
    for _ in 0..50 {
        recorded = ErrorLog::query().first().await.unwrap();
        if recorded.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let recorded = recorded.expect("the reported error was recorded");
    assert_eq!(recorded.message, "The cache went away");
    assert_eq!(recorded.file, "tests/error_reports.rs");
    assert_eq!(recorded.context.0["version"], env!("CARGO_PKG_VERSION"));
}

#[laravel::test]
async fn recurring_errors_are_counted_reopened_and_mailed_at_most_hourly(_: Application) {
    let mail = mail::fake();
    save(json!({ "error_report_email": "dev@example.com" })).await;

    let first = error_reports::record(captured("app::Broken", 10)).await.unwrap();
    assert_eq!((first.occurrences, first.user_id), (1, Some(7)));
    mail.assert_sent_where::<ErrorReportEmail>(|email| {
        email.to().iter().map(|address| address.email()).collect::<Vec<_>>() == ["dev@example.com"]
            && email.subject().starts_with("Error on ")
            && email.subject().ends_with(": Broken")
            && email.html().is_some_and(|html| {
                html.contains("src/http/handlers/pages.rs:10")
                    && html.contains("GET https://example.test/about")
                    && html.contains(&format!("/admin/settings/errors?error={}", first.id))
                    && html.contains("Caused by: disk full")
                    && html.contains(&first.last_seen_at.strftime("Time: %Y-%m-%d %H:%M:%S UTC").to_string())
            })
    });

    let again = error_reports::record(captured("app::Broken", 10)).await.unwrap();
    assert_eq!((again.id, again.occurrences), (first.id, 2));
    mail.assert_sent_times::<ErrorReportEmail>(1);

    update!(ErrorLog::query().filter(ErrorLog::id.eq(first.id)) {
        resolved_at: Some(laravel::now()),
        resolved_by: Some(7i64),
    })
    .await
    .unwrap();
    let reopened = error_reports::record(captured("app::Broken", 10)).await.unwrap();
    assert!(!reopened.is_resolved());
    assert_eq!((reopened.occurrences, reopened.resolved_by), (3, None));
    mail.assert_sent_times::<ErrorReportEmail>(2);

    error_reports::record(captured("app::Broken", 11)).await.unwrap();
    mail.assert_sent_times::<ErrorReportEmail>(3);
    assert_eq!(ErrorLog::query().count().await.unwrap(), 2);
}

#[laravel::test]
async fn no_more_than_twenty_reports_go_out_an_hour(_: Application) {
    let mail = mail::fake();
    save(json!({ "error_report_email": "dev@example.com" })).await;

    for line in 1..=25 {
        error_reports::record(captured("app::Broken", line)).await.unwrap();
    }

    assert_eq!(ErrorLog::query().count().await.unwrap(), 25);
    mail.assert_sent_times::<ErrorReportEmail>(error_reports::MAX_PER_HOUR as usize);
}

#[laravel::test]
async fn reports_go_to_slack_with_a_link_to_the_log(_: Application) {
    let mail = mail::fake();
    let http = client::fake().with(SLACK, client::response().status(200).body("ok"));
    save(json!({ "error_report_slack_webhook_url": SLACK })).await;

    let mut report = captured("app::Broken", 10);
    report.message = "Expected <div>".to_owned();
    let error = error_reports::record(report).await.unwrap();

    mail.assert_nothing_sent();
    http.assert_sent(|request| {
        let payload: Value = serde_json::from_slice(request.body()).unwrap();
        let text = payload.to_string();

        payload["text"]
            .as_str()
            .is_some_and(|subject| subject.ends_with(": Broken"))
            && text.contains("Expected &lt;div&gt;")
            && text.contains("Open the error log")
            && text.contains(&format!("/admin/settings/errors?error={}", error.id))
    });
}

#[laravel::test]
async fn developers_set_where_reports_go(app: Application) {
    let mail = mail::fake();
    let developer = developer().await;

    app.put("/admin/settings/developer")
        .json(json!({ "error_report_email": "not an email", "error_report_slack_webhook_url": "https://example.com/hook" }))
        .acting_as(&developer)
        .await
        .assert_invalid_messages(&[
            ("error_report_email", "Enter a valid email address."),
            (
                "error_report_slack_webhook_url",
                "Enter a valid Slack incoming webhook URL, like https://hooks.slack.com/services/…",
            ),
        ]);

    let untested = app.post("/admin/settings/developer/test").acting_as(&developer).await;
    assert_eq!(
        toast(&untested)["text"],
        "Save an email address or a Slack webhook first."
    );

    let saved = app
        .put("/admin/settings/developer")
        .json(json!({ "error_report_email": " dev@example.com ", "error_report_slack_webhook_url": "https://hooks.slack.com/services/T/B/abcd" }))
        .acting_as(&developer)
        .await;
    assert_eq!(toast(&saved)["text"], "Error reports have been updated.");
    app.put("/admin/settings/developer")
        .json(json!({ "error_report_email": "dev@example.com", "error_report_slack_webhook_url": "" }))
        .acting_as(&developer)
        .await
        .assert_redirect();

    let stored = Setting::query()
        .filter(Setting::key.eq("error_report_slack_webhook_url"))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_ne!(stored.value, Some(json!("https://hooks.slack.com/services/T/B/abcd")));
    assert_eq!(
        settings::uncached(&["error_report_slack_webhook_url"]).await.unwrap()["error_report_slack_webhook_url"],
        "https://hooks.slack.com/services/T/B/abcd"
    );
    app.get("/admin/settings/developer")
        .acting_as(&developer)
        .await
        .assert_inertia()
        .component("Settings/ErrorReports")
        .equals("email", "dev@example.com")
        .equals("slack_hint", "https://hooks.slack.com/services/…abcd");

    let removed = app
        .delete("/admin/settings/developer/slack")
        .acting_as(&developer)
        .await;
    assert_eq!(toast(&removed)["text"], "Slack webhook removed.");

    let tested = app.post("/admin/settings/developer/test").acting_as(&developer).await;
    assert_eq!(toast(&tested)["text"], "Test report sent.");
    mail.assert_sent_where::<ErrorReportEmail>(|email| {
        email.html().is_some_and(|html| {
            html.contains("This is a test error report. Error reports are working.")
                && !html.contains("Open the error log")
        })
    });
}

#[laravel::test]
async fn the_error_log_filters_shows_and_resolves_errors(app: Application) {
    let developer = developer().await;
    let open = create!(ErrorLog::factory() { message: "Template not found", user_id: Some(developer.id) })
        .await
        .unwrap();
    let fixed = create!(ErrorLog::factory() { message: "Mailer timed out", resolved_at: Some(laravel::now()), resolved_by: Some(developer.id) })
        .await
        .unwrap();

    app.get("/admin/settings/errors")
        .acting_as(&developer)
        .await
        .assert_inertia()
        .component("Settings/Errors")
        .equals("errors.total", 1)
        .equals("errors.data.0.message", "Template not found")
        .equals("errors.data.0.type", "Message")
        .equals("viewing", Value::Null);
    app.get("/admin/settings/errors?status=resolved")
        .acting_as(&developer)
        .await
        .assert_inertia()
        .equals("errors.total", 1)
        .equals("errors.data.0.message", "Mailer timed out");
    app.get("/admin/settings/errors?status=all&q=mailer")
        .acting_as(&developer)
        .await
        .assert_inertia()
        .equals("errors.total", 1)
        .equals("filters.status", "all");

    let name = developer.visible_name(Some(&developer)).await.unwrap();
    app.get(format!("/admin/settings/errors?error={}", fixed.id))
        .acting_as(&developer)
        .await
        .assert_inertia()
        .equals("viewing.where", "src/http/handlers/pages.rs:42")
        .equals("viewing.resolver", name.as_str())
        .satisfies::<String>("viewing.prompt", |prompt| {
            prompt.contains("Message: Mailer timed out")
                && prompt.contains(" UTC, last ")
                && prompt.contains(" UTC)")
                && prompt.contains("Stack trace:")
        });

    let resolved = app
        .post(format!("/admin/settings/errors/{}/resolve", open.id))
        .acting_as(&developer)
        .await;
    assert_eq!(toast(&resolved)["text"], "Error marked as resolved.");
    let open = reload(&open).await;
    assert_eq!(open.resolved_by, Some(developer.id));

    let reopened = app
        .post(format!("/admin/settings/errors/{}/reopen", fixed.id))
        .acting_as(&developer)
        .await;
    assert_eq!(toast(&reopened)["text"], "Error reopened.");
    assert!(!reload(&fixed).await.is_resolved());

    let deleted = app
        .delete(format!("/admin/settings/errors/{}", open.id))
        .acting_as(&developer)
        .await;
    deleted.assert_redirect_to("/admin/settings/errors");
    assert_eq!(toast(&deleted)["text"], "Error deleted.");
    assert!(ErrorLog::find(open.id).await.unwrap().is_none());
}

#[laravel::test]
async fn errors_can_be_handled_in_bulk(app: Application) {
    let developer = developer().await;
    let first = create!(ErrorLog::factory() {}).await.unwrap();
    let second = create!(ErrorLog::factory() {}).await.unwrap();
    let ids = json!([first.id, second.id]);
    let bulk = |action: &str| {
        app.post("/admin/settings/errors/bulk")
            .json(json!({ "action": action, "ids": ids }))
            .acting_as(&developer)
    };

    assert_eq!(toast(&bulk("resolve").await)["text"], "2 errors marked as resolved.");
    assert_eq!(
        toast(&bulk("resolve").await)["text"],
        "The selected errors are already resolved."
    );
    assert_eq!(toast(&bulk("reopen").await)["text"], "2 errors reopened.");
    assert_eq!(toast(&bulk("delete").await)["text"], "2 errors deleted.");
    assert_eq!(ErrorLog::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn errors_unseen_for_ninety_days_are_pruned(app: Application) {
    let stale = create!(ErrorLog::factory() {}).await.unwrap();
    app.travel(91.days());
    let recent = create!(ErrorLog::factory() {}).await.unwrap();

    assert_eq!(error_reports::prune().await.unwrap(), 1);
    assert!(ErrorLog::find(stale.id).await.unwrap().is_none());
    assert!(ErrorLog::find(recent.id).await.unwrap().is_some());
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn an_error_is_still_reported_when_the_log_cannot_be_written(_: Application) {
    let mail = mail::fake();
    save(json!({ "error_report_email": "dev@example.com" })).await;
    laravel::db::query!("DROP TABLE error_logs").statement().await.unwrap();

    assert!(error_reports::record(captured("app::Broken", 10)).await.is_err());

    mail.assert_sent_where::<ErrorReportEmail>(|email| {
        email.subject().ends_with(": Broken")
            && email.html().is_some_and(|html| {
                html.contains("src/http/handlers/pages.rs:10") && !html.contains("/admin/settings/errors?error=")
            })
    });
}

#[laravel::test]
async fn no_error_reports_go_out_while_an_update_runs(_: Application) {
    let mail = mail::fake();
    save(json!({ "error_report_email": "dev@example.com" })).await;
    app::services::updates::write_state("running", "v99.0.0", Some("Updating the database"), None, false, None)
        .await
        .unwrap();

    let recorded = error_reports::record(captured("app::Broken", 10)).await.unwrap();

    assert_eq!(recorded.occurrences, 1);
    mail.assert_nothing_sent();
}

#[laravel::test]
async fn the_error_log_tab_counts_unresolved_errors(app: Application) {
    let developer = developer().await;
    let resolved = error_reports::record(captured("app::Fixed", 20)).await.unwrap();
    update!(ErrorLog::query().filter(ErrorLog::id.eq(resolved.id)) {
        resolved_at: Some(laravel::now()),
    })
    .await
    .unwrap();
    error_reports::record(captured("app::Broken", 10)).await.unwrap();
    error_reports::record(captured("app::Broken", 11)).await.unwrap();

    let response = app.get("/admin").acting_as(&developer).await;
    let props = serde_json::to_value(&response.assert_inertia().page().props).unwrap();
    let section = props["admin"]["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|section| section["key"] == "developer")
        .unwrap()
        .clone();
    let tab = section["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tab| tab["href"] == "/admin/settings/errors")
        .unwrap()
        .clone();

    assert_eq!(tab["badge"], 2);
    assert_eq!(section["badge"], 2);
}

#[laravel::test]
async fn captured_errors_keep_their_causes_and_long_messages_are_cut(_: Application) {
    let io = std::io::Error::other("disk full");
    let wrapped = laravel::Error::from(io).context("Saving the upload");
    let report = error_reports::capture(&wrapped);
    assert_eq!(report.trace, ["Caused by: disk full"]);

    let long = error_reports::capture(&laravel::Error::msg("x".repeat(6000)));
    assert_eq!(long.message.chars().count(), 5000);
    assert!(long.message.ends_with("x…"));

    let dependency = error_reports::capture(&laravel::Error::msg(
        "panic at /home/deploy/.cargo/registry/src/index.crates.io-0000/serde-1.0.0/src/de.rs:7:3: oops",
    ));
    assert_eq!(
        (dependency.file.as_str(), dependency.line),
        ("serde-1.0.0/src/de.rs", 7)
    );
}

#[laravel::test]
async fn a_panic_with_no_known_location_is_recorded_as_unknown(_: Application) {
    laravel::task::background(async {
        if laravel::now().year() > 0 {
            std::panic::resume_unwind(Box::new("lost track".to_owned()));
        }
        Ok(())
    })
    .unwrap();

    let mut recorded = None;
    for _ in 0..50 {
        recorded = ErrorLog::query().first().await.unwrap();
        if recorded.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let recorded = recorded.expect("the panic was recorded");
    assert_eq!((recorded.file.as_str(), recorded.line), ("unknown", 0));
    assert_eq!(recorded.message, "panic: lost track");
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_report_that_cannot_be_recorded_is_logged(_: Application) {
    let logs = support::capture_logs();
    laravel::db::query!("DROP TABLE error_logs").statement().await.unwrap();

    laravel::report(laravel::Error::msg("The cache went away"));

    for _ in 0..50 {
        if !logs.lines_containing("could not record an error").is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(
        logs.lines_containing("the error log could not record an error").len(),
        1
    );
}

#[laravel::test]
async fn a_test_report_lists_every_route_that_failed(_: Application) {
    let closed_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    save(json!({
        "mail_host": "127.0.0.1",
        "mail_port": closed_port,
        "mail_username": "postmaster",
        "mail_password": "secret-12345678",
        "mail_from_address": "owner@acme.test",
    }))
    .await;
    let http = client::fake().with(SLACK, client::response().status(500).body("no"));

    let failures = error_reports::send_test(&error_reports::Routes {
        email: Some("dev@example.com".to_owned()),
        slack: Some(SLACK.to_owned()),
    })
    .await;

    assert_eq!(failures.len(), 2, "{failures:?}");
    http.assert_sent(|request| {
        let payload: Value = serde_json::from_slice(request.body()).unwrap();
        let blocks = payload["blocks"].as_array().unwrap();

        blocks.len() == 3 && !payload.to_string().contains("Open the error log")
    });
}

#[laravel::test]
async fn overlong_report_destinations_are_refused(app: Application) {
    let developer = developer().await;

    app.put("/admin/settings/developer")
        .json(json!({
            "error_report_email": format!("{}@example.com", "a".repeat(250)),
            "error_report_slack_webhook_url": format!("https://hooks.slack.com/services/{}", "x".repeat(500)),
        }))
        .acting_as(&developer)
        .await
        .assert_invalid_messages(&[
            ("error_report_email", "The email address is too long."),
            (
                "error_report_slack_webhook_url",
                "Enter a valid Slack incoming webhook URL.",
            ),
        ]);
    assert_eq!(
        settings::uncached(&["error_report_email"])
            .await
            .unwrap()
            .get("error_report_email"),
        None
    );
}

#[laravel::test]
async fn test_reports_are_limited_and_say_why_they_failed(app: Application) {
    let developer = developer().await;
    let closed_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    save(json!({
        "error_report_email": "dev@example.com",
        "mail_host": "127.0.0.1",
        "mail_port": closed_port,
        "mail_username": "postmaster",
        "mail_password": "secret-12345678",
        "mail_from_address": "owner@acme.test",
    }))
    .await;

    let failed = app.post("/admin/settings/developer/test").acting_as(&developer).await;
    assert_eq!(toast(&failed)["variant"], "danger");
    assert!(
        toast(&failed)["text"]
            .as_str()
            .unwrap()
            .starts_with("The test report could not be sent: "),
        "{}",
        toast(&failed)
    );

    for _ in 0..4 {
        app.post("/admin/settings/developer/test").acting_as(&developer).await;
    }
    let limited = app.post("/admin/settings/developer/test").acting_as(&developer).await;
    assert_eq!(
        toast(&limited),
        json!({ "id": toast(&limited)["id"], "text": "That’s a lot of tests. Please wait a moment and try again.", "variant": "warning", "duration": null })
    );
}

#[laravel::test]
async fn the_error_log_names_removed_people_and_ignores_missing_errors(app: Application) {
    let developer = developer().await;
    let error = create!(ErrorLog::factory() { user_id: Some(999_999) }).await.unwrap();

    app.get(format!("/admin/settings/errors?error={}", error.id))
        .acting_as(&developer)
        .await
        .assert_inertia()
        .equals("viewing.user", "User #999999");
    app.get("/admin/settings/errors?error=888888")
        .acting_as(&developer)
        .await
        .assert_inertia()
        .equals("viewing", Value::Null);
}

#[laravel::test]
async fn reopening_open_errors_or_unknown_bulk_actions_change_nothing(app: Application) {
    let developer = developer().await;
    let open = create!(ErrorLog::factory() {}).await.unwrap();

    let reopened = app
        .post("/admin/settings/errors/bulk")
        .json(json!({ "action": "reopen", "ids": [open.id] }))
        .acting_as(&developer)
        .await;
    assert_eq!(toast(&reopened)["text"], "The selected errors are already open.");
    app.post("/admin/settings/errors/bulk")
        .json(json!({ "action": "archive", "ids": [open.id] }))
        .acting_as(&developer)
        .await
        .assert_status(422);
    assert!(!reload(&open).await.is_resolved());
}

#[laravel::test]
async fn a_visitor_asking_for_a_missing_page_is_never_reported(app: Application) {
    let mail = mail::fake();
    save(json!({ "error_report_email": "dev@example.com" })).await;

    app.get("/nope").await.assert_not_found();

    assert_eq!(ErrorLog::query().count().await.unwrap(), 0);
    mail.assert_nothing_sent();
}
