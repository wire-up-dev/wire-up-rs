use app::jobs::SubscribeToNewsletter;
use app::models::behaviours::{BlockInput, HasBlocks};
use app::models::{Activity, Page, Role, Submission, User};
use app::services::settings;
use laravel::db::Json;
use laravel::model::create;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

async fn user_with(abilities: &[&str]) -> User {
    let role = create!(Role::factory() {
        key: "inbox",
        name: "Inbox",
        abilities: Json(abilities.iter().map(|ability| (*ability).to_owned()).collect::<Vec<_>>()),
    })
    .await
    .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn editor() -> User {
    let role = Role::preset("editor").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn message(name: &str, email: &str, form: &str) -> Submission {
    create!(Submission::factory() {
        name: Some(name.to_owned()),
        email: Some(email.to_owned()),
        form_name: Some(form.to_owned()),
    })
    .await
    .unwrap()
}

fn toast(response: &TestResponse) -> String {
    response.session("toast").unwrap()["text"].as_str().unwrap().to_owned()
}

fn labels(items: &[Value]) -> Vec<String> {
    items
        .iter()
        .map(|item| item["label"].as_str().unwrap().to_owned())
        .collect()
}

async fn reload(submission: &Submission) -> Submission {
    Submission::find(submission.id).await.unwrap().unwrap()
}

#[laravel::test]
async fn the_sidebar_shows_the_inbox_once_a_form_exists(app: Application) {
    let editor = editor().await;

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| !labels(&items).contains(&"Inbox".to_owned()));

    let page = Page::factory().create().await.unwrap();
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "contact-form".to_owned(),
        content: serde_json::Map::new(),
    }])
    .await
    .unwrap();

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| {
            items
                .iter()
                .any(|item| item["label"] == "Inbox" && item["href"] == "/admin/inbox" && item["badge"].is_null())
        });

    let ada = message("Ada", "ada@example.com", "Contact").await;
    message("Grace", "grace@example.com", "Contact").await;

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| {
            items.iter().any(|item| item["label"] == "Inbox" && item["badge"] == 2)
        });
    app.get(format!("/admin/inbox/{}", ada.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| {
            items.iter().any(|item| item["label"] == "Inbox" && item["badge"] == 1)
        });

    let other = user_with(&["pages.view"]).await;
    app.get("/admin")
        .acting_as(&other)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| !labels(&items).contains(&"Inbox".to_owned()));
}

#[laravel::test]
async fn the_inbox_lists_filters_and_sorts_messages(app: Application) {
    let editor = editor().await;
    let ada = message("Ada", "ada@example.com", "Contact").await;
    app.travel(1.minutes());
    message("Grace", "grace@example.com", "Quotes").await;
    app.travel(1.minutes());
    message("Linus", "linus@example.com", "Contact").await;
    app.get(format!("/admin/inbox/{}", ada.id))
        .acting_as(&editor)
        .await
        .assert_ok();

    app.get("/admin/inbox")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .component("Inbox/Index")
        .equals("submissions.data.0.name", "Linus")
        .equals("submissions.data.2.name", "Ada")
        .equals("submissions.data.2.read", true)
        .equals("submissions.data.0.read", false)
        .equals("filters.sort", "created_at")
        .equals("can.delete", true);

    app.get("/admin/inbox?status=unread&sort=name&direction=asc")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("submissions.total", 2)
        .equals("submissions.data.0.name", "Grace")
        .equals("filters.status", "unread");

    app.get("/admin/inbox?status=read")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("submissions.total", 1);

    app.get("/admin/inbox?q=quotes")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("submissions.total", 1)
        .equals("submissions.data.0.email", "grace@example.com");

    app.get("/admin/inbox")
        .acting_as(&user_with(&["inbox.view"]).await)
        .await
        .assert_inertia()
        .equals("can.delete", false);
}

#[laravel::test]
async fn opening_a_message_marks_it_read_and_shows_every_field(app: Application) {
    let editor = editor().await;
    let page = Page::factory().create().await.unwrap();
    let submission = create!(Submission::factory() {
        page_id: Some(page.id),
        name: Some("Ada".to_owned()),
        email: Some("ada@example.com".to_owned()),
        phone: Some(String::new()),
        subject: Some("Hello".to_owned()),
        message: Some("Line one\nLine two".to_owned()),
        country: Some("ca".to_owned()),
        ip: Some("203.0.113.9".to_owned()),
        metadata: Some(json!({
            "agree": { "label": "Agree", "value": true, "position": 2 },
            "topic": { "label": "Topic", "value": "Sales", "position": 1 },
            "empty": { "label": "Notes", "value": null, "position": 3 },
            "newsletter": { "provider": "kit", "status": "failed", "error": "Bad key", "at": "2026-12-10T10:00:00+00:00" },
        })),
    })
    .await
    .unwrap();
    assert!(submission.read_at.is_none());

    app.get(format!("/admin/inbox/{}", submission.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .component("Inbox/Show")
        .equals("submission.name", "Ada")
        .equals("submission.country", "Canada")
        .equals("submission.locale", Value::Null)
        .equals("submission.ip", "203.0.113.9")
        .equals("submission.page.id", page.id)
        .equals(
            "details",
            json!([
                { "label": "Email", "value": "ada@example.com" },
                { "label": "Subject", "value": "Hello" },
                { "label": "Topic", "value": "Sales" },
                { "label": "Agree", "value": "Yes" },
            ]),
        )
        .equals(
            "newsletter",
            json!({ "color": "red", "icon": "x-mark", "label": "Not added to Kit", "error": "Bad key", "failed": true }),
        );

    assert!(reload(&submission).await.read_at.is_some());
    app.get("/admin/inbox/999999")
        .acting_as(&editor)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn messages_can_be_marked_read_or_unread_one_at_a_time_or_in_bulk(app: Application) {
    let viewer = user_with(&["inbox.view"]).await;
    let ada = message("Ada", "ada@example.com", "Contact").await;
    let grace = message("Grace", "grace@example.com", "Contact").await;

    app.post(format!("/admin/inbox/{}/read", ada.id))
        .acting_as(&viewer)
        .await
        .assert_redirect();
    assert!(reload(&ada).await.read_at.is_some());
    app.post(format!("/admin/inbox/{}/read", ada.id))
        .acting_as(&viewer)
        .await;
    assert!(reload(&ada).await.read_at.is_none());

    app.post(format!("/admin/inbox/{}/read", ada.id))
        .acting_as(&viewer)
        .await;
    let read = app
        .post("/admin/inbox/bulk")
        .json(json!({ "action": "read", "ids": [ada.id, grace.id] }))
        .acting_as(&viewer)
        .await;
    assert_eq!(toast(&read), "1 message marked as read.");
    assert!(reload(&grace).await.read_at.is_some());

    let again = app
        .post("/admin/inbox/bulk")
        .json(json!({ "action": "read", "ids": [ada.id, grace.id] }))
        .acting_as(&viewer)
        .await;
    assert_eq!(toast(&again), "The selected messages are already read.");

    let unread = app
        .post("/admin/inbox/bulk")
        .json(json!({ "action": "unread", "ids": [ada.id, grace.id] }))
        .acting_as(&viewer)
        .await;
    assert_eq!(toast(&unread), "2 messages marked as unread.");

    app.post("/admin/inbox/bulk")
        .json(json!({ "action": "delete", "ids": [ada.id] }))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    assert_eq!(Submission::query().count().await.unwrap(), 2);
}

#[laravel::test]
async fn deleting_messages_is_logged_and_lands_in_the_right_place(app: Application) {
    let editor = editor().await;
    let ada = message("Ada", "ada@example.com", "Contact").await;
    let grace = message("", "grace@example.com", "Contact").await;
    let linus = message("Linus", "linus@example.com", "Contact").await;

    let from_message = app
        .delete(format!("/admin/inbox/{}", ada.id))
        .header("referer", format!("https://wire-up-rs.test/admin/inbox/{}", ada.id))
        .acting_as(&editor)
        .await;
    from_message.assert_redirect_to("/admin/inbox");
    assert_eq!(toast(&from_message), "Message deleted.");

    app.delete(format!("/admin/inbox/{}", grace.id))
        .from("/admin/inbox?status=unread")
        .acting_as(&editor)
        .await
        .assert_redirect_to("/admin/inbox?status=unread");

    let bulk = app
        .post("/admin/inbox/bulk")
        .json(json!({ "action": "delete", "ids": [linus.id] }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&bulk), "1 message deleted.");
    assert_eq!(Submission::query().count().await.unwrap(), 0);

    let logged: Vec<(String, Option<String>)> = Activity::query()
        .order_by(Activity::id.asc())
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| (activity.event, activity.subject_label))
        .collect();
    assert_eq!(
        logged,
        [
            ("submission.deleted".to_owned(), Some("Ada".to_owned())),
            ("submission.deleted".to_owned(), Some("grace@example.com".to_owned())),
            ("submission.deleted".to_owned(), Some("Linus".to_owned())),
        ]
    );
}

#[laravel::test]
async fn the_csv_export_adds_a_column_for_each_custom_field(app: Application) {
    let editor = editor().await;
    let ada = create!(Submission::factory() {
        name: Some("Ada".to_owned()),
        email: Some("ada@example.com".to_owned()),
        form_name: Some("Contact".to_owned()),
        message: Some("=1+1".to_owned()),
        country: Some("RO".to_owned()),
        metadata: Some(json!({ "topic": { "label": "Topic", "value": "Sales", "position": 1 } })),
    })
    .await
    .unwrap();
    app.travel(1.minutes());
    create!(Submission::factory() {
        name: Some("Grace".to_owned()),
        email: None,
        message: None,
        form_name: Some("Quotes".to_owned()),
        metadata: Some(json!({ "agree": { "label": "Agree", "value": false, "position": 1 } })),
    })
    .await
    .unwrap();

    let response = app.get("/admin/inbox/export").acting_as(&editor).await;
    response.assert_ok();
    assert!(response.header("content-disposition").unwrap().contains("inbox-"));
    let csv = response.text();
    let lines: Vec<&str> = csv.trim_end().split('\n').collect();
    assert_eq!(
        lines[0],
        "\u{feff}Date,Form,Name,Email,Phone,Subject,Message,Agree,Topic,Page,Country"
    );
    assert!(lines[1].ends_with(",Quotes,Grace,,,,,No,,,"));
    assert!(lines[2].ends_with(",Contact,Ada,ada@example.com,,,'=1+1,,Sales,,Romania"));

    let selected = app
        .get(format!("/admin/inbox/export?ids[]={}", ada.id))
        .acting_as(&editor)
        .await
        .text();
    assert_eq!(selected.trim_end().split('\n').count(), 2);
}

#[laravel::test]
async fn failed_newsletter_sign_ups_can_be_sent_again(app: Application) {
    let queue = queue::fake();
    let viewer = user_with(&["inbox.view"]).await;
    let submission = create!(Submission::factory() {
        r#type: "newsletter",
        email: Some("ada@example.com".to_owned()),
        metadata: Some(json!({ "newsletter": { "provider": "buttondown", "status": "failed", "error": "Down", "at": "x" } })),
    })
    .await
    .unwrap();

    let unconnected = app
        .post(format!("/admin/inbox/{}/newsletter", submission.id))
        .acting_as(&viewer)
        .await;
    assert_eq!(toast(&unconnected), "Connect a newsletter service first.");
    queue.assert_nothing_pushed();

    settings::set(vec![
        ("newsletter_provider".to_owned(), json!("buttondown")),
        ("newsletter_api_key".to_owned(), json!("key-1234")),
    ])
    .await
    .unwrap();
    let sent = app
        .post(format!("/admin/inbox/{}/newsletter", submission.id))
        .acting_as(&viewer)
        .await;
    assert_eq!(toast(&sent), "Sent again.");
    assert_eq!(reload(&submission).await.newsletter_status(), Some("pending"));
    queue.assert_pushed_where::<SubscribeToNewsletter>(|job| job.job().submission_id == submission.id);

    app.post(format!("/admin/inbox/{}/newsletter", submission.id))
        .acting_as(&viewer)
        .await
        .assert_redirect();
    queue.assert_pushed_times::<SubscribeToNewsletter>(1);

    app.get(format!("/admin/inbox/{}", submission.id))
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("newsletter.label", "Waiting to be added to Buttondown")
        .equals("newsletter.failed", false);
}
