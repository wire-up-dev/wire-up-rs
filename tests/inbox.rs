use app::jobs::SubscribeToNewsletter;
use app::localization;
use app::models::behaviours::{BlockInput, HasBlocks};
use app::models::{Activity, HasTranslations, Locale, Page, Role, Submission, User};
use app::services::settings;
use laravel::db::Json;
use laravel::model::{create, update};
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
                { "label": "Email", "value": "ada@example.com", "kind": "email" },
                { "label": "Subject", "value": "Hello", "kind": null },
                { "label": "Topic", "value": "Sales" },
                { "label": "Agree", "value": "Yes" },
            ]),
        )
        .equals(
            "newsletter",
            json!({ "color": "red", "icon": "x-mark", "label": "Not added to Kit", "error": "Bad key", "failed": true }),
        );

    let first_read = reload(&submission).await.read_at;
    assert!(first_read.is_some());
    app.travel(1.hours());
    app.get(format!("/admin/inbox/{}", submission.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("submission.name", "Ada");
    assert_eq!(reload(&submission).await.read_at, first_read);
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

#[laravel::test]
async fn the_inbox_shows_and_searches_what_each_message_is_about(app: Application) {
    let editor = editor().await;
    create!(Submission::factory() {
        name: Some("Ada Moore".to_owned()),
        phone: Some("555-0142".to_owned()),
        subject: Some(String::new()),
        message: Some("Hello,\nis the walnut dining table still available?".to_owned()),
    })
    .await
    .unwrap();
    create!(Submission::factory() {
        name: Some("Grace Hill".to_owned()),
        subject: Some("Chair repair".to_owned()),
        message: Some("One leg is loose.".to_owned()),
    })
    .await
    .unwrap();

    for (search, name, summary) in [
        (
            "walnut%20table",
            "Ada Moore",
            "Hello, is the walnut dining table still available?",
        ),
        (
            "available%20ada",
            "Ada Moore",
            "Hello, is the walnut dining table still available?",
        ),
        (
            "0142",
            "Ada Moore",
            "Hello, is the walnut dining table still available?",
        ),
        ("repair", "Grace Hill", "Chair repair"),
        ("loose", "Grace Hill", "Chair repair"),
    ] {
        app.get(format!("/admin/inbox?q={search}"))
            .acting_as(&editor)
            .await
            .assert_inertia()
            .equals("submissions.total", 1)
            .equals("submissions.data.0.name", name)
            .equals("submissions.data.0.summary", summary);
    }

    app.get("/admin/inbox?q=walnut%20grace")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("submissions.total", 0);
}

#[laravel::test]
async fn the_inbox_sorts_by_name_email_and_oldest_first(app: Application) {
    let editor = editor().await;
    message("Ada", "zed@example.com", "Contact").await;
    app.travel(1.minutes());
    message("Grace", "amy@example.com", "Contact").await;
    let names = async |query: &str| -> Vec<String> {
        app.get(format!("/admin/inbox{query}"))
            .acting_as(&editor)
            .await
            .assert_inertia()
            .prop("submissions.data")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["name"].as_str().unwrap().to_owned())
            .collect()
    };

    assert_eq!(names("?sort=name&direction=desc").await, ["Grace", "Ada"]);
    assert_eq!(names("?sort=email&direction=asc").await, ["Grace", "Ada"]);
    assert_eq!(names("?sort=email&direction=desc").await, ["Ada", "Grace"]);
    assert_eq!(names("?sort=created_at&direction=asc").await, ["Ada", "Grace"]);
}

#[laravel::test]
async fn a_message_shows_its_page_language_and_newsletter_success(app: Application) {
    let editor = editor().await;
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&std::collections::BTreeMap::from([(
        "title".to_owned(),
        std::collections::BTreeMap::from([("en".to_owned(), "Contact us".to_owned())]),
    )]))
    .await
    .unwrap();
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    let submission = create!(Submission::factory() {
        page_id: Some(page.id),
        locale: Some("fr".to_owned()),
        metadata: Some(json!({
            "guests": { "label": "Guests", "value": 4, "position": 1 },
            "blank": { "label": "Blank", "value": "", "position": 2 },
            "unlabelled": { "label": "", "value": "hidden", "position": 3 },
            "newsletter": { "provider": "buttondown", "status": "synced", "error": "", "at": "x" },
        })),
    })
    .await
    .unwrap();
    let unknown = create!(Submission::factory() {
        metadata: Some(json!({ "newsletter": { "provider": "pigeon", "status": "pending" } })),
    })
    .await
    .unwrap();

    app.get(format!("/admin/inbox/{}", submission.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("submission.page", json!({ "id": page.id, "title": "Contact us" }))
        .equals("submission.locale", "FR")
        .satisfies::<Vec<Value>>("details", |details| {
            details
                .iter()
                .any(|row| row["label"] == "Guests" && row["value"] == "4")
                && !details
                    .iter()
                    .any(|row| row["label"] == "Blank" || row["value"] == "hidden")
        })
        .equals(
            "newsletter",
            json!({ "color": "green", "icon": "check", "label": "Added to Buttondown", "error": "", "failed": false }),
        );
    app.get(format!("/admin/inbox/{}", unknown.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("newsletter.label", "Waiting to be added to your list");
}

#[laravel::test]
async fn the_csv_export_names_the_page_each_message_came_from(app: Application) {
    let editor = editor().await;
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&std::collections::BTreeMap::from([(
        "title".to_owned(),
        std::collections::BTreeMap::from([("en".to_owned(), "Contact us".to_owned())]),
    )]))
    .await
    .unwrap();
    for topic in ["Sales", "Support"] {
        create!(Submission::factory() {
            page_id: Some(page.id),
            name: Some(topic.to_owned()),
            metadata: Some(json!({ "topic": { "label": "Topic", "value": topic, "position": 1 } })),
        })
        .await
        .unwrap();
    }

    let csv = app.get("/admin/inbox/export").acting_as(&editor).await.text();
    let lines: Vec<&str> = csv.trim_end().split('\n').collect();

    assert!(lines[0].ends_with(",Topic,Page,Country"), "{}", lines[0]);
    assert_eq!(lines.len(), 3);
    assert!(lines[1].ends_with(",\"Contact us\","), "{}", lines[1]);
}

#[laravel::test]
async fn unknown_bulk_actions_and_already_deleted_messages_are_handled(app: Application) {
    let editor = editor().await;
    let ada = message("Ada", "ada@example.com", "Contact").await;

    app.post("/admin/inbox/bulk")
        .json(json!({ "action": "archive", "ids": [ada.id] }))
        .acting_as(&editor)
        .await
        .assert_status(422);
    app.delete("/admin/inbox/999999")
        .from("/admin/inbox")
        .acting_as(&editor)
        .await
        .assert_redirect_to("/admin/inbox");
    assert_eq!(Submission::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn messages_can_be_marked_as_replied(app: Application) {
    let viewer = user_with(&["inbox.view"]).await;
    let ada = create!(Submission::factory() {
        name: Some("Ada".to_owned()),
        metadata: Some(json!({ "topic": { "label": "Topic", "value": "Sales", "position": 0 } })),
    })
    .await
    .unwrap();
    let grace = message("Grace", "grace@example.com", "Contact").await;
    let sign_up = create!(Submission::factory() {
        r#type: Submission::NEWSLETTER,
        name: Some("Linus".to_owned()),
    })
    .await
    .unwrap();
    let names = async |status: &str| {
        let list = app
            .get(format!("/admin/inbox?status={status}&sort=name&direction=asc"))
            .acting_as(&viewer)
            .await;
        list.assert_inertia()
            .equals("filters.status", status)
            .prop("submissions.data")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let toggle = async |submission: &Submission| {
        app.post(format!("/admin/inbox/{}/replied", submission.id))
            .acting_as(&viewer)
            .await
            .assert_redirect();
    };
    assert_eq!(names("not-replied").await, ["Ada", "Grace"]);

    toggle(&ada).await;
    let replied = reload(&ada).await;
    assert!(replied.read_at.is_some() && replied.replied_at().is_some());
    assert_eq!(names("replied").await, ["Ada"]);
    assert_eq!(names("not-replied").await, ["Grace"]);
    app.get(format!("/admin/inbox/{}", ada.id))
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("submission.replied_at", replied.replied_at().unwrap())
        .equals("details.1.label", "Topic");

    toggle(&ada).await;
    assert_eq!(reload(&ada).await.metadata, ada.metadata);
    toggle(&sign_up).await;
    assert!(reload(&sign_up).await.replied_at().is_none());

    toggle(&ada).await;
    let mark_all = async || {
        toast(
            &app.post("/admin/inbox/bulk")
                .json(json!({ "action": "replied", "ids": [ada.id, grace.id, sign_up.id] }))
                .acting_as(&viewer)
                .await,
        )
    };
    assert_eq!(mark_all().await, "1 message marked as replied.");
    assert_eq!(mark_all().await, "None of the selected messages needed a reply.");
    assert!(names("not-replied").await.is_empty());
}

#[laravel::test]
async fn a_message_leads_to_the_newer_and_the_older_one(app: Application) {
    let editor = editor().await;
    let mut sent = Vec::new();
    for (name, days) in [("Oldest", 3), ("Middle", 1), ("Same day", 1), ("Newest", 0)] {
        sent.push(
            create!(Submission::factory() {
                name: Some(name.to_owned()),
                created_at: laravel::now() - (days * 24).hours(),
            })
            .await
            .unwrap(),
        );
    }
    let address = |index: usize| json!(format!("/admin/inbox/{}", sent[index].id));

    for (index, newer, older) in [
        (0, address(1), Value::Null),
        (1, address(2), address(0)),
        (2, address(3), address(1)),
        (3, Value::Null, address(2)),
    ] {
        app.get(format!("/admin/inbox/{}", sent[index].id))
            .acting_as(&editor)
            .await
            .assert_inertia()
            .equals("newer", newer)
            .equals("older", older);
    }
}
