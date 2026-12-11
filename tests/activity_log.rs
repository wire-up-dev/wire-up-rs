use app::models::{Activity, Page, Record, RecordType, Role, Submission, User};
use app::services::activity_log::{self, ActivityArea, ActivityEvent, entry};
use app::services::{access_tokens, two_factor};
use laravel::model::{create, update};
use laravel::prelude::ToSpan;
use laravel::testing::prelude::*;
use serde_json::json;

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
        .equals("activities.data.4.area", "sign_ins");
    page.satisfies::<Vec<serde_json::Value>>("staff", |staff| {
        staff.iter().any(|person| person["name"] == "Ada") && staff.iter().all(|person| person["name"] != "Mo")
    });

    app.get("/admin/settings/activity?area=sign_ins")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("activities.data", 2);
    app.get(format!("/admin/settings/activity?person={}", admin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("activities.data", 3);
    app.get("/admin/settings/activity?q=Edna")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("activities.data", 1);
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
