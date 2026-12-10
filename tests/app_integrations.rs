use app::http::handlers::app_integrations;
use app::models::{Role, Setting, User};
use app::services::{settings, turnstile};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const MAILCHIMP_KEY: &str = "0123456789abcdef0123456789abcdef-us21";

async fn owner() -> User {
    let role = Role::preset("owner").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn toast(response: &TestResponse) -> Value {
    response.session("toast").unwrap().clone()
}

async fn stored(key: &str) -> Option<Value> {
    Setting::query()
        .filter(Setting::key.eq(key))
        .first()
        .await
        .unwrap()
        .and_then(|setting| setting.value)
}

async fn saved(key: &str) -> Value {
    settings::uncached(&[key]).await.unwrap()[key].clone()
}

#[laravel::test]
async fn keys_are_required_kept_when_blank_and_cleared_on_disconnect(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/integrations/pexels")
        .json(json!({ "key": " " }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("key", "Enter your Pexels API key.")]);

    let connected = app
        .put("/admin/settings/integrations/pexels")
        .json(json!({ "key": " pexels-secret-1234 " }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&connected)["text"], "Pexels connected.");
    assert_eq!(saved("pexels_api_key").await, "pexels-secret-1234");
    assert_ne!(stored("pexels_api_key").await, Some(json!("pexels-secret-1234")));

    app.put("/admin/settings/integrations/pexels")
        .json(json!({ "key": "" }))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(saved("pexels_api_key").await, "pexels-secret-1234");

    app.put("/admin/settings/integrations/google-maps")
        .json(json!({ "key": "maps-key-9876" }))
        .acting_as(&owner)
        .await
        .assert_redirect();

    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Settings/Integrations")
        .equals("cards.pexels", json!({ "connected": true, "hint": "…1234" }))
        .equals("cards.google_maps.hint", "…9876")
        .equals("cards.slack.connected", false);

    let disconnected = app
        .delete("/admin/settings/integrations/pexels")
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&disconnected)["text"], "Disconnected.");
    assert_eq!(saved("pexels_api_key").await, "");
    assert_eq!(saved("google_maps_api_key").await, "maps-key-9876");
}

#[laravel::test]
async fn slack_takes_only_incoming_webhook_urls(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/integrations/slack")
        .json(json!({ "slack_webhook_url": "" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("slack_webhook_url", "Enter your Slack webhook URL.")]);
    app.put("/admin/settings/integrations/slack")
        .json(json!({ "slack_webhook_url": "https://example.com/hook" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[(
            "slack_webhook_url",
            "Enter a valid Slack incoming webhook URL, like https://hooks.slack.com/services/…",
        )]);

    let connected = app
        .put("/admin/settings/integrations/slack")
        .json(json!({ "slack_webhook_url": "https://hooks.slack.com/services/T0/B0/wxyz" }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&connected)["text"], "Slack connected.");

    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals(
            "cards.slack",
            json!({ "connected": true, "hint": "https://hooks.slack.com/services/…wxyz" }),
        );
}

#[laravel::test]
async fn the_slack_test_reports_what_slack_said(_: Application) {
    let accepted = "https://93.184.216.34/services/ok";
    let rejected = "https://93.184.216.34/services/gone";
    let http = client::fake()
        .with(accepted, client::response().status(200).body("ok"))
        .with(rejected, client::response().status(404).body("no_service"));

    assert_eq!(
        app_integrations::slack_test(accepted, "Acme").await,
        Ok("Test message posted to Slack.".to_owned())
    );
    http.assert_sent(|request| {
        serde_json::from_slice::<Value>(request.body()).unwrap()["text"]
            == "Test message from Acme. Your Slack notifications are working."
    });
    assert_eq!(
        app_integrations::slack_test(rejected, "Acme").await,
        Err("Slack rejected the webhook: no_service".to_owned())
    );
    assert_eq!(
        app_integrations::slack_test("https://127.0.0.1/hook", "Acme").await,
        Err("Could not reach Slack: For security, only public internet addresses can be fetched.".to_owned())
    );
}

#[laravel::test]
async fn turnstile_keys_are_checked_and_tested_with_cloudflare(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/integrations/turnstile")
        .json(json!({ "turnstile_site_key": "", "turnstile_secret_key": "has spaces" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            ("turnstile_site_key", "Enter the site key."),
            (
                "turnstile_secret_key",
                "Paste the secret key exactly as Cloudflare shows it.",
            ),
        ]);

    let connected = app
        .put("/admin/settings/integrations/turnstile")
        .json(json!({ "turnstile_site_key": "0x4AAAsite", "turnstile_secret_key": "0x4AAAsecret" }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&connected)["text"], "Cloudflare Turnstile connected.");
    assert_eq!(saved("turnstile_site_key").await, "0x4AAAsite");

    let _http = client::fake().with(
        turnstile::VERIFY_URL,
        client::response().json(json!({ "success": false, "error-codes": ["invalid-input-secret"] })),
    );
    let tested = app
        .post("/admin/settings/integrations/turnstile/test")
        .json(json!({ "turnstile_site_key": "0x4AAAsite", "turnstile_secret_key": "" }))
        .acting_as(&owner)
        .await;
    assert_eq!(
        toast(&tested),
        json!({ "id": toast(&tested)["id"], "text": "Cloudflare doesn’t recognise this secret key.", "variant": "danger", "duration": null })
    );

    let _http = client::fake().with(
        turnstile::VERIFY_URL,
        client::response().json(json!({ "success": false, "error-codes": ["invalid-input-response"] })),
    );
    assert_eq!(
        app_integrations::turnstile_test("0x4AAAsecret").await,
        Ok("Cloudflare accepted the secret key.".to_owned())
    );
}

#[laravel::test]
async fn newsletter_settings_follow_each_service(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/integrations/newsletter")
        .json(json!({ "newsletter_provider": "mailchimp", "newsletter_api_key": "abc", "newsletter_list_id": "" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            (
                "newsletter_api_key",
                "Paste the whole Mailchimp API key, including the part after the dash.",
            ),
            ("newsletter_list_id", "Enter the audience ID."),
        ]);
    app.put("/admin/settings/integrations/newsletter")
        .json(json!({ "newsletter_provider": "kit", "newsletter_api_key": "kit key", "newsletter_list_id": "12-3" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            ("newsletter_api_key", "Paste the API key exactly as Kit shows it."),
            ("newsletter_list_id", "Paste the ID exactly as Kit shows it."),
        ]);

    let connected = app
        .put("/admin/settings/integrations/newsletter")
        .json(json!({
            "newsletter_provider": "mailchimp",
            "newsletter_api_key": MAILCHIMP_KEY,
            "newsletter_list_id": "list1",
            "newsletter_double_opt_in": false,
        }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&connected)["text"], "Mailchimp connected.");
    assert_eq!(saved("newsletter_double_opt_in").await, false);

    app.put("/admin/settings/integrations/newsletter")
        .json(json!({ "newsletter_provider": "mailchimp", "newsletter_api_key": "", "newsletter_list_id": "list2" }))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(saved("newsletter_api_key").await, MAILCHIMP_KEY);
    assert_eq!(saved("newsletter_list_id").await, "list2");

    app.put("/admin/settings/integrations/newsletter")
        .json(json!({ "newsletter_provider": "buttondown", "newsletter_api_key": "" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("newsletter_api_key", "Enter the API key.")]);

    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("cards.newsletter.connected", true)
        .equals("cards.newsletter.provider_name", "Mailchimp")
        .equals("cards.newsletter.saved_provider", "mailchimp")
        .equals("cards.newsletter.hint", "…us21")
        .equals("cards.newsletter.form.list_id", "list2");

    app.delete("/admin/settings/integrations/newsletter")
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(saved("newsletter_provider").await, "");
    assert_eq!(saved("newsletter_api_key").await, "");
}

#[laravel::test]
async fn the_newsletter_test_names_the_list_it_found(_: Application) {
    let _http = client::fake()
        .with(
            "https://us21.api.mailchimp.com/3.0/lists/list1*",
            client::response().json(json!({ "name": "Weekly news" })),
        )
        .with(
            "https://api.kit.com/v4/forms*",
            client::response().json(json!({ "forms": [{ "id": 123, "name": "Main form" }] })),
        )
        .with(
            "https://api.buttondown.com/v1/newsletters",
            client::response()
                .status(401)
                .json(json!({ "detail": "Invalid token." })),
        );

    assert_eq!(
        app_integrations::newsletter_test("mailchimp", MAILCHIMP_KEY, "list1").await,
        Ok("Connected to Weekly news on Mailchimp.".to_owned())
    );
    assert_eq!(
        app_integrations::newsletter_test("kit", "kit-key", "123").await,
        Ok("Connected to Main form on Kit.".to_owned())
    );
    assert_eq!(
        app_integrations::newsletter_test("kit", "kit-key", "999").await,
        Err("Kit has no form with the ID 999.".to_owned())
    );
    assert_eq!(
        app_integrations::newsletter_test("buttondown", "token", "").await,
        Err("Buttondown said: Invalid token.".to_owned())
    );
}

#[laravel::test]
async fn tests_are_limited_to_five_a_minute(app: Application) {
    let owner = owner().await;
    let _http = client::fake().with(
        turnstile::VERIFY_URL,
        client::response().json(json!({ "success": false })),
    );

    for _ in 0..5 {
        let tested = app
            .post("/admin/settings/integrations/turnstile/test")
            .json(json!({ "turnstile_secret_key": "0x4AAAsecret" }))
            .acting_as(&owner)
            .await;
        assert_eq!(toast(&tested)["variant"], "success");
    }
    let limited = app
        .post("/admin/settings/integrations/turnstile/test")
        .json(json!({ "turnstile_secret_key": "0x4AAAsecret" }))
        .acting_as(&owner)
        .await;
    assert_eq!(
        toast(&limited)["text"],
        "That’s a lot of tests. Please wait a moment and try again."
    );
}

#[laravel::test]
async fn custom_code_is_saved_for_the_public_site(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/custom-code")
        .json(json!({ "head_scripts": "x".repeat(50_001), "body_scripts": "" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("head_scripts", "The head code is too long.")]);

    let saved_code = app
        .put("/admin/settings/custom-code")
        .json(json!({ "head_scripts": " <meta name=\"verify\" content=\"1\"> ", "body_scripts": "<script>chat()</script>" }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&saved_code)["text"], "Settings have been updated.");
    assert_eq!(saved("head_scripts").await, "<meta name=\"verify\" content=\"1\">");

    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("cards.custom_code.body_scripts", "<script>chat()</script>");
}
