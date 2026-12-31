use std::collections::BTreeMap;

use app::models::{Activity, Page, Record, RecordType, Role, Submission, User};
use app::services::activity_log::{self, ActivityArea, ActivityEvent, entry};
use app::services::{access_tokens, categories, deleted_records, redirects, settings, two_factor};
use laravel::model::{create, update};
use laravel::prelude::ToSpan;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

async fn user_with(key: &str, name: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { name: name, password: "password" })
        .await
        .unwrap()
}

async fn events() -> Vec<Activity> {
    Activity::query().order_by(Activity::id.asc()).get().await.unwrap()
}

fn credentials<'a>(user: &'a User, password: &'a str) -> [(&'a str, &'a str); 2] {
    [("email", user.email.as_str()), ("password", password)]
}

#[laravel::test]
async fn a_sign_in_by_remember_cookie_is_recorded_but_a_session_is_not(app: Application) {
    let editor = user_with("editor", "Edna").await;
    let remembered = app
        .post("/login")
        .form([
            ("email", editor.email.as_str()),
            ("password", "password"),
            ("remember", "1"),
        ])
        .await;
    let remember_cookie = remembered
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|cookie| cookie.starts_with("remember_"))
        .and_then(|cookie| cookie.split(';').next())
        .unwrap()
        .to_owned();

    app.get("/account")
        .header("cookie", remember_cookie.as_str())
        .await
        .assert_authenticated_as(&editor);
    app.get("/account")
        .with_cookies_from(&remembered)
        .await
        .assert_authenticated_as(&editor);

    let entries = events().await;
    let kinds: Vec<&str> = entries.iter().map(|activity| activity.event.as_str()).collect();

    assert_eq!(kinds, ["auth.signed_in", "auth.signed_in"]);
    assert_eq!(entries[1].user_id, Some(editor.id));
    assert!(entries[1].ip.is_some());
}

#[laravel::test]
async fn sign_ins_failures_lockouts_and_sign_outs_are_recorded(app: Application) {
    let editor = user_with("editor", "Edna").await;

    let signed_in = app.post("/login").form(credentials(&editor, "password")).await;
    app.post("/logout")
        .with_cookies_from(&signed_in)
        .await
        .assert_redirect_to("/login");

    for _ in 0..5 {
        app.post("/login")
            .form(credentials(&editor, "wrong"))
            .await
            .assert_invalid(&["email"]);
    }

    let entries = events().await;
    let kinds: Vec<&str> = entries.iter().map(|activity| activity.event.as_str()).collect();

    assert_eq!(
        kinds,
        [
            "auth.signed_in",
            "auth.signed_out",
            "auth.failed",
            "auth.failed",
            "auth.failed",
            "auth.failed",
            "auth.failed",
            "auth.locked_out",
        ]
    );
    assert!(entries[..3].iter().all(|activity| activity.user_id == Some(editor.id)));
    assert_eq!(entries[0].source, "editor");
    assert!(entries[0].ip.is_some());
    assert_eq!(entries[2].subject_label.as_deref(), Some(editor.email.as_str()));
    assert_eq!(entries[7].user_id, None);
    assert_eq!(entries[7].source, "system");
}

#[laravel::test]
async fn two_factor_failures_and_challenge_sign_ins_are_recorded(app: Application) {
    let mut member = user_with("member", "Mo").await;
    two_factor::enable(&mut member, false).await.unwrap();
    update!(member {
        two_factor_confirmed_at: laravel::now()
    })
    .await
    .unwrap();
    let recovery = two_factor::recovery_codes(&member).unwrap()[0].clone();

    let login = app.post("/login").form(credentials(&member, "password")).await;
    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", "abcdef")])
        .await
        .assert_invalid(&["code"]);
    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("recovery_code", recovery.as_str())])
        .await
        .assert_redirect_to("/");

    let kinds: Vec<String> = events().await.into_iter().map(|activity| activity.event).collect();

    assert_eq!(kinds, ["auth.two_factor_failed", "auth.signed_in"]);
}

#[laravel::test]
async fn impersonation_and_tokens_are_recorded(app: Application) {
    let admin = user_with("admin", "Ada").await;
    let member = user_with("member", "Mo").await;

    let started = app
        .post(format!("/admin/users/{}/impersonate", member.id))
        .acting_as(&admin)
        .await;
    app.post("/impersonation/stop")
        .with_cookies_from(&started)
        .await
        .assert_redirect();

    let created = app
        .post("/admin/account/tokens")
        .acting_as(&admin)
        .form([
            ("name", "Agent"),
            ("access", "read"),
            ("days", "30"),
            ("password", "password"),
        ])
        .await;
    created.assert_status(201);
    let token = access_tokens::of(&admin).await.unwrap().remove(0);
    app.request(
        laravel::http::Method::DELETE,
        format!("/admin/account/tokens/{}", token.id),
    )
    .acting_as(&admin)
    .await
    .assert_redirect();

    let entries = events().await;
    let kinds: Vec<&str> = entries.iter().map(|activity| activity.event.as_str()).collect();

    assert_eq!(
        kinds,
        [
            "user.impersonation_started",
            "user.impersonation_stopped",
            "auth.token_created",
            "auth.token_revoked",
        ]
    );
    assert!(entries.iter().all(|activity| activity.user_id == Some(admin.id)));
    assert!(entries.iter().all(|activity| activity.impersonator_id.is_none()));
    assert_eq!(entries[0].subject_type.as_deref(), Some("user"));
    assert_eq!(entries[0].subject_id, Some(member.id));
    assert_eq!(entries[0].subject_label.as_deref(), Some("Mo"));
    assert_eq!(entries[2].subject_label.as_deref(), Some("Agent"));
    assert_eq!(entries[2].properties, Some(json!({ "access": "read" })));
}

#[laravel::test]
async fn the_activity_tab_filters_by_area_person_and_search(app: Application) {
    let admin = user_with("admin", "Ada").await;
    let editor = user_with("editor", "Edna").await;
    let member = user_with("member", "Mo").await;

    entry(ActivityEvent::SignedIn).by(Some(editor.id)).record().await;
    entry(ActivityEvent::SignedOut).by(Some(editor.id)).record().await;
    entry(ActivityEvent::SignInFailed).record().await;
    entry(ActivityEvent::SettingsUpdated)
        .by(Some(admin.id))
        .properties(json!({ "keys": ["brand_name", "theme_accent"] }))
        .record()
        .await;
    entry(ActivityEvent::UserRoleChanged)
        .by(Some(admin.id))
        .user_subject(&member)
        .properties(json!({ "from": "Member" }))
        .record()
        .await;
    entry(ActivityEvent::PasskeyAdded)
        .by(Some(member.id))
        .impersonator(Some(admin.id))
        .label("Phone")
        .record()
        .await;
    entry(ActivityEvent::SystemUpdated).record().await;

    app.get("/admin/settings/activity")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    let all = app.get("/admin/settings/activity").acting_as(&admin).await;
    let page = all.assert_ok().assert_inertia();
    page.component("Settings/Activity")
        .equals("days", 180)
        .has_count("activities.data", 5)
        .has_count("areas", ActivityArea::ALL.len())
        .equals("activities.data.0.actor", "System")
        .equals("activities.data.0.label", "Updated Wire Up")
        .equals("activities.data.1.actor", "Ada")
        .equals("activities.data.1.acting_as", "Mo")
        .equals("activities.data.2.details", "Member → No role")
        .equals(
            "activities.data.2.subject_url",
            format!("/admin/users/{}/edit", member.id),
        )
        .equals("activities.data.0.subject_url", serde_json::Value::Null)
        .equals("activities.data.3.details", "Brand Name, Theme Accent")
        .equals("activities.data.4.label", "Failed sign-in");
    page.satisfies::<Vec<serde_json::Value>>("staff", |staff| {
        staff.iter().any(|person| person["name"] == "Ada") && staff.iter().all(|person| person["name"] != "Mo")
    });

    app.get("/admin/settings/activity?area=all")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("activities.data", 7);
    app.get("/admin/settings/activity?area=sign_ins")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("activities.data", 4);
    app.get(format!("/admin/settings/activity?person={}", admin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("activities.data", 3);
    app.get("/admin/settings/activity?q=Edna")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("activities.data", 0);
    app.get("/admin/settings/activity?q=Edna&area=all")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("activities.data", 2);
    app.get("/admin/settings/activity?q=Phone")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("activities.data", 1);
}

#[laravel::test]
async fn entries_older_than_180_days_are_pruned(_app: Application) {
    entry(ActivityEvent::SystemUpdated).record().await;
    entry(ActivityEvent::BackupCreated).record().await;
    let mut old = events().await.remove(0);
    update!(old {
        created_at: laravel::now() - 181.days()
    })
    .await
    .unwrap();

    assert_eq!(activity_log::prune().await.unwrap(), 1);
    assert_eq!(events().await.len(), 1);
}

#[laravel::test]
async fn every_event_has_a_unique_value_and_an_area(_app: Application) {
    let mut values: Vec<&str> = ActivityEvent::ALL.iter().map(|event| event.value()).collect();
    values.sort_unstable();
    values.dedup();

    assert_eq!(values.len(), ActivityEvent::ALL.len());
    assert_eq!(
        ActivityArea::ALL.iter().map(|area| area.events().len()).sum::<usize>(),
        ActivityEvent::ALL.len()
    );
}

#[laravel::test]
async fn pages_records_content_types_and_messages_link_to_their_screens(app: Application) {
    let admin = user_with("owner", "Ada").await;
    let page = Page::factory().create().await.unwrap();
    let record_type = RecordType::factory()
        .state(|record_type, _| record_type.key("services".to_owned()))
        .create()
        .await
        .unwrap();
    let record = Record::factory()
        .state(move |record, _| record.record_type_id(record_type.id))
        .create()
        .await
        .unwrap();
    let submission = Submission::factory().create().await.unwrap();
    for (event, kind, id) in [
        (ActivityEvent::PageUpdated, "page", page.id),
        (ActivityEvent::PageDeleted, "page", page.id + 1000),
        (ActivityEvent::RecordUpdated, "record", record.id),
        (ActivityEvent::RecordTypeUpdated, "record_type", record_type.id),
        (ActivityEvent::SubmissionDeleted, "submission", submission.id),
    ] {
        entry(event)
            .by(Some(admin.id))
            .subject(kind, id, "Subject")
            .record()
            .await;
    }

    let response = app.get("/admin/settings/activity").acting_as(&admin).await;
    let listing = response.assert_ok().assert_inertia();
    let links = listing
        .prop("activities.data")
        .and_then(serde_json::Value::as_array)
        .unwrap()
        .iter()
        .map(|row| row["subject_url"].clone())
        .collect::<Vec<_>>();

    assert_eq!(
        links,
        vec![
            json!(format!("/admin/inbox/{}", submission.id)),
            json!("/admin/settings/content-types"),
            json!(format!("/admin/records/services/{}/edit", record.id)),
            serde_json::Value::Null,
            json!(format!("/admin/pages/{}/edit", page.id)),
        ]
    );
}

#[laravel::test]
async fn record_entries_use_the_name_of_their_content_type(app: Application) {
    let admin = user_with("owner", "Ada").await;
    let record_type = RecordType::factory()
        .state(|record_type, _| record_type.key("products".to_owned()))
        .create()
        .await
        .unwrap();
    create!(record_type.translations() { key: "name", body: "Products", locale: "en" })
        .await
        .unwrap();
    let type_id = record_type.id;
    let record = Record::factory()
        .state(move |record, _| record.record_type_id(type_id))
        .create()
        .await
        .unwrap();
    entry(ActivityEvent::RecordUpdated)
        .subject("record", record.id, "Oak shelf")
        .record()
        .await;
    let labels = async || {
        activity_log::rows(&admin, &events().await)
            .await
            .unwrap()
            .into_iter()
            .map(|row| row.label)
            .collect::<Vec<_>>()
    };
    assert_eq!(labels().await, ["Edited product"]);

    app.delete(format!("/admin/records/products/{}", record.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    deleted_records::purge(&record_type, record.id).await.unwrap();

    assert_eq!(
        labels().await,
        ["Edited record", "Deleted product", "Deleted product for good"]
    );
}

#[laravel::test]
async fn rows_describe_each_kind_of_subject_and_source(_app: Application) {
    settings::set([("currency".to_owned(), json!("USD"))]).await.unwrap();
    let owner = user_with("owner", "Olga").await;
    let news = categories::create(&BTreeMap::from([("en".to_owned(), "News".to_owned())]))
        .await
        .unwrap();
    entry(ActivityEvent::RoleUpdated)
        .by(Some(owner.id))
        .subject("role", 7, "Editor")
        .record()
        .await;
    entry(ActivityEvent::RedirectSaved)
        .by(Some(owner.id))
        .subject("redirect", 3, "/old path")
        .record()
        .await;
    entry(ActivityEvent::UserInvited).by(Some(owner.id)).record().await;
    entry(ActivityEvent::RedirectsImported)
        .properties(json!({ "added": 2, "updated": 1 }))
        .record()
        .await;
    entry(ActivityEvent::BackupFailed)
        .properties(json!({ "reason": "Disk full" }))
        .record()
        .await;
    entry(ActivityEvent::OrderRefunded)
        .properties(json!({ "amount": 1250 }))
        .record()
        .await;
    for source in ["assistant", "agent", "mcp"] {
        create!(Activity {
            source: source,
            event: "legacy.event",
            created_at: laravel::now(),
        })
        .await
        .unwrap();
    }

    let rows = activity_log::rows(&owner, &events().await).await.unwrap();
    let summary: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.label.as_str(),
                row.actor.as_str(),
                row.subject_url.clone(),
                row.details.clone(),
            )
        })
        .collect();

    assert_eq!(
        summary,
        vec![
            (
                "Created category",
                "System",
                Some(format!("/admin/categories/{}/edit", news.id)),
                None
            ),
            ("Changed role", "Olga", Some("/admin/settings/roles".to_owned()), None),
            (
                "Saved redirect",
                "Olga",
                Some(format!("/admin/redirects?q={}", redirects::raw_encode("/old path"))),
                None
            ),
            ("Invited user", "Olga", None, Some("As No role".to_owned())),
            (
                "Imported redirects",
                "System",
                None,
                Some("2 added, 1 updated".to_owned())
            ),
            ("Backup failed", "System", None, Some("Disk full".to_owned())),
            ("Refunded order", "System", None, Some("$12.50".to_owned())),
            ("legacy.event", "AI assistant", None, None),
            ("legacy.event", "AI agent", None, None),
            ("legacy.event", "Editor", None, None),
        ]
    );
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn entries_take_the_request_details_and_never_fail_the_caller(_app: Application) {
    let developer = user_with("developer", "Dev").await;
    activity_log::remember_request(None, None, None);
    activity_log::remember_request(Some("203.0.113.9".to_owned()), Some(developer.id), None);
    laravel::context::add(activity_log::SOURCE_KEY, "assistant".to_owned());
    entry(ActivityEvent::PageCreated).label("Welcome").record().await;

    let saved = events().await.remove(0);
    assert_eq!(saved.user_id, Some(developer.id));
    assert_eq!(saved.impersonator_id, None);
    assert_eq!(saved.source, "assistant");
    assert_eq!(saved.ip.as_deref(), Some("203.0.113.9"));
    assert!(activity_log::rows(&developer, &[saved]).await.unwrap()[0].via_assistant);
    let found = activity_log::search(
        &developer,
        &activity_log::Filters {
            search: "Dev".to_owned(),
            ..activity_log::Filters::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(found["data"].as_array().unwrap().len(), 1);

    let logs = support::capture_logs();
    laravel::db::query!("DROP TABLE activities").statement().await.unwrap();
    entry(ActivityEvent::PageCreated).record().await;
    assert_eq!(logs.lines_containing("unable to record an activity entry").len(), 1);
}

#[laravel::test]
async fn settings_changes_log_which_keys_changed_never_their_values(_: Application) {
    let values = || {
        [
            ("site_name".to_owned(), json!("Wire Up")),
            ("mail_password".to_owned(), json!("hunter2-secret")),
        ]
    };

    settings::update(values()).await.unwrap();
    settings::update(values()).await.unwrap();

    let logged = Activity::query()
        .filter(Activity::event.eq("settings.updated"))
        .get()
        .await
        .unwrap();
    assert_eq!(logged.len(), 1);
    let properties = logged[0].properties.clone().unwrap();
    let mut keys: Vec<String> = serde_json::from_value(properties["keys"].clone()).unwrap();
    keys.sort();
    assert_eq!(keys, ["mail_password", "site_name"]);
    assert!(!serde_json::to_string(&logged[0]).unwrap().contains("hunter2"));
}

#[laravel::test]
async fn changed_settings_are_named_the_way_the_screens_name_them(_: Application) {
    let developer = user_with("developer", "Dev").await;
    entry(ActivityEvent::SettingsUpdated)
        .properties(json!({ "keys": ["home_page_id", "stripe_secret_key", "stripe_publishable_key", "header_sticky", "old_setting"] }))
        .record()
        .await;

    let rows = activity_log::rows(&developer, &events().await).await.unwrap();

    assert_eq!(
        rows[0].details.as_deref(),
        Some("Homepage, Stripe, Header, Old Setting")
    );
}
