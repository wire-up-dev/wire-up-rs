use app::jobs::DeliverWebhook;
use app::models::{Activity, HasSlugs, HasTranslations, Page, Role, Submission, User, Webhook, WebhookDelivery};
use app::services::site_settings::SiteSettings;
use app::services::submissions::{self, NewSubmission};
use app::services::webhooks::{self, WebhookEvent};
use laravel::db::Json;
use laravel::http::client;
use laravel::model::create;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

const ENDPOINT: &str = "https://93.184.216.34/hooks/wire-up";

async fn owner() -> User {
    let role = Role::preset("owner").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn webhook(name: &str, events: &[&str], active: bool) -> Webhook {
    create!(Webhook::factory() {
        name: name,
        url: ENDPOINT,
        secret: webhooks::encrypted_secret("whsec_test").unwrap(),
        events: Json(events.iter().map(|event| (*event).to_owned()).collect::<Vec<_>>()),
        active: active,
    })
    .await
    .unwrap()
}

fn toast(response: &TestResponse) -> Value {
    response.session("toast").unwrap().clone()
}

async fn reload(webhook: &Webhook) -> Webhook {
    Webhook::find(webhook.id).await.unwrap().unwrap()
}

async fn deliveries_of(webhook: &Webhook) -> Vec<WebhookDelivery> {
    WebhookDelivery::query()
        .filter(WebhookDelivery::webhook_id.eq(webhook.id))
        .order_by(WebhookDelivery::id.asc())
        .get()
        .await
        .unwrap()
}

#[laravel::test]
async fn adding_a_webhook_shows_its_secret_and_keeps_it_encrypted(app: Application) {
    let owner = owner().await;

    app.post("/admin/settings/webhooks")
        .json(json!({ "name": " ", "url": "http://example.com", "events": [] }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            ("name", "Enter a name."),
            ("url", "Use an address that starts with https://."),
            ("events", "Choose at least one thing to send."),
        ]);
    app.post("/admin/settings/webhooks")
        .json(json!({ "name": "CRM", "url": "https://", "events": ["order.exploded"] }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            ("url", "Enter a valid address."),
            ("events", "Choose from the listed events."),
        ]);
    assert_eq!(Webhook::query().count().await.unwrap(), 0);

    let response = app
        .post("/admin/settings/webhooks")
        .json(json!({
            "name": " Zapier ",
            "url": ENDPOINT,
            "events": ["submission.created", "newsletter.subscribed", "submission.created"],
            "active": true,
        }))
        .acting_as(&owner)
        .await;
    response.assert_redirect();
    let secret: String = serde_json::from_value(response.session("webhook_secret").unwrap().clone()).unwrap();
    assert!(secret.starts_with("whsec_") && secret.len() == 46);

    let saved = Webhook::query().first().await.unwrap().unwrap();
    assert_eq!(saved.name, "Zapier");
    assert_eq!(saved.events.0, ["submission.created", "newsletter.subscribed"]);
    assert_ne!(saved.secret, secret);
    assert_eq!(saved.plain_secret(), secret);

    app.get("/admin/settings/webhooks")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Settings/Webhooks")
        .equals("webhooks.0.name", "Zapier")
        .equals("webhooks.0.events.1.label", "Newsletter sign-up")
        .equals("webhooks.0.secret", secret.as_str())
        .equals(
            "events.0",
            json!({ "value": "submission.created", "label": "Form submitted" }),
        )
        .equals("can_edit", true);

    let viewer = create!(User::factory().role(
        &create!(Role::factory() { key: "viewer", name: "Viewer", abilities: Json(vec!["settings.view".to_owned()]) })
            .await
            .unwrap()
    ) {})
    .await
    .unwrap();
    app.get("/admin/settings/webhooks")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("webhooks.0.secret", Value::Null)
        .equals("can_edit", false);

    assert_eq!(
        Activity::query().first().await.unwrap().unwrap().event,
        "settings.webhook_created"
    );
}

#[laravel::test]
async fn webhooks_can_be_edited_switched_off_rekeyed_and_deleted(app: Application) {
    let owner = owner().await;
    let hook = webhook("CRM", &["submission.created"], true).await;

    let saved = app
        .put(format!("/admin/settings/webhooks/{}", hook.id))
        .json(json!({ "name": "CRM", "url": ENDPOINT, "events": ["submission.created"], "active": true }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&saved)["text"], "Webhook saved.");
    assert_eq!(Activity::query().count().await.unwrap(), 0);

    app.put(format!("/admin/settings/webhooks/{}", hook.id))
        .json(json!({ "name": "Sales CRM", "url": ENDPOINT, "events": ["order.paid"], "active": true }))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(reload(&hook).await.name, "Sales CRM");

    app.post(format!("/admin/settings/webhooks/{}/toggle", hook.id))
        .acting_as(&owner)
        .await;
    assert!(!reload(&hook).await.active);

    let rekeyed = app
        .post(format!("/admin/settings/webhooks/{}/secret", hook.id))
        .acting_as(&owner)
        .await;
    assert_eq!(
        toast(&rekeyed)["text"],
        "New signing secret created. Update it in the app that receives the webhook."
    );
    let secret = reload(&hook).await.plain_secret();
    assert!(secret.starts_with("whsec_") && secret != "whsec_test");

    let deleted = app
        .delete(format!("/admin/settings/webhooks/{}", hook.id))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&deleted)["text"], "Webhook deleted.");
    assert_eq!(Webhook::query().count().await.unwrap(), 0);

    let events: Vec<String> = Activity::query()
        .order_by(Activity::id.asc())
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect();
    assert_eq!(
        events,
        [
            "settings.webhook_updated",
            "settings.webhook_updated",
            "settings.webhook_updated",
            "settings.webhook_deleted",
        ]
    );
}

#[laravel::test]
async fn submissions_are_queued_for_active_subscribed_webhooks(_: Application) {
    let queue = queue::fake();
    let forms = webhook("Forms", &["submission.created"], true).await;
    let newsletter = webhook("Newsletter", &["newsletter.subscribed"], true).await;
    let paused = webhook("Paused", &["submission.created"], false).await;

    let submission = submissions::create(
        NewSubmission {
            r#type: Submission::CONTACT,
            form_name: Some("Contact".to_owned()),
            name: Some("Ada".to_owned()),
            email: Some("ada@example.com".to_owned()),
            message: Some("Hello".to_owned()),
            metadata: Some(json!({ "topic": { "label": "Topic", "value": "Sales", "position": 1 } })),
            locale: Some("en".to_owned()),
            ..NewSubmission::default()
        },
        &[],
    )
    .await
    .unwrap();

    let sent = deliveries_of(&forms).await;
    assert_eq!(sent.len(), 1);
    assert!(deliveries_of(&newsletter).await.is_empty());
    assert!(deliveries_of(&paused).await.is_empty());
    queue.assert_pushed_where::<DeliverWebhook>(|job| job.job().delivery_id == sent[0].id);
    queue.assert_pushed_times::<DeliverWebhook>(1);

    let payload = &sent[0].payload;
    assert_eq!(payload["id"], sent[0].uuid.as_str());
    assert_eq!(payload["event"], "submission.created");
    assert_eq!(payload["site"], laravel::config().app.url.trim_end_matches('/'));
    assert_eq!(payload["data"]["id"], submission.id);
    assert_eq!(payload["data"]["name"], "Ada");
    assert_eq!(
        payload["data"]["fields"],
        json!([{ "label": "Topic", "value": "Sales" }])
    );
    assert!(
        payload["data"]["admin_url"]
            .as_str()
            .unwrap()
            .ends_with(&format!("/admin/inbox/{}", submission.id))
    );

    submissions::create(
        NewSubmission {
            r#type: Submission::NEWSLETTER,
            email: Some("grace@example.com".to_owned()),
            ..NewSubmission::default()
        },
        &[],
    )
    .await
    .unwrap();
    assert_eq!(deliveries_of(&newsletter).await[0].event, "newsletter.subscribed");
    assert_eq!(deliveries_of(&forms).await.len(), 1);
}

#[laravel::test]
async fn deliveries_are_signed_and_recorded(_: Application) {
    let http = client::fake().with(ENDPOINT, client::response().status(200).body("thanks"));
    let hook = webhook("CRM", &["submission.created"], true).await;
    let delivery = webhooks::queue_delivery(&hook, WebhookEvent::SubmissionCreated, json!({ "name": "Ada" }))
        .await
        .unwrap();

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
            webhooks::sign("whsec_test", &format!("{timestamp}.{body}"))
        );

        request.header("x-wire-up-event") == Some("submission.created")
            && request.header("x-wire-up-delivery") == Some(delivery.uuid.as_str())
            && request.header("x-wire-up-signature") == Some(expected.as_str())
            && request.header("user-agent") == Some("Wire Up webhooks")
            && request.header("content-type") == Some("application/json")
            && serde_json::from_str::<Value>(&body).unwrap()["data"]["name"] == "Ada"
    });

    let recorded = WebhookDelivery::find(delivery.id).await.unwrap().unwrap();
    assert!(recorded.succeeded());
    assert_eq!(recorded.attempts, 1);
    assert_eq!(recorded.status_code, Some(200));
    assert_eq!(recorded.response_excerpt.as_deref(), Some("thanks"));
    let hook = reload(&hook).await;
    assert_eq!(hook.last_status, Some(200));
    assert!(hook.last_delivered_at.is_some());
}

#[laravel::test]
async fn the_signature_matches_a_known_hmac(_: Application) {
    assert_eq!(
        webhooks::sign("key", "The quick brown fox jumps over the lazy dog"),
        "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
    );
    assert_eq!(
        webhooks::sign("Jefe", "what do ya want for nothing?"),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
}

#[laravel::test]
async fn failed_deliveries_are_recorded_and_can_be_sent_again(app: Application) {
    let owner = owner().await;
    let http = client::fake().with(ENDPOINT, client::response().status(500).body("down"));
    let hook = webhook("CRM", &["submission.created"], true).await;

    let response = app
        .post(format!("/admin/settings/webhooks/{}/test", hook.id))
        .acting_as(&owner)
        .await;
    let failure = toast(&response);
    assert_eq!(failure["variant"], "danger");
    assert_eq!(
        failure["text"],
        "The test didn’t go through: The endpoint answered with HTTP 500."
    );
    http.assert_sent(|request| request.header("x-wire-up-event") == Some("ping"));

    let delivery = deliveries_of(&hook).await.remove(0);
    assert_eq!(delivery.event, "ping");
    let brand = SiteSettings::current().await.unwrap().brand_name();
    assert_eq!(
        delivery.payload["data"]["message"],
        format!("A test from {brand}. Your webhook is working.")
    );
    assert_eq!(delivery.status_code, Some(500));
    let hook_now = reload(&hook).await;
    assert_eq!(hook_now.last_status, Some(500));
    assert_eq!(
        hook_now.last_error.as_deref(),
        Some("The endpoint answered with HTTP 500.")
    );

    app.get(format!("/admin/settings/webhooks/{}/deliveries", hook.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_json_path("deliveries.0.event", "Test")
        .assert_json_path("deliveries.0.succeeded", false)
        .assert_json_path("deliveries.0.error", "The endpoint answered with HTTP 500.");

    let queue = queue::fake();
    let again = app
        .post(format!("/admin/settings/webhook-deliveries/{}/redeliver", delivery.id))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&again)["text"], "Sent again.");
    let reset = WebhookDelivery::find(delivery.id).await.unwrap().unwrap();
    assert_eq!((reset.attempts, reset.status_code, reset.error), (0, None, None));
    queue.assert_pushed_where::<DeliverWebhook>(|job| job.job().delivery_id == delivery.id);
}

#[laravel::test]
async fn private_addresses_are_never_called(_: Application) {
    let http = client::fake();
    let hook = create!(Webhook::factory() {
        url: "https://127.0.0.1/hook",
        secret: webhooks::encrypted_secret("whsec_test").unwrap(),
    })
    .await
    .unwrap();
    let delivery = create!(WebhookDelivery {
        uuid: "6f1c5c1e-0000-4000-8000-000000000001",
        webhook_id: hook.id,
        event: "submission.created",
        attempts: 0,
        payload: json!({}),
    })
    .await
    .unwrap();

    assert!(
        DeliverWebhook::dispatch_sync(DeliverWebhook {
            delivery_id: delivery.id,
        })
        .await
        .is_err()
    );

    http.assert_nothing_sent();
    let recorded = WebhookDelivery::find(delivery.id).await.unwrap().unwrap();
    assert_eq!(
        recorded.error.as_deref(),
        Some("The address points to a private network, so it was not called.")
    );
    let failed = Activity::query().first().await.unwrap().unwrap();
    assert_eq!(failed.event, "system.webhook_failed");
    assert_eq!(failed.subject_label.as_deref(), Some(hook.name.as_str()));
}

#[laravel::test]
async fn only_the_latest_fifty_deliveries_are_kept(_: Application) {
    let _queue = queue::fake();
    let hook = webhook("CRM", &["submission.created"], true).await;

    for _ in 0..52 {
        webhooks::queue_delivery(&hook, WebhookEvent::SubmissionCreated, json!({}))
            .await
            .unwrap();
    }

    let kept = deliveries_of(&hook).await;
    assert_eq!(kept.len(), 50);
    assert_eq!(WebhookDelivery::query().count().await.unwrap(), 50);
}

#[laravel::test]
async fn event_labels_fall_back_to_the_stored_value(_: Application) {
    assert_eq!(webhooks::label_of("ping").await, "Test");
    assert_eq!(webhooks::label_of("order.lost").await, "order.lost");
}

#[laravel::test]
async fn a_secret_longer_than_a_block_is_hashed_first(_: Application) {
    assert_eq!(
        webhooks::sign(&"k".repeat(100), "payload"),
        "d1f7df739bab9a7fe462c212b3057053056af9cc307e5f9d64122aaaf148e9fe"
    );
}

#[laravel::test]
async fn a_test_that_cannot_be_delivered_is_logged_and_recorded(_: Application) {
    let logs = support::capture_logs();
    let http = client::fake();
    let hook = create!(Webhook::factory() {
        url: "https://127.0.0.1/hook",
        secret: webhooks::encrypted_secret("whsec_test").unwrap(),
    })
    .await
    .unwrap();

    let delivery = webhooks::test(&hook).await.unwrap();

    http.assert_nothing_sent();
    assert_eq!(delivery.event, "ping");
    assert_eq!(
        delivery.error.as_deref(),
        Some("The address points to a private network, so it was not called.")
    );
    assert_eq!(logs.lines_containing("webhook test did not go through").len(), 1);
}

async fn titled_page(title: &str) -> Page {
    let page = Page::factory().published().create().await.unwrap();
    page.store_translations(&std::collections::BTreeMap::from([(
        "title".to_owned(),
        std::collections::BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )]))
    .await
    .unwrap();

    page
}

async fn page_payload(page_id: i64) -> Value {
    let mut submission = Submission::factory().create().await.unwrap();
    submission.page_id = Some(page_id);
    submission.locale = Some("en".to_owned());

    webhooks::submission_data(&submission).await.unwrap()["page"].clone()
}

#[laravel::test]
async fn a_submission_names_the_page_it_came_from(_: Application) {
    let home = titled_page("Welcome").await;
    home.set_slugs().await.unwrap();
    app::services::settings::set([("home_page_id".to_owned(), json!(home.id))])
        .await
        .unwrap();
    let draft = titled_page("Unlinked").await;
    let site = laravel::config().app.url.trim_end_matches('/').to_owned();

    assert_eq!(
        page_payload(home.id).await,
        json!({ "id": home.id, "title": "Welcome", "url": format!("{site}/") })
    );
    assert_eq!(
        page_payload(draft.id).await,
        json!({ "id": draft.id, "title": "Unlinked", "url": null })
    );
    assert_eq!(page_payload(i64::MAX).await, Value::Null);
}

#[laravel::test]
async fn webhook_names_and_addresses_are_checked(app: Application) {
    let owner = owner().await;

    app.post("/admin/settings/webhooks")
        .json(json!({ "name": "n".repeat(101), "url": "", "events": ["order.paid"] }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            ("name", "Keep the name under 100 characters."),
            ("url", "Enter the address to send to."),
        ]);
    app.post("/admin/settings/webhooks")
        .json(json!({ "name": "CRM", "url": format!("https://example.com/{}", "a".repeat(2000)), "events": ["order.paid"] }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("url", "The address is too long.")]);
    assert_eq!(Webhook::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn a_delivered_test_is_confirmed_and_dated_in_the_list(app: Application) {
    let owner = owner().await;
    let _http = client::fake().with(ENDPOINT, client::response().status(204));
    let hook = webhook("CRM", &["submission.created"], true).await;

    let response = app
        .post(format!("/admin/settings/webhooks/{}/test", hook.id))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&response)["text"], "Test delivered.");
    assert_eq!(toast(&response)["variant"], "success");

    app.get("/admin/settings/webhooks")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("webhooks.0.last_status", 204)
        .satisfies("webhooks.0.last_delivered_at", |at: String| {
            at.len() == 25 && at.contains('T')
        });
}

#[laravel::test]
async fn deleting_a_webhook_that_is_already_gone_changes_nothing(app: Application) {
    let owner = owner().await;

    let deleted = app.delete("/admin/settings/webhooks/999999").acting_as(&owner).await;

    assert_eq!(toast(&deleted)["text"], "Webhook deleted.");
    assert_eq!(Activity::query().count().await.unwrap(), 0);
}

async fn pending_delivery(hook: &Webhook) -> WebhookDelivery {
    create!(WebhookDelivery {
        uuid: laravel::str::uuid().to_string(),
        webhook_id: hook.id,
        event: "submission.created",
        attempts: 0,
        payload: json!({}),
    })
    .await
    .unwrap()
}

#[laravel::test]
async fn the_last_delivery_attempt_gives_up(app: Application) {
    let http = client::fake().with(ENDPOINT, client::response().status(502));
    let hook = webhook("CRM", &["submission.created"], true).await;
    let delivery = pending_delivery(&hook).await;

    app.job(DeliverWebhook {
        delivery_id: delivery.id,
    })
    .attempt(5)
    .await
    .assert_failed();

    http.assert_sent_count(1);
    let recorded = WebhookDelivery::find(delivery.id).await.unwrap().unwrap();
    assert_eq!(recorded.status_code, Some(502));
    assert_eq!(recorded.error.as_deref(), Some("The endpoint answered with HTTP 502."));
}

#[laravel::test]
async fn deliveries_that_are_gone_done_or_unaddressable_are_not_sent(app: Application) {
    let http = client::fake().with(ENDPOINT, client::response().status(200));
    let hook = webhook("CRM", &["submission.created"], true).await;

    app.job(DeliverWebhook { delivery_id: 999_999 })
        .await
        .assert_succeeded();

    let delivered = pending_delivery(&hook).await;
    app.job(DeliverWebhook {
        delivery_id: delivered.id,
    })
    .await
    .assert_succeeded();
    app.job(DeliverWebhook {
        delivery_id: delivered.id,
    })
    .await
    .assert_succeeded();
    http.assert_sent_count(1);
    assert_eq!(WebhookDelivery::find(delivered.id).await.unwrap().unwrap().attempts, 1);

    let broken = create!(Webhook::factory() {
        url: "not a url",
        secret: webhooks::encrypted_secret("whsec_test").unwrap(),
    })
    .await
    .unwrap();
    let delivery = pending_delivery(&broken).await;
    app.job(DeliverWebhook {
        delivery_id: delivery.id,
    })
    .await
    .assert_failed();
    assert_eq!(
        WebhookDelivery::find(delivery.id)
            .await
            .unwrap()
            .unwrap()
            .error
            .as_deref(),
        Some("The URL is not valid.")
    );
}

#[laravel::test]
async fn an_unreachable_endpoint_is_retried_later(app: Application) {
    let _http = client::fake().with(ENDPOINT, client::failed_connection());
    let hook = webhook("CRM", &["submission.created"], true).await;
    let delivery = pending_delivery(&hook).await;

    app.job(DeliverWebhook {
        delivery_id: delivery.id,
    })
    .await
    .assert_released_after(60.seconds());

    let recorded = WebhookDelivery::find(delivery.id).await.unwrap().unwrap();
    assert_eq!(recorded.status_code, None);
    assert!(recorded.error.is_some_and(|error| !error.is_empty()));
    assert!(reload(&hook).await.last_error.is_some());
}

#[laravel::test]
async fn editing_a_webhook_can_switch_it_off_and_keeps_its_secret(app: Application) {
    let owner = owner().await;
    let hook = webhook("CRM", &["submission.created"], true).await;

    app.put(format!("/admin/settings/webhooks/{}", hook.id))
        .json(json!({ "name": "Sales CRM", "url": ENDPOINT, "events": ["submission.created"], "active": false }))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let saved = reload(&hook).await;
    assert_eq!(saved.name, "Sales CRM");
    assert!(!saved.active);
    assert_eq!(saved.plain_secret(), "whsec_test");
}

#[laravel::test]
async fn a_rolled_back_submission_sends_no_webhook(_: Application) {
    let queue = queue::fake();
    let forms = webhook("Forms", &["submission.created"], true).await;

    let rolled_back: laravel::Result<()> = laravel::db::transaction(async |_| {
        submissions::create(
            NewSubmission {
                r#type: Submission::CONTACT,
                name: Some("Ada".to_owned()),
                email: Some("ada@example.com".to_owned()),
                message: Some("Hello".to_owned()),
                ..NewSubmission::default()
            },
            &[],
        )
        .await?;
        Err(laravel::Error::msg("roll back"))
    })
    .await;

    assert!(rolled_back.is_err());
    queue.assert_nothing_pushed();
    assert!(deliveries_of(&forms).await.is_empty());
    assert_eq!(Submission::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn deleting_a_webhook_removes_its_delivery_log(app: Application) {
    let owner = owner().await;
    let hook = webhook("CRM", &["submission.created"], true).await;
    let other = webhook("Other", &["submission.created"], true).await;
    for (target, uuid) in [
        (&hook, "6f1c5c1e-0000-4000-8000-000000000011"),
        (&hook, "6f1c5c1e-0000-4000-8000-000000000012"),
        (&other, "6f1c5c1e-0000-4000-8000-000000000013"),
    ] {
        create!(WebhookDelivery {
            uuid: uuid,
            webhook_id: target.id,
            event: "submission.created",
            attempts: 1,
            payload: json!({}),
        })
        .await
        .unwrap();
    }

    app.delete(format!("/admin/settings/webhooks/{}", hook.id))
        .acting_as(&owner)
        .await;

    assert!(deliveries_of(&hook).await.is_empty());
    assert_eq!(deliveries_of(&other).await.len(), 1);
}
