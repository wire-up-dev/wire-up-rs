use std::collections::BTreeMap;

use app::jobs::{DeliverWebhook, PostSubmissionToSlack, SubscribeToNewsletter};
use app::localization;
use app::models::behaviours::{BlockInput, HasBlocks};
use app::models::{Block, HasSlugs, HasTranslations, Locale, Page, Role, Submission, User, Webhook, WebhookDelivery};
use app::services::newsletter::{self, Outcome};
use app::services::site_forms;
use app::services::site_settings::SiteSettings;
use app::services::submissions::{self, NewSubmission, SubmissionAutoReply, SubmissionReceived};
use app::services::webhooks;
use app::services::{settings, turnstile};
use laravel::db::Json;
use laravel::http::client;
use laravel::mail;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Map, Value, json};

use crate::support::{self, ipv6_neighbour};

async fn page_with(block_type: &str, content: Value) -> (Page, Block) {
    let page = Page::factory().published().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Contact".to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: block_type.to_owned(),
        content: content.as_object().cloned().unwrap_or_default(),
    }])
    .await
    .unwrap();
    let block = Block::query().latest(Block::id).first().await.unwrap().unwrap();

    (page, block)
}

fn contact_content(overrides: Value) -> Value {
    let mut content = app::blocks::BlockType::ContactForm.default_content();
    content["recipient"] = json!("owner@acme.test, not-an-email");
    content["fieldOrder"] = json!(["name", "email", "message", "topic"]);
    content["customFields"] = json!([
        { "id": "topic", "label": { "en": "Topic" }, "type": "select", "required": true, "options": "Sales\nSupport", "column": "left" },
        { "id": "agree", "label": { "en": "I agree" }, "type": "checkbox", "required": false, "column": "left" },
    ]);
    for (key, value) in overrides.as_object().unwrap() {
        content[key] = value.clone();
    }

    content
}

fn submission(started: &str, overrides: Value) -> Map<String, Value> {
    let mut form = json!({
        "_form": "",
        "_started": started,
        "_locale": "en",
        "website": "",
        "name": "Ada Lovelace",
        "email": "ada@example.com",
        "message": "Hello\nthere",
        "custom[topic]": "Support",
        "custom[agree]": "1",
    });
    for (key, value) in overrides.as_object().unwrap() {
        form[key] = value.clone();
    }

    form.as_object().cloned().unwrap()
}

async fn send(app: &Application, block: &Block, mut form: Map<String, Value>) -> String {
    form.insert("_form".to_owned(), json!(format!("form-{}", block.id)));

    app.post(format!("/forms/{}", block.id))
        .from("/contact")
        .form(form)
        .follow_redirects()
        .await
        .text()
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

#[laravel::test]
async fn the_contact_form_renders_its_fields_and_spam_checks(app: Application) {
    let (_, block) = page_with("contact-form", contact_content(json!({ "layout": "split" }))).await;

    let html = app.get("/contact").await.assert_ok().text();

    assert!(html.contains(&format!(r#"action="/forms/{}""#, block.id)));
    assert!(html.contains(&format!(r#"id="form-{}""#, block.id)));
    assert!(html.contains(r#"name="custom[topic]""#));
    assert!(html.contains(r#"<option value="Support">Support</option>"#));
    assert!(html.contains(r#"name="website""#));
    assert!(html.contains(r#"name="_started""#));
    assert!(html.contains("Please choose…"));
    assert!(!html.contains("owner@acme.test"));
    assert!(!html.contains("data-turnstile"));
}

#[laravel::test]
async fn forms_post_to_the_visitors_language(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    save(json!({ "ui_translations": { "fr": { "Thanks for signing up!": "Merci !" } } })).await;
    let (mut page, block) = page_with("newsletter", json!({})).await;
    update!(page {
        metadata: Some(json!({ "published_locales": ["en", "fr"] }))
    })
    .await
    .unwrap();
    page.set_slugs().await.unwrap();
    let address = format!("/fr/{}", localization::with_locale("fr", page.slug()).await.unwrap());
    let action = format!("/fr/forms/{}", block.id);

    app.get(&address)
        .await
        .assert_ok()
        .assert_see_html(&format!(r#"action="{action}""#));
    let started = site_forms::started_token();
    app.travel(5.seconds());
    app.post(&action)
        .from(&address)
        .follow_redirects()
        .form([("email", "ana@example.com"), ("_started", started.as_str())])
        .await
        .assert_ok()
        .assert_see("Merci !");
}

#[laravel::test]
async fn a_contact_submission_is_stored_mailed_and_confirmed(app: Application) {
    let mail = mail::fake();
    let queue = queue::fake();
    save(json!({ "slack_webhook_url": "https://hooks.slack.com/services/T/B/x" })).await;
    let (page, block) = page_with("contact-form", contact_content(json!({ "formName": "Sales" }))).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    let response = app
        .post(format!("/forms/{}", block.id))
        .from("/contact")
        .header("cf-ipcountry", "ca")
        .form(submission(&started, json!({ "_form": format!("form-{}", block.id) })))
        .await;
    response.assert_redirect_to(format!("/contact#form-{}", block.id));

    let stored = Submission::query().first().await.unwrap().unwrap();
    assert_eq!(stored.r#type, "contact");
    assert_eq!(stored.page_id, Some(page.id));
    assert_eq!(stored.block_id, Some(block.id));
    assert_eq!(stored.form_name.as_deref(), Some("Sales"));
    assert_eq!(stored.message.as_deref(), Some("Hello\nthere"));
    assert_eq!(stored.phone, None);
    assert_eq!(stored.country.as_deref(), Some("CA"));
    assert_eq!(stored.locale.as_deref(), Some("en"));
    assert_eq!(
        stored.metadata,
        Some(json!({
            "topic": { "label": "Topic", "value": "Support", "position": 0 },
            "agree": { "label": "I agree", "value": true, "position": 1 },
        }))
    );

    mail.assert_queued_where::<SubmissionReceived>(|email| {
        email.to().iter().map(|address| address.email()).collect::<Vec<_>>() == ["owner@acme.test"]
            && email.subject() == "New submission from Sales"
            && email.reply_to().first().map(|address| address.email()) == Some("ada@example.com")
            && email
                .html()
                .is_some_and(|html| html.contains("Support") && html.contains("I agree"))
    });
    mail.assert_not_sent::<SubmissionAutoReply>();
    queue.assert_pushed_where::<PostSubmissionToSlack>(|job| job.job().submission_id == stored.id);

    let html = send(&app, &block, submission(&started, json!({ "name": "Grace" }))).await;
    assert!(html.contains("Thanks, your message has been sent."));
    assert!(!html.contains(r#"name="custom[topic]""#));
    assert!(
        !app.get("/contact")
            .await
            .text()
            .contains("Thanks, your message has been sent.")
    );
}

#[laravel::test]
async fn one_contact_submission_reaches_the_inbox_email_auto_reply_webhook_and_slack(app: Application) {
    let slack_url = "https://93.184.216.34/services/T/B/x";
    let webhook_url = "https://93.184.216.34/hooks/crm";
    let mail = mail::fake();
    let queue = queue::fake();
    let http = client::fake()
        .with(slack_url, client::response().status(200).body("ok"))
        .with(webhook_url, client::response().status(200).body("thanks"));
    settings::update([
        ("mail_host".to_owned(), json!("smtp.acme.test")),
        ("mail_username".to_owned(), json!("postmaster")),
        ("mail_password".to_owned(), json!("secret-12345678")),
        ("mail_from_address".to_owned(), json!("owner@acme.test")),
        ("slack_webhook_url".to_owned(), json!(slack_url)),
    ])
    .await
    .unwrap();
    let hook = create!(Webhook::factory() {
        name: "CRM",
        url: webhook_url,
        secret: webhooks::encrypted_secret("whsec_gate").unwrap(),
        events: Json(vec!["submission.created".to_owned()]),
        active: true,
    })
    .await
    .unwrap();
    let (_, block) = page_with(
        "contact-form",
        contact_content(json!({
            "formName": "Sales",
            "autoReply": true,
            "autoReplySubject": { "en": "We got it" },
            "autoReplyMessage": { "en": "<p>Talk soon.</p>" },
        })),
    )
    .await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    let html = send(&app, &block, submission(&started, json!({}))).await;
    assert!(html.contains("Thanks, your message has been sent."));

    let stored = Submission::query().first().await.unwrap().unwrap();
    let owner = create!(User::factory().role(&Role::preset("owner").await.unwrap()) {})
        .await
        .unwrap();
    app.get("/admin/inbox")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Inbox/Index")
        .equals("submissions.data.0.name", "Ada Lovelace");

    mail.assert_queued_where::<SubmissionReceived>(|email| {
        email.to().iter().any(|address| address.email() == "owner@acme.test")
            && email.subject() == "New submission from Sales"
    });
    mail.assert_queued_where::<SubmissionAutoReply>(|email| {
        email.to().first().map(|address| address.email()) == Some("ada@example.com") && email.subject() == "We got it"
    });

    let delivery = WebhookDelivery::query()
        .filter(WebhookDelivery::webhook_id.eq(hook.id))
        .first()
        .await
        .unwrap()
        .unwrap();
    queue.assert_pushed_where::<PostSubmissionToSlack>(|job| job.job().submission_id == stored.id);
    queue.assert_pushed_where::<DeliverWebhook>(|job| job.job().delivery_id == delivery.id);
    drop(queue);

    PostSubmissionToSlack::dispatch_sync(PostSubmissionToSlack {
        submission_id: stored.id,
    })
    .await
    .unwrap();
    http.assert_sent(|request| {
        request.url() == slack_url
            && serde_json::from_slice::<Value>(request.body()).unwrap()["text"] == "New submission from Sales"
    });

    DeliverWebhook::dispatch_sync(DeliverWebhook {
        delivery_id: delivery.id,
    })
    .await
    .unwrap();
    http.assert_sent(|request| {
        let timestamp = request.header("x-wire-up-timestamp").unwrap_or_default();
        let body = String::from_utf8_lossy(request.body()).to_string();
        let expected = format!(
            "sha256={}",
            webhooks::sign("whsec_gate", &format!("{timestamp}.{body}"))
        );

        request.url() == webhook_url
            && request.header("x-wire-up-event") == Some("submission.created")
            && request.header("x-wire-up-signature") == Some(expected.as_str())
            && serde_json::from_str::<Value>(&body).unwrap()["data"]["email"] == "ada@example.com"
    });
    assert!(WebhookDelivery::find(delivery.id).await.unwrap().unwrap().succeeded());
}

#[laravel::test]
async fn invalid_submissions_come_back_to_their_own_form(app: Application) {
    let mail = mail::fake();
    let (_, block) = page_with("contact-form", contact_content(json!({}))).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    let html = send(
        &app,
        &block,
        submission(
            &started,
            json!({
                "name": " ",
                "email": "not-an-email",
                "message": "x".repeat(5001),
                "custom[topic]": "Gossip",
            }),
        ),
    )
    .await;
    assert!(html.contains("Enter your name."));
    assert!(html.contains("Enter a valid email address, such as name@example.com."));
    assert!(html.contains("Use 5000 characters or fewer."));
    assert!(html.contains("Choose an option from the list."));
    assert!(html.contains(r#"value="not-an-email""#));
    assert!(!html.contains("custom.topic"));
    assert_eq!(Submission::query().count().await.unwrap(), 0);
    mail.assert_nothing_sent();
}

#[laravel::test]
async fn addresses_in_one_ipv6_network_share_the_form_limit(app: Application) {
    let (_, block) = page_with("contact-form", contact_content(json!({}))).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    for host in 0..7 {
        app.post(format!("/forms/{}", block.id))
            .from("/contact")
            .form(submission(&started, json!({})))
            .with_ip(ipv6_neighbour(host))
            .await;
    }

    assert_eq!(Submission::query().count().await.unwrap(), 5);
}

#[laravel::test]
async fn bots_and_floods_are_turned_away(app: Application) {
    let (_, block) = page_with("contact-form", contact_content(json!({}))).await;
    let action = format!("/forms/{}", block.id);

    assert!(
        send(&app, &block, submission(&site_forms::started_token(), json!({})))
            .await
            .contains("Sorry, your message could not be sent. Please try again.")
    );

    let started = site_forms::started_token();
    app.travel(5.seconds());
    app.post(&action)
        .from("/contact")
        .form(submission(&started, json!({ "website": "https://spam.example" })))
        .await;
    app.post(&action)
        .from("/contact")
        .form(submission(&started, json!({ "_started": "forged" })))
        .await;
    assert_eq!(Submission::query().count().await.unwrap(), 0);

    for _ in 0..5 {
        app.post(&action)
            .from("/contact")
            .form(submission(&started, json!({})))
            .await;
    }
    assert!(
        send(&app, &block, submission(&started, json!({})))
            .await
            .contains("Too many attempts. Please wait a moment and try again.")
    );
    assert_eq!(Submission::query().count().await.unwrap(), 5);

    app.post("/forms/999999")
        .form(submission(&started, json!({})))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn turnstile_blocks_failed_challenges_but_not_outages(app: Application) {
    let _mail = mail::fake();
    save(json!({ "turnstile_site_key": "site-key", "turnstile_secret_key": "secret-key" })).await;
    let settings = SiteSettings::current().await.unwrap();
    let (_, block) = page_with("contact-form", contact_content(json!({}))).await;

    assert!(
        app.get("/contact")
            .await
            .text()
            .contains(r#"data-turnstile data-sitekey="site-key""#)
    );

    let logs = support::capture_logs();
    let _http = client::fake().with(
        turnstile::VERIFY_URL,
        client::sequence()
            .push(client::response().json(json!({ "success": false })))
            .push(client::response().status(503))
            .push(client::failed_connection()),
    );
    assert!(!turnstile::verify(&settings, "token", "1.2.3.4").await);
    assert!(!turnstile::verify(&settings, "", "1.2.3.4").await);
    assert!(turnstile::verify(&settings, "token", "1.2.3.4").await);
    let outage = logs.lines_containing("Turnstile answered with a server error");
    assert_eq!(outage.len(), 1);
    assert!(outage[0].contains("status=503"), "{}", outage[0]);
    assert!(turnstile::verify(&settings, "token", "1.2.3.4").await);
    assert_eq!(logs.lines_containing("Turnstile could not be reached").len(), 1);

    let started = site_forms::started_token();
    app.travel(5.seconds());
    assert!(
        send(
            &app,
            &block,
            submission(&started, json!({ "cf-turnstile-response": "" }))
        )
        .await
        .contains("Please confirm you’re human and try again.")
    );
    assert_eq!(Submission::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn auto_replies_need_mail_and_are_throttled_per_address(app: Application) {
    let mail = mail::fake();
    save(json!({
        "mail_host": "smtp.acme.test",
        "mail_username": "postmaster",
        "mail_password": "secret-12345678",
        "mail_from_address": "owner@acme.test",
        "contact_email": "hello@acme.test",
    }))
    .await;
    let (_, block) = page_with(
        "contact-form",
        contact_content(json!({
            "autoReply": true,
            "autoReplySubject": { "en": "We got it" },
            "autoReplyMessage": { "en": "<p>Talk soon.</p><script>alert(1)</script>" },
        })),
    )
    .await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    for _ in 0..4 {
        app.post(format!("/forms/{}", block.id))
            .from("/contact")
            .form(submission(&started, json!({ "email": "ADA@example.com " })))
            .await;
    }

    assert_eq!(Submission::query().count().await.unwrap(), 4);
    mail.assert_queued_times::<SubmissionAutoReply>(3);
    mail.assert_queued_where::<SubmissionAutoReply>(|email| {
        email.to().first().map(|address| address.email()) == Some("ada@example.com")
            && email.subject() == "We got it"
            && email.reply_to().first().map(|address| address.email()) == Some("hello@acme.test")
            && email
                .html()
                .is_some_and(|html| html.contains("Talk soon.") && !html.contains("<script"))
    });
    mail.assert_queued_where::<SubmissionReceived>(|email| {
        email.to().iter().any(|address| address.email() == "owner@acme.test")
    });
}

#[laravel::test]
async fn recipients_fall_back_to_the_contact_email(_: Application) {
    let content = json!({ "recipient": "nobody, ,also-bad" });
    save(json!({ "contact_email": "hello@acme.test" })).await;

    assert_eq!(
        site_forms::recipients(&content, &SiteSettings::current().await.unwrap()),
        ["hello@acme.test"]
    );
    assert_eq!(
        site_forms::recipients(
            &json!({ "recipient": "a@acme.test\nb@acme.test" }),
            &SiteSettings::current().await.unwrap()
        ),
        ["a@acme.test", "b@acme.test"]
    );
}

#[laravel::test]
async fn nothing_is_sent_to_the_sample_address_of_a_new_install(_: Application) {
    assert_eq!(laravel::config().mail.from.email(), "hello@example.com");

    let recipients = site_forms::recipients(&json!({}), &SiteSettings::current().await.unwrap());

    assert!(recipients.is_empty(), "{recipients:?}");
}

#[laravel::test]
async fn slack_gets_the_rows_and_message_escaped(_: Application) {
    let submission = Submission::factory()
        .state(|submission, _| {
            submission
                .form_name(Some("Sales".to_owned()))
                .name(Some("Ada <b>".to_owned()))
                .phone(Some("555 | 1234".to_owned()))
                .message(Some("Line one\nLine & two".to_owned()))
        })
        .create()
        .await
        .unwrap();

    let payload = submissions::slack_payload(&submission).await;

    assert_eq!(payload["text"], "New submission from Sales");
    assert_eq!(payload["blocks"][0]["text"]["text"], "New submission from Sales");
    assert!(
        payload["blocks"][1]["text"]["text"]
            .as_str()
            .unwrap()
            .contains("*Name:* Ada &lt;b&gt;\n")
    );
    assert!(
        payload["blocks"][1]["text"]["text"]
            .as_str()
            .unwrap()
            .contains("*Phone:* 555 / 1234")
    );
    assert_eq!(payload["blocks"][2]["text"]["text"], ">Line one\n>Line &amp; two");
    assert!(
        payload["blocks"][3]["elements"][0]["url"]
            .as_str()
            .unwrap()
            .ends_with(&format!("/admin/inbox/{}", submission.id))
    );
}

#[laravel::test]
async fn newsletter_sign_ups_are_kept_and_pushed_to_the_provider(app: Application) {
    let mail = mail::fake();
    let queue = queue::fake();
    let (_, block) = page_with("newsletter", json!({ "askName": true, "buttonText": { "en": "Join" } })).await;

    let html = app.get("/contact").await.text();
    assert!(html.contains(">Join</button>"));
    assert!(html.contains(r#"name="name""#));

    let started = site_forms::started_token();
    app.travel(5.seconds());
    assert!(
        send(&app, &block, submission(&started, json!({ "email": "" })))
            .await
            .contains("Enter your email address.")
    );

    let html = send(
        &app,
        &block,
        submission(&started, json!({ "name": " Ada ", "email": "ada@example.com" })),
    )
    .await;
    assert!(html.contains("Thanks for signing up!"));
    let stored = Submission::query().first().await.unwrap().unwrap();
    assert_eq!(stored.r#type, "newsletter");
    assert_eq!(stored.name.as_deref(), Some("Ada"));
    assert_eq!(stored.metadata, None);
    queue.assert_nothing_pushed();
    mail.assert_nothing_sent();

    save(json!({ "newsletter_provider": "buttondown", "newsletter_api_key": "key-1234" })).await;
    app.post(format!("/forms/{}", block.id))
        .from("/contact")
        .form(submission(&started, json!({ "email": "grace@example.com" })))
        .await;
    let pending = Submission::query()
        .filter(Submission::email.eq("grace@example.com"))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(pending.newsletter_status(), Some("pending"));
    queue.assert_pushed_where::<SubscribeToNewsletter>(|job| job.job().submission_id == pending.id);
}

#[laravel::test]
async fn the_newsletter_job_syncs_retries_and_gives_up(_: Application) {
    save(
        json!({ "newsletter_provider": "mailchimp", "newsletter_api_key": "abc-us21", "newsletter_list_id": "list1" }),
    )
    .await;
    let settings = SiteSettings::current().await.unwrap();
    let submission = Submission::factory()
        .state(|submission, _| {
            submission
                .r#type("newsletter")
                .email(Some("ada@example.com".to_owned()))
                .metadata(Some(
                    json!({ "newsletter": { "provider": "mailchimp", "status": "pending" } }),
                ))
        })
        .create()
        .await
        .unwrap();
    let http = client::fake()
        .with(
            "https://us21.api.mailchimp.com/3.0/lists/list1/members/*",
            client::sequence()
                .push(client::response().status(503))
                .push(
                    client::response()
                        .status(400)
                        .json(json!({ "detail": "Invalid list." })),
                )
                .push(client::response().json(json!({ "id": "x" }))),
        )
        .with(
            "https://api.buttondown.com/v1/subscribers",
            client::response()
                .status(400)
                .json(json!({ "code": "email_already_exists" })),
        );

    SubscribeToNewsletter::dispatch_sync(SubscribeToNewsletter {
        submission_id: submission.id,
    })
    .await
    .unwrap();
    let retrying = Submission::find(submission.id).await.unwrap().unwrap();
    assert_eq!(retrying.newsletter_status(), Some("retrying"));
    assert_eq!(
        retrying.metadata.unwrap()["newsletter"]["error"],
        "The service answered with HTTP 503."
    );

    assert!(
        SubscribeToNewsletter::dispatch_sync(SubscribeToNewsletter {
            submission_id: submission.id
        })
        .await
        .is_err()
    );
    let failed = Submission::find(submission.id).await.unwrap().unwrap();
    assert_eq!(failed.newsletter_status(), Some("failed"));
    assert_eq!(failed.metadata.unwrap()["newsletter"]["error"], "Invalid list.");

    SubscribeToNewsletter::dispatch_sync(SubscribeToNewsletter {
        submission_id: submission.id,
    })
    .await
    .unwrap();
    assert_eq!(
        Submission::find(submission.id)
            .await
            .unwrap()
            .unwrap()
            .newsletter_status(),
        Some("synced")
    );
    http.assert_sent(|request| {
        request
            .url()
            .ends_with(&format!("/members/{}", hex_md5("ada@example.com")))
            && request
                .json::<Value>()
                .is_ok_and(|body| body["status_if_new"] == "pending")
    });

    save(json!({ "newsletter_provider": "buttondown" })).await;
    let settings_now = SiteSettings::current().await.unwrap();
    assert_eq!(
        newsletter::subscribe(&settings_now, "ada@example.com", None, None).await,
        Outcome::Synced
    );
    assert_eq!(newsletter::provider(&settings), Some("mailchimp"));
}

fn hex_md5(value: &str) -> String {
    use md5::{Digest, Md5};

    hex::encode(Md5::digest(value.as_bytes()))
}

#[laravel::test]
async fn newsletter_sign_ups_send_each_provider_its_own_fields(_: Application) {
    let unconnected = SiteSettings::current().await.unwrap();
    assert_eq!(
        newsletter::subscribe(&unconnected, "ada@example.com", Some("Ada"), None).await,
        Outcome::Failed {
            message: "No newsletter service is connected.".to_owned(),
            retryable: false,
        }
    );

    let http = client::fake()
        .with(
            "https://us21.api.mailchimp.com/3.0/lists/list1/members/*",
            client::response().json(json!({})),
        )
        .with(
            "https://api.buttondown.com/v1/subscribers",
            client::response().json(json!({})),
        )
        .with(
            "https://api.kit.com/v4/subscribers",
            client::sequence().push(client::response().json(json!({}))).push(
                client::response()
                    .status(422)
                    .json(json!({ "errors": ["Email is invalid."] })),
            ),
        )
        .with(
            "https://api.kit.com/v4/forms/form9/subscribers",
            client::response().json(json!({})),
        );

    save(
        json!({ "newsletter_provider": "mailchimp", "newsletter_api_key": "abc-us21", "newsletter_list_id": "list1" }),
    )
    .await;
    let mailchimp = SiteSettings::current().await.unwrap();
    assert_eq!(
        newsletter::subscribe(&mailchimp, "ada@example.com", Some("Ada"), Some("1.2.3.4")).await,
        Outcome::Synced
    );
    http.assert_sent(|request| {
        request.url().contains("api.mailchimp.com")
            && request
                .json::<Value>()
                .is_ok_and(|body| body["merge_fields"] == json!({ "FNAME": "Ada" }) && body["ip_signup"] == "1.2.3.4")
    });
    assert_eq!(
        newsletter::subscribe(&mailchimp, "anon@example.com", None, None).await,
        Outcome::Synced
    );
    http.assert_sent(|request| {
        request.url().contains("api.mailchimp.com")
            && request.json::<Value>().is_ok_and(|body| {
                body["email_address"] == "anon@example.com"
                    && body.get("merge_fields").is_none()
                    && body.get("ip_signup").is_none()
            })
    });

    save(json!({ "newsletter_provider": "buttondown", "newsletter_api_key": "key-1234", "newsletter_double_opt_in": false }))
        .await;
    let buttondown = SiteSettings::current().await.unwrap();
    assert_eq!(
        newsletter::subscribe(&buttondown, "grace@example.com", Some("Grace"), Some("5.6.7.8")).await,
        Outcome::Synced
    );
    http.assert_sent(|request| {
        request.url().contains("api.buttondown.com")
            && request.json::<Value>().is_ok_and(|body| {
                body["type"] == "regular"
                    && body["metadata"] == json!({ "first_name": "Grace" })
                    && body["ip_address"] == "5.6.7.8"
            })
    });

    save(json!({ "newsletter_provider": "kit", "newsletter_api_key": "kit-key", "newsletter_list_id": "form9" })).await;
    let kit = SiteSettings::current().await.unwrap();
    assert_eq!(
        newsletter::subscribe(&kit, "linus@example.com", Some("Linus"), None).await,
        Outcome::Synced
    );
    http.assert_sent(|request| {
        request.url() == "https://api.kit.com/v4/subscribers"
            && request.json::<Value>().is_ok_and(|body| body["first_name"] == "Linus")
    });
    http.assert_sent(|request| {
        request.url() == "https://api.kit.com/v4/forms/form9/subscribers"
            && request
                .json::<Value>()
                .is_ok_and(|body| body == json!({ "email_address": "linus@example.com" }))
    });

    assert_eq!(
        newsletter::subscribe(&kit, "bad@example.com", None, None).await,
        Outcome::Failed {
            message: "Email is invalid.".to_owned(),
            retryable: false,
        }
    );
    assert_eq!(
        http.sent()
            .iter()
            .filter(|request| request.url().ends_with("/forms/form9/subscribers"))
            .count(),
        1
    );
}

#[laravel::test]
async fn an_unreachable_newsletter_service_is_retried(_: Application) {
    save(json!({ "newsletter_provider": "buttondown", "newsletter_api_key": "key-1234" })).await;
    let settings = SiteSettings::current().await.unwrap();
    let _http = client::fake().with("https://api.buttondown.com/v1/subscribers", client::failed_connection());

    let Outcome::Failed { message, retryable } = newsletter::subscribe(&settings, "ada@example.com", None, None).await
    else {
        panic!("an unreachable service cannot sync");
    };

    assert!(retryable);
    assert!(!message.is_empty());
}

#[laravel::test]
async fn form_fields_prefer_labels_then_placeholders_for_their_names(_app: Application) {
    let content = json!({
        "fieldOrder": ["email", "fax", "name", "message"],
        "fields": {
            "name": { "label": { "en": "Your name" } },
            "email": { "placeholder": { "en": "you@example.com" } },
        },
        "customFields": [{ "id": "size", "type": "number" }, { "type": "text" }],
    });

    let fields: Vec<_> = site_forms::builtin_fields(&content)
        .await
        .into_iter()
        .map(|field| (field.key, field.label, field.aria, field.placeholder))
        .collect();
    let custom = site_forms::custom_fields(&content).await;

    assert_eq!(
        fields,
        vec![
            (
                "email".to_owned(),
                String::new(),
                "you@example.com".to_owned(),
                "you@example.com".to_owned()
            ),
            (
                "name".to_owned(),
                "Your name".to_owned(),
                "Your name".to_owned(),
                String::new()
            ),
            (
                "message".to_owned(),
                "Message".to_owned(),
                "Message".to_owned(),
                String::new()
            ),
        ]
    );
    assert_eq!(custom.len(), 1);
    assert_eq!((custom[0].label.as_str(), custom[0].aria.as_str()), ("", "Field"));
    assert_eq!(
        site_forms::custom_metadata(&custom, &BTreeMap::from([("size".to_owned(), json!(42))])),
        json!({ "size": { "label": "", "value": 42, "position": 0 } })
    );

    let settings = SiteSettings::current().await.unwrap();
    let newsletter = site_forms::newsletter_data(
        3,
        &json!({ "successMessage": { "en": "<p>See you soon</p>" } }),
        &settings,
    )
    .await;
    assert_eq!(newsletter["success"], "<p>See you soon</p>");
}

#[laravel::test]
async fn bare_submissions_list_only_filled_fields(_: Application) {
    let mail = mail::fake();
    let bare = submissions::create(
        NewSubmission {
            r#type: Submission::CONTACT,
            metadata: Some(json!({
                "agree": { "label": "Agree", "value": false, "position": 0 },
                "count": { "label": "Count", "value": 3, "position": 1 },
                "nameless": { "label": "", "value": "x", "position": 2 },
                "gone": { "label": "Gone", "value": null, "position": 3 },
            })),
            ..NewSubmission::default()
        },
        &["owner@acme.test".to_owned()],
    )
    .await
    .unwrap();

    assert_eq!(
        submissions::rows(&bare).await,
        vec![
            ("Agree".to_owned(), "No".to_owned()),
            ("Count".to_owned(), "3".to_owned())
        ]
    );
    mail.assert_queued_where::<SubmissionReceived>(|email| email.reply_to().is_empty());

    let empty = Submission::factory()
        .state(|submission, _| {
            submission
                .name(None::<String>)
                .email(None::<String>)
                .message(None::<String>)
        })
        .create()
        .await
        .unwrap();
    let payload = submissions::slack_payload(&empty).await;
    assert_eq!(payload["blocks"].as_array().unwrap().len(), 2);
    assert_eq!(payload["blocks"][1]["type"], "actions");

    submissions::mark_newsletter(&empty, "mailchimp", "failed", Some("Rejected"))
        .await
        .unwrap();
    let marked = Submission::find(empty.id).await.unwrap().unwrap();
    assert_eq!(marked.metadata.unwrap()["newsletter"]["error"], "Rejected");
}

#[laravel::test]
async fn auto_replies_fall_back_to_a_standard_subject_and_message(_: Application) {
    let mail = mail::fake();
    save(json!({
        "mail_host": "smtp.acme.test",
        "mail_username": "postmaster",
        "mail_password": "secret-12345678",
        "mail_from_address": "owner@acme.test",
    }))
    .await;
    let (_, quiet) = page_with("contact-form", contact_content(json!({}))).await;
    let (_, replying) = page_with("contact-form", contact_content(json!({ "autoReply": true }))).await;
    let send = async |block_id: Option<i64>, email: &str| {
        submissions::create(
            NewSubmission {
                block_id,
                r#type: Submission::CONTACT,
                email: Some(email.to_owned()),
                ..NewSubmission::default()
            },
            &[],
        )
        .await
        .unwrap();
    };

    send(None, "first@example.com").await;
    send(Some(quiet.id), "second@example.com").await;
    mail.assert_queued_times::<SubmissionAutoReply>(0);

    send(Some(replying.id), "third@example.com").await;
    mail.assert_queued_where::<SubmissionAutoReply>(|email| {
        email.subject() == "Thanks for your message"
            && email.reply_to().is_empty()
            && email
                .html()
                .is_some_and(|html| html.contains("We got your message and will reply soon."))
    });
}

fn detailed_content() -> Value {
    let mut content = app::blocks::BlockType::ContactForm.default_content();
    content["fieldOrder"] = json!(["name", "email", "phone", "subject", "message"]);
    content["fields"] = json!({ "phone": { "required": true } });
    content["customFields"] = json!([
        { "id": "guests", "label": { "en": "Guests" }, "type": "number", "required": true },
        { "id": "terms", "label": { "en": "Terms" }, "type": "checkbox", "required": true },
        { "id": "notes", "label": { "en": "Notes" }, "type": "text", "required": false },
    ]);

    content
}

#[laravel::test]
async fn phone_subject_numbers_and_required_checkboxes_are_checked(app: Application) {
    let _mail = mail::fake();
    let (_, block) = page_with("contact-form", detailed_content()).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    let html = send(
        &app,
        &block,
        submission(
            &started,
            json!({ "_locale": "zz", "phone": "", "subject": "Booking", "custom[guests]": "many", "custom[notes]": "" }),
        ),
    )
    .await;

    assert!(html.contains("Enter your phone number."), "phone");
    assert!(html.contains("Enter a number."), "guests");
    assert!(html.contains("Tick this box to continue."), "terms");
    assert!(!html.contains("The Notes field"), "notes");
    assert!(!html.contains("The Subject field"), "subject");
    assert_eq!(Submission::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn numbers_sent_as_json_are_accepted(app: Application) {
    let _mail = mail::fake();
    let (_, block) = page_with("contact-form", detailed_content()).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    app.post(format!("/forms/{}", block.id))
        .from("/contact")
        .json(json!({
            "_started": started,
            "website": "",
            "name": "Ada",
            "email": "ada@example.com",
            "phone": "555",
            "subject": "Booking",
            "message": "Hello",
            "custom": { "guests": 4, "terms": true },
        }))
        .await
        .assert_redirect();

    let stored = Submission::query().sole().await.unwrap();
    assert_eq!(stored.phone.as_deref(), Some("555"));
    assert_eq!(stored.subject.as_deref(), Some("Booking"));
    assert_eq!(stored.metadata.unwrap()["guests"]["value"], json!(4));
}

#[laravel::test]
async fn only_form_blocks_take_submissions_and_newsletter_details_are_checked(app: Application) {
    let (_, block) = page_with("newsletter", json!({ "askName": true })).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());
    let html = send(
        &app,
        &block,
        submission(&started, json!({ "name": "N".repeat(101), "email": "nope" })),
    )
    .await;
    assert!(html.contains("Use 100 characters or fewer."), "name");
    assert!(
        html.contains("Enter a valid email address, such as name@example.com."),
        "email"
    );

    let html = send(
        &app,
        &block,
        submission(&started, json!({ "email": format!("{}@example.com", "a".repeat(250)) })),
    )
    .await;
    assert!(html.contains("Use 255 characters or fewer."), "long email");

    let (_, text) = page_with("rich-text", json!({})).await;
    app.post(format!("/forms/{}", text.id))
        .form(submission(&started, json!({})))
        .await
        .assert_not_found();
    assert_eq!(Submission::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn submission_alerts_skip_slack_without_a_webhook_and_report_a_refusal(app: Application) {
    let slack_url = "https://93.184.216.34/services/T/B/forms";
    let submission = Submission::factory().create().await.unwrap();
    let http = client::fake().with(slack_url, client::response().status(500));

    app.job(PostSubmissionToSlack {
        submission_id: submission.id,
    })
    .await
    .assert_succeeded();
    http.assert_nothing_sent();

    save(json!({ "slack_webhook_url": slack_url })).await;
    let error = PostSubmissionToSlack::dispatch_sync(PostSubmissionToSlack {
        submission_id: submission.id,
    })
    .await
    .unwrap_err();

    assert!(error.to_string().starts_with("Slack webhook failed: "));
    http.assert_sent_count(1);
}

#[laravel::test]
async fn the_newsletter_job_leaves_missing_addressless_and_synced_submissions_alone(app: Application) {
    save(json!({ "newsletter_provider": "buttondown", "newsletter_api_key": "key-1234" })).await;
    let http = client::fake().prevent_stray_requests();
    let addressless = Submission::factory()
        .state(|submission, _| submission.r#type("newsletter").email(None::<String>))
        .create()
        .await
        .unwrap();
    let synced = Submission::factory()
        .state(|submission, _| {
            submission.r#type("newsletter").metadata(Some(
                json!({ "newsletter": { "provider": "buttondown", "status": "synced" } }),
            ))
        })
        .create()
        .await
        .unwrap();

    for submission_id in [999_999, addressless.id, synced.id] {
        app.job(SubscribeToNewsletter { submission_id })
            .await
            .assert_succeeded();
    }

    http.assert_nothing_sent();
    assert_eq!(Submission::find(addressless.id).await.unwrap().unwrap().metadata, None);
}

#[laravel::test]
async fn a_contact_message_goes_through_once_cloudflare_accepts_the_token(app: Application) {
    let _mail = mail::fake();
    let _queue = queue::fake();
    save(json!({ "turnstile_site_key": "site-key", "turnstile_secret_key": " secret-key " })).await;
    let (_, block) = page_with("contact-form", contact_content(json!({}))).await;
    let http = client::fake().with(
        turnstile::VERIFY_URL,
        client::response().json(json!({ "success": true })),
    );
    let started = site_forms::started_token();
    app.travel(5.seconds());

    send(
        &app,
        &block,
        submission(&started, json!({ "cf-turnstile-response": "good-token" })),
    )
    .await;

    assert_eq!(Submission::query().count().await.unwrap(), 1);
    let asked = http.sent();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].data(),
        json!({ "secret": "secret-key", "response": "good-token", "remoteip": "127.0.0.1" })
    );
}

#[laravel::test]
async fn links_a_visitor_types_reach_the_inbox_email_as_plain_text(app: Application) {
    let mail = mail::fake();
    let _queue = queue::fake();
    let (_, block) = page_with("contact-form", contact_content(json!({ "formName": "Sales" }))).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    app.post(format!("/forms/{}", block.id))
        .from("/contact")
        .form(submission(
            &started,
            json!({
                "_form": format!("form-{}", block.id),
                "name": "Ada <a href=\"https://evil.example\">x</a>",
                "message": "See <img src=\"https://evil.example/p.png\"> <b>Bold</b>",
            }),
        ))
        .await
        .assert_redirect();

    mail.assert_queued_where::<SubmissionReceived>(|email| {
        email.html().is_some_and(|html| {
            !html.contains(r#"href="https://evil.example""#)
                && !html.contains(r#"src="https://evil.example"#)
                && !html.contains("<b>Bold</b>")
                && html.contains("&lt;img")
        })
    });
}

async fn mailchimp_sign_up(double_opt_in: bool) -> Submission {
    save(json!({
        "newsletter_provider": "mailchimp",
        "newsletter_api_key": "abc-us21",
        "newsletter_list_id": "list1",
        "newsletter_double_opt_in": double_opt_in,
    }))
    .await;

    Submission::factory()
        .state(|submission, _| {
            submission
                .r#type("newsletter")
                .email(Some("ada@example.com".to_owned()))
                .metadata(Some(
                    json!({ "newsletter": { "provider": "mailchimp", "status": "pending" } }),
                ))
        })
        .create()
        .await
        .unwrap()
}

#[laravel::test]
async fn an_outage_is_retried_with_growing_pauses_then_recorded_as_failed(app: Application) {
    let submission = mailchimp_sign_up(true).await;
    let _http = client::fake().with(
        "https://us21.api.mailchimp.com/3.0/lists/list1/members/*",
        client::response().status(503),
    );
    let job = || SubscribeToNewsletter {
        submission_id: submission.id,
    };

    app.job(job()).attempt(1).await.assert_released_after(60.seconds());
    app.job(job()).attempt(2).await.assert_released_after(300.seconds());
    app.job(job()).attempt(4).await.assert_released_after(3600.seconds());
    app.job(job()).attempt(5).await.assert_failed();

    let failed = Submission::find(submission.id).await.unwrap().unwrap();
    assert_eq!(failed.newsletter_status(), Some("failed"));
    assert_eq!(
        failed.metadata.unwrap()["newsletter"]["error"],
        "The service answered with HTTP 503."
    );
}

#[laravel::test]
async fn mailchimp_subscribes_straight_away_when_confirmation_is_off(app: Application) {
    let submission = mailchimp_sign_up(false).await;
    let http = client::fake().with(
        "https://us21.api.mailchimp.com/3.0/lists/list1/members/*",
        client::response().json(json!({ "id": "x" })),
    );

    app.job(SubscribeToNewsletter {
        submission_id: submission.id,
    })
    .await
    .assert_succeeded();

    http.assert_sent(|request| {
        request
            .json::<Value>()
            .is_ok_and(|body| body["status_if_new"] == "subscribed")
    });
}

fn form_html(html: &str) -> &str {
    let start = html.find("<form").unwrap();
    let end = html[start..].find("</form>").unwrap();

    &html[start..start + end]
}

fn in_order(html: &str, labels: &[&str]) -> bool {
    let mut from = 0;
    labels
        .iter()
        .all(|label| match html[from..].find(&format!(">{label}")) {
            Some(found) => {
                from += found + 1;
                true
            }
            None => false,
        })
}

#[laravel::test]
async fn split_forms_fill_each_column_by_the_fields_choice(app: Application) {
    let mut content = app::blocks::BlockType::ContactForm.default_content();
    content["layout"] = json!("split");
    content["fields"]["name"]["column"] = json!("left");
    content["fields"]["email"]["column"] = json!("right");
    content["fields"]["message"]["column"] = json!("left");
    page_with("contact-form", content).await;

    let html = app.get("/contact").await.assert_ok().text();

    assert!(
        in_order(form_html(&html), &["Name", "Message", "Email"]),
        "{}",
        form_html(&html)
    );
    assert!(!in_order(form_html(&html), &["Name", "Email", "Message"]));
}

#[laravel::test]
async fn a_custom_field_can_come_before_the_built_in_ones(app: Application) {
    let mut content = app::blocks::BlockType::ContactForm.default_content();
    content["fieldOrder"] = json!(["ref", "name", "email", "message"]);
    content["customFields"] = json!([
        { "id": "ref", "label": { "en": "Reference code" }, "type": "text", "required": false, "options": "" },
    ]);
    page_with("contact-form", content).await;

    let html = app.get("/contact").await.assert_ok().text();

    assert!(
        in_order(form_html(&html), &["Reference code", "Name", "Email", "Message"]),
        "{}",
        form_html(&html)
    );
}

#[laravel::test]
async fn each_queued_job_reads_the_settings_saved_since_the_last_one(app: Application) {
    save(json!({ "newsletter_provider": "buttondown", "newsletter_api_key": "first-key" })).await;
    let http = client::fake().with(
        "https://api.buttondown.com/v1/subscribers",
        client::response().json(json!({ "id": "x" })),
    );
    let sign_up = |email: &'static str| async move {
        Submission::factory()
            .state(move |submission, _| {
                submission
                    .r#type("newsletter")
                    .email(Some(email.to_owned()))
                    .metadata(Some(
                        json!({ "newsletter": { "provider": "buttondown", "status": "pending" } }),
                    ))
            })
            .create()
            .await
            .unwrap()
    };

    let first = sign_up("ada@example.com").await;
    app.job(SubscribeToNewsletter {
        submission_id: first.id,
    })
    .await
    .assert_succeeded();
    save(json!({ "newsletter_api_key": "second-key" })).await;
    let second = sign_up("grace@example.com").await;
    app.job(SubscribeToNewsletter {
        submission_id: second.id,
    })
    .await
    .assert_succeeded();

    http.assert_sent(|request| {
        request.header("authorization") == Some("Token first-key")
            && request
                .json::<Value>()
                .is_ok_and(|body| body["email_address"] == "ada@example.com")
    });
    http.assert_sent(|request| {
        request.header("authorization") == Some("Token second-key")
            && request
                .json::<Value>()
                .is_ok_and(|body| body["email_address"] == "grace@example.com")
    });
}

fn app_without_a_sender() -> Application {
    app::testing::configure()
        .with_config(|config, _| config.mail.from = mail::Address::new(""))
        .create()
}

#[laravel::test(app = app_without_a_sender)]
async fn a_submission_with_nowhere_to_go_is_still_kept(app: Application) {
    let mail = mail::fake();
    let (_, block) = page_with("contact-form", contact_content(json!({ "recipient": "" }))).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    send(&app, &block, submission(&started, json!({}))).await;

    assert_eq!(Submission::query().count().await.unwrap(), 1);
    mail.assert_not_sent::<SubmissionReceived>();
    mail.assert_queued_times::<SubmissionReceived>(0);
}

#[laravel::test]
async fn the_auto_reply_speaks_the_visitors_language_and_never_repeats_their_words(app: Application) {
    laravel::model::update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    let mail = mail::fake();
    save(json!({
        "mail_host": "smtp.acme.test",
        "mail_username": "postmaster",
        "mail_password": "secret-12345678",
        "mail_from_address": "owner@acme.test",
    }))
    .await;
    let (_, block) = page_with(
        "contact-form",
        contact_content(json!({
            "autoReply": true,
            "autoReplySubject": { "en": "We got it", "fr": "Bien reçu" },
            "autoReplyMessage": { "en": "<p>Talk soon.</p>", "fr": "<p>À bientôt.</p>" },
        })),
    )
    .await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    send(
        &app,
        &block,
        submission(
            &started,
            json!({ "_locale": "fr", "name": "Spammy Sender", "message": "Buy cheap pills at spam.example" }),
        ),
    )
    .await;

    mail.assert_queued_times::<SubmissionAutoReply>(1);
    mail.assert_queued_where::<SubmissionAutoReply>(|email| {
        email.subject() == "Bien reçu"
            && email.html().is_some_and(|html| {
                html.contains("À bientôt.") && !html.contains("Spammy Sender") && !html.contains("spam.example")
            })
            && email
                .text()
                .is_none_or(|text| !text.contains("Spammy Sender") && !text.contains("spam.example"))
    });
}

#[laravel::test]
async fn slack_hears_about_a_submission_even_with_nobody_to_email(_: Application) {
    let mail = mail::fake();
    let queue = queue::fake();
    save(json!({ "slack_webhook_url": "https://hooks.slack.com/services/T/B/x" })).await;

    submissions::create(
        NewSubmission {
            r#type: Submission::CONTACT,
            email: Some("ada@example.com".to_owned()),
            ..NewSubmission::default()
        },
        &[],
    )
    .await
    .unwrap();

    queue.assert_pushed_times::<PostSubmissionToSlack>(1);
    mail.assert_queued_times::<SubmissionReceived>(0);
}

#[laravel::test]
async fn a_submission_keeps_its_form_only_while_the_block_exists(_: Application) {
    let (_, block) = page_with("contact-form", contact_content(json!({}))).await;
    let submit = async || {
        submissions::create(
            NewSubmission {
                block_id: Some(block.id),
                r#type: Submission::CONTACT,
                email: Some("ada@example.com".to_owned()),
                ..NewSubmission::default()
            },
            &[],
        )
        .await
        .unwrap()
    };

    assert_eq!(submit().await.block_id, Some(block.id));
    Block::query().filter(Block::id.eq(block.id)).delete().await.unwrap();
    let orphan = submit().await;

    assert_eq!(orphan.block_id, None);
    assert_eq!(Submission::query().count().await.unwrap(), 2);
}

#[laravel::test]
async fn the_message_email_shows_the_time_where_the_site_is(app: Application) {
    app.travel_to("2026-12-28T20:00:00Z".parse::<Timestamp>().unwrap());
    let submission = Submission::factory().create().await.unwrap();

    for (zone, expected) in [
        (json!("America/New_York"), "Received Dec 28, 2026, 3:00 PM<"),
        (Value::Null, "Received Dec 28, 2026, 8:00 PM UTC<"),
    ] {
        save(json!({ "booking_timezone": zone })).await;
        let settings = SiteSettings::current().await.unwrap();
        let mail = mail::fake();
        mail::send(SubmissionReceived::new(&submission, &["owner@acme.test".to_owned()], &settings).await)
            .await
            .unwrap();
        mail.assert_sent_where::<SubmissionReceived>(|email| email.html().is_some_and(|html| html.contains(expected)));
    }
}

#[laravel::test]
async fn empty_fields_name_what_is_missing_and_keep_an_older_translation(app: Application) {
    let _mail = mail::fake();
    let mut content = contact_content(json!({}));
    content["fieldOrder"] = json!(["name", "email", "subject", "message", "topic", "size"]);
    content["fields"] = json!({
        "name": { "required": true, "label": { "en": "Company" } },
        "email": { "required": true, "label": { "en": "Where can we write to you?" } },
        "subject": { "required": true },
        "message": { "required": true },
    });
    content["customFields"].as_array_mut().unwrap().push(
        json!({ "id": "size", "label": { "en": "How big is it?" }, "type": "text", "required": true, "column": "left" }),
    );
    let (_, block) = page_with("contact-form", content).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());
    let empty = submission(
        &started,
        json!({ "name": "", "email": "", "subject": "", "message": "", "custom[topic]": "", "custom[size]": "" }),
    );

    let html = send(&app, &block, empty.clone()).await;
    for message in [
        "Fill in “Company”.",
        "Enter your email address.",
        "Enter a subject.",
        "Enter a message.",
        "Choose an option for “Topic”.",
        "Fill in “How big is it?”.",
    ] {
        assert!(html.contains(message), "{message}");
    }

    save(json!({ "ui_translations": { "en": {
        "The :attribute field is required.": "We need :attribute.",
        "Enter a subject.": "Tell us the subject.",
    } } }))
    .await;
    let html = send(&app, &block, empty).await;
    for message in ["We need Company.", "Tell us the subject.", "We need Topic."] {
        assert!(html.contains(message), "{message}");
    }
    assert!(!html.contains("Enter a message."));
}

#[laravel::test]
async fn wrong_values_say_what_to_enter_and_keep_an_older_translation(app: Application) {
    let _mail = mail::fake();
    let mut content = contact_content(json!({}));
    content["fieldOrder"] = json!(["name", "email", "message", "guests"]);
    content["customFields"].as_array_mut().unwrap().push(
        json!({ "id": "guests", "label": { "en": "Guests" }, "type": "number", "required": false, "column": "left" }),
    );
    let (_, block) = page_with("contact-form", content).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());
    let wrong = submission(
        &started,
        json!({ "name": "Ana", "email": "ana", "message": "x".repeat(5001), "custom[guests]": "many" }),
    );

    let html = send(&app, &block, wrong.clone()).await;
    for message in [
        "Enter a valid email address, such as name@example.com.",
        "Use 5000 characters or fewer.",
        "Enter a number.",
    ] {
        assert!(html.contains(message), "{message}");
    }

    save(json!({ "ui_translations": { "en": {
        "The :attribute field must be a valid email address.": "Check :attribute.",
        "The :attribute field must not be greater than :max characters.": "Keep :attribute under :max.",
        "Enter a number.": "Digits only.",
    } } }))
    .await;
    let html = send(&app, &block, wrong).await;
    for message in ["Check Email.", "Keep Message under 5000.", "Digits only."] {
        assert!(html.contains(message), "{message}");
    }
}
