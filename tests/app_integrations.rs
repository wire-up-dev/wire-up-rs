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
        .json(json!({ "turnstile_site_key": " 0x4AAAsite ", "turnstile_secret_key": "0x4AAAsecret" }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&connected)["text"], "Cloudflare Turnstile connected.");
    assert_eq!(saved("turnstile_site_key").await, "0x4AAAsite");
    let integrations = app.get("/admin/settings/integrations").acting_as(&owner).await;
    assert!(!integrations.text().contains("0x4AAAsecret"));
    integrations
        .assert_inertia()
        .equals("cards.turnstile.connected", true)
        .equals("cards.turnstile.hint", "…cret");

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
        json!({ "id": toast(&tested)["id"], "text": "Cloudflare doesn’t recognize this secret key.", "variant": "danger", "duration": null })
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
    assert_eq!(toast(&saved_code)["text"], "Settings saved.");
    assert_eq!(saved("head_scripts").await, "<meta name=\"verify\" content=\"1\">");

    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("cards.custom_code.body_scripts", "<script>chat()</script>");
}

#[laravel::test]
async fn overlong_keys_and_body_code_are_refused(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/integrations/pexels")
        .json(json!({ "key": "k".repeat(256) }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("key", "The key is too long.")]);
    app.put("/admin/settings/custom-code")
        .json(json!({ "head_scripts": "", "body_scripts": "x".repeat(50_001) }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("body_scripts", "The body code is too long.")]);
    assert_eq!(stored("pexels_api_key").await, None);
    assert_eq!(stored("body_scripts").await, None);
}

#[laravel::test]
async fn a_blank_slack_url_keeps_the_saved_one_and_its_test_is_rate_limited(app: Application) {
    let owner = owner().await;
    let _http = client::fake().with(
        turnstile::VERIFY_URL,
        client::response().json(json!({ "success": true })),
    );

    app.put("/admin/settings/integrations/slack")
        .json(json!({ "slack_webhook_url": "https://hooks.slack.com/services/T0/B0/keep" }))
        .acting_as(&owner)
        .await
        .assert_redirect();
    let kept = app
        .put("/admin/settings/integrations/slack")
        .json(json!({ "slack_webhook_url": " " }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&kept)["text"], "Slack connected.");
    assert_eq!(
        saved("slack_webhook_url").await,
        "https://hooks.slack.com/services/T0/B0/keep"
    );

    for _ in 0..5 {
        app.post("/admin/settings/integrations/turnstile/test")
            .json(json!({ "turnstile_secret_key": "0x4AAAsecret" }))
            .acting_as(&owner)
            .await
            .assert_redirect();
    }
    let limited = app
        .post("/admin/settings/integrations/slack/test")
        .json(json!({ "slack_webhook_url": "" }))
        .acting_as(&owner)
        .await;
    assert_eq!(
        toast(&limited),
        json!({ "id": toast(&limited)["id"], "text": "That’s a lot of tests. Please wait a moment and try again.", "variant": "warning", "duration": null })
    );
}

#[laravel::test]
async fn the_slack_test_posts_to_the_saved_webhook(app: Application) {
    let owner = owner().await;
    let saved_url = "https://93.184.216.34/services/T0/B0/saved";
    settings::update([("slack_webhook_url".to_owned(), json!(saved_url))])
        .await
        .unwrap();
    let http = client::fake()
        .with(saved_url, client::response().status(200).body("ok"))
        .prevent_stray_requests();

    let tested = app
        .post("/admin/settings/integrations/slack/test")
        .json(json!({ "slack_webhook_url": "" }))
        .acting_as(&owner)
        .await;

    assert_eq!(toast(&tested)["text"], "Test message posted to Slack.");
    assert_eq!(toast(&tested)["variant"], "success");
    http.assert_sent_count(1);
    http.assert_sent(|request| request.url() == saved_url);
}

#[laravel::test]
async fn the_slack_test_reports_a_connection_failure(_: Application) {
    let url = "https://93.184.216.34/services/offline";
    let _http = client::fake().with(url, client::failed_connection());

    let reason = app_integrations::slack_test(url, "Acme").await.unwrap_err();

    assert!(reason.starts_with("Could not reach Slack: "), "{reason}");
}

fn service_account(private_key: &str) -> String {
    json!({ "type": "service_account", "client_email": "reports@acme.iam.gserviceaccount.com", "private_key": private_key })
        .to_string()
}

#[laravel::test]
async fn google_analytics_needs_an_id_and_a_property_for_reports(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/integrations/google-analytics")
        .json(json!({ "google_analytics_id": "", "google_analytics_property_id": "", "google_analytics_credentials": service_account("key") }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            (
                "google_analytics_id",
                "Enter your Google Analytics measurement ID.",
            ),
            (
                "google_analytics_property_id",
                "Add the property ID to enable analytics reports.",
            ),
        ]);
    app.post("/admin/settings/integrations/google-analytics/test")
        .json(json!({ "google_analytics_id": "G-ABC123", "google_analytics_property_id": "" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[(
            "google_analytics_property_id",
            "Add the property ID to enable analytics reports.",
        )]);
    assert_eq!(stored("google_analytics_id").await, None);
}

#[laravel::test]
async fn the_google_analytics_test_reports_a_refusal_and_is_rate_limited(app: Application) {
    let owner = owner().await;
    let _http = client::fake().prevent_stray_requests();
    let form = json!({
        "google_analytics_id": "G-ABC123",
        "google_analytics_property_id": "123456789",
        "google_analytics_credentials": service_account("not a private key"),
    });

    for _ in 0..5 {
        let refused = app
            .post("/admin/settings/integrations/google-analytics/test")
            .json(form.clone())
            .acting_as(&owner)
            .await;
        assert_eq!(toast(&refused)["variant"], "danger");
        assert!(
            toast(&refused)["text"]
                .as_str()
                .unwrap()
                .starts_with("Google Analytics refused the test: "),
            "{}",
            toast(&refused)
        );
    }
    let limited = app
        .post("/admin/settings/integrations/google-analytics/test")
        .json(form)
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&limited)["variant"], "warning");
    assert_eq!(stored("google_analytics_property_id").await, None);
}

#[laravel::test]
async fn turnstile_needs_both_keys_and_reports_an_unreachable_cloudflare(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/integrations/turnstile")
        .json(json!({ "turnstile_site_key": "site key!", "turnstile_secret_key": "" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[
            (
                "turnstile_site_key",
                "Paste the site key exactly as Cloudflare shows it.",
            ),
            ("turnstile_secret_key", "Enter the secret key."),
        ]);
    app.post("/admin/settings/integrations/turnstile/test")
        .json(json!({ "turnstile_secret_key": "" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("turnstile_secret_key", "Enter the secret key.")]);
    assert_eq!(stored("turnstile_site_key").await, None);

    let _http = client::fake().with(turnstile::VERIFY_URL, client::failed_connection());
    let reason = app_integrations::turnstile_test("0x4AAAsecret").await.unwrap_err();
    assert!(reason.starts_with("Could not reach Cloudflare: "), "{reason}");
}

#[laravel::test]
async fn newsletter_services_are_chosen_from_the_list_and_kit_needs_a_form(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/integrations/newsletter")
        .json(json!({ "newsletter_provider": "pigeon", "newsletter_api_key": "key" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("newsletter_provider", "Choose a newsletter service.")]);
    app.put("/admin/settings/integrations/newsletter")
        .json(json!({ "newsletter_provider": "kit", "newsletter_api_key": "kit-key", "newsletter_list_id": "" }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("newsletter_list_id", "Enter the form ID.")]);
    assert_eq!(stored("newsletter_provider").await, None);
}

#[laravel::test]
async fn the_newsletter_test_runs_from_the_settings_page(app: Application) {
    let owner = owner().await;
    let http = client::fake().with(
        "https://api.buttondown.com/v1/newsletters",
        client::response().json(json!({ "results": [{ "name": "Acme notes" }] })),
    );

    let tested = app
        .post("/admin/settings/integrations/newsletter/test")
        .json(json!({ "newsletter_provider": "buttondown", "newsletter_api_key": "token" }))
        .acting_as(&owner)
        .await;

    assert_eq!(
        toast(&tested),
        json!({ "id": toast(&tested)["id"], "text": "Connected to Acme notes on Buttondown.", "variant": "success", "duration": null })
    );
    http.assert_sent(|request| request.url() == "https://api.buttondown.com/v1/newsletters");
    assert_eq!(stored("newsletter_provider").await, None);

    for _ in 0..4 {
        app.post("/admin/settings/integrations/newsletter/test")
            .json(json!({ "newsletter_provider": "buttondown", "newsletter_api_key": "token" }))
            .acting_as(&owner)
            .await
            .assert_redirect();
    }
    let limited = app
        .post("/admin/settings/integrations/newsletter/test")
        .json(json!({ "newsletter_provider": "buttondown", "newsletter_api_key": "token" }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&limited)["variant"], "warning");
}

#[laravel::test]
async fn the_newsletter_test_reports_an_unreachable_service(_: Application) {
    let _http = client::fake().with("https://api.kit.com/*", client::failed_connection());

    let reason = app_integrations::newsletter_test("kit", "kit-key", "123")
        .await
        .unwrap_err();

    assert!(reason.starts_with("Could not reach Kit: "), "{reason}");
}

#[laravel::test]
async fn disconnecting_turnstile_clears_both_keys(app: Application) {
    let owner = owner().await;
    settings::set([
        ("turnstile_site_key".to_owned(), json!("0x4AAAsite")),
        ("turnstile_secret_key".to_owned(), json!("0x4AAAsecret")),
    ])
    .await
    .unwrap();

    app.delete("/admin/settings/integrations/turnstile")
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert_eq!(saved("turnstile_site_key").await, "");
    assert_eq!(saved("turnstile_secret_key").await, "");
}

#[laravel::test]
async fn an_unknown_newsletter_service_does_not_count_as_connected(app: Application) {
    let owner = owner().await;
    settings::set([
        ("newsletter_provider".to_owned(), json!("aweber")),
        ("newsletter_api_key".to_owned(), json!("some-key")),
    ])
    .await
    .unwrap();

    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("cards.newsletter.connected", false);
}

#[laravel::test]
async fn a_blank_maps_key_or_turnstile_secret_keeps_the_saved_one(app: Application) {
    let owner = owner().await;

    for (uri, body) in [
        (
            "/admin/settings/integrations/google-maps",
            json!({ "key": "maps-key-9876" }),
        ),
        (
            "/admin/settings/integrations/turnstile",
            json!({ "turnstile_site_key": "0x4AAAsite", "turnstile_secret_key": "0x4AAAsecret" }),
        ),
        ("/admin/settings/integrations/google-maps", json!({ "key": "" })),
        (
            "/admin/settings/integrations/turnstile",
            json!({ "turnstile_site_key": "0x4AAAother", "turnstile_secret_key": "" }),
        ),
    ] {
        app.put(uri).json(body).acting_as(&owner).await.assert_redirect();
    }

    assert_eq!(saved("google_maps_api_key").await, "maps-key-9876");
    assert_eq!(saved("turnstile_site_key").await, "0x4AAAother");
    assert_eq!(saved("turnstile_secret_key").await, "0x4AAAsecret");
}

#[laravel::test]
async fn a_saved_key_that_cannot_be_read_is_reported_until_it_is_entered_again(app: Application) {
    let owner = owner().await;
    settings::set([
        ("stripe_publishable_key".to_owned(), json!("pk_test_1")),
        (
            "slack_webhook_url".to_owned(),
            json!("https://hooks.slack.com/services/T/B/1"),
        ),
    ])
    .await
    .unwrap();
    for key in ["stripe_secret_key", "pexels_api_key"] {
        create!(Setting {
            key: key,
            value: json!("not-encrypted-with-this-key")
        })
        .await
        .unwrap();
    }
    settings::flush().await.unwrap();

    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("unreadable", json!(["pexels", "stripe"]));

    app.put("/admin/settings/integrations/pexels")
        .json(json!({ "key": "a-new-key" }))
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.get("/admin/settings/integrations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("unreadable", json!(["stripe"]));
}
