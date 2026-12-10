use app::localization;
use app::models::{Activity, Locale, Media, Page, Role, User};
use app::services::{page_cache, settings};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn user_with_abilities(abilities: &[&str]) -> User {
    let abilities: Vec<String> = abilities.iter().map(|ability| (*ability).to_owned()).collect();
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(abilities.clone())))
        .create()
        .await
        .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn editor() -> User {
    user_with_abilities(&["settings.view", "settings.edit"]).await
}

async fn stored(key: &str) -> Value {
    settings::uncached(&[key])
        .await
        .unwrap()
        .remove(key)
        .unwrap_or(Value::Null)
}

async fn active_codes() -> Vec<String> {
    let mut codes: Vec<String> = Locale::query()
        .filter(Locale::active.eq(true))
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|locale| locale.code)
        .collect();
    codes.sort();

    codes
}

#[laravel::test]
async fn viewers_open_the_settings_tabs_read_only(app: Application) {
    let viewer = user_with_abilities(&["settings.view"]).await;

    for (uri, component) in [
        ("/admin/settings/general", "Settings/General"),
        ("/admin/settings/identity", "Settings/Identity"),
        ("/admin/settings/social", "Settings/Social"),
        ("/admin/settings/cookie-consent", "Settings/CookieConsent"),
    ] {
        app.get(uri)
            .acting_as(&viewer)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component)
            .equals("can_edit", false);

        app.put(uri).acting_as(&viewer).json(json!({})).await.assert_forbidden();
    }

    app.delete("/admin/settings/page-cache")
        .acting_as(&viewer)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn general_settings_save_languages_and_site_options(app: Application) {
    let editor = editor().await;
    let home = Page::factory().published().create().await.unwrap();

    app.get("/admin/settings/general")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.languages.0", "en")
        .equals("pages.0.id", home.id);

    app.put("/admin/settings/general")
        .acting_as(&editor)
        .json(json!({
            "languages": [],
            "home_page_id": 999_999,
            "contact_email": "not an email",
            "currency": "XXX",
        }))
        .await
        .assert_invalid_messages(&[
            ("languages", "Select at least one language."),
            ("home_page_id", "Select a homepage."),
            ("contact_email", "Enter a valid communication email address."),
            ("currency", "Select a currency."),
        ]);

    app.put("/admin/settings/general")
        .acting_as(&editor)
        .from("/admin/settings/general")
        .json(json!({
            "languages": ["fr"],
            "home_page_id": home.id,
            "contact_email": " hello@example.com ",
            "currency": "EUR",
            "allow_registration": true,
            "require_two_factor": false,
            "page_cache": false,
        }))
        .await
        .assert_redirect_to("/admin/settings/general")
        .assert_session_present("toast");

    localization::flush_locales().await;
    assert_eq!(active_codes().await, ["en", "fr"]);
    assert_eq!(stored("home_page_id").await, json!(home.id));
    assert_eq!(stored("contact_email").await, json!("hello@example.com"));
    assert_eq!(stored("currency").await, json!("EUR"));
    assert_eq!(stored("allow_registration").await, json!(true));
    assert_eq!(stored("page_cache").await, json!(false));

    let events: Vec<String> = Activity::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect();
    assert!(events.contains(&"settings.languages_updated".to_owned()));
    assert!(events.contains(&"settings.updated".to_owned()));
}

#[laravel::test]
async fn editors_clear_the_saved_page_copies(app: Application) {
    let editor = editor().await;
    let before = page_cache::version().await.unwrap();

    app.delete("/admin/settings/page-cache")
        .acting_as(&editor)
        .await
        .assert_redirect()
        .assert_session_present("toast");

    assert!(page_cache::version().await.unwrap() > before);
}

#[laravel::test]
async fn identity_saves_titles_taglines_and_images(app: Application) {
    let editor = editor().await;
    let image = Media::factory().create().await.unwrap();

    app.put("/admin/settings/identity")
        .acting_as(&editor)
        .json(json!({
            "title": { "en": "Hi" },
            "description": { "en": "x".repeat(256) },
            "favicon": { "id": 999_999 },
        }))
        .await
        .assert_invalid_messages(&[
            ("title.en", "The title must be at least 3 characters."),
            ("description.en", "The tagline may not exceed 255 characters."),
            ("favicon", "The selected favicon is no longer available."),
        ]);

    app.put("/admin/settings/identity")
        .acting_as(&editor)
        .json(json!({ "title": { "en": "" } }))
        .await
        .assert_invalid_messages(&[("title.en", "Enter a title for the selected language.")]);

    app.put("/admin/settings/identity")
        .acting_as(&editor)
        .json(json!({
            "title": { "en": " Acme Studio " },
            "description": { "en": "" },
            "favicon": { "id": image.id, "crop": { "default": { "crop_w": 10, "crop_h": 10, "crop_x": 0, "crop_y": 0 } } },
            "default_og_image": null,
            "noindex": true,
        }))
        .await
        .assert_redirect()
        .assert_session_present("toast");

    assert_eq!(stored("title").await, json!({ "en": "Acme Studio" }));
    assert_eq!(stored("description").await, json!({}));
    assert_eq!(stored("favicon").await["source"], json!(image.source));
    assert_eq!(stored("favicon").await["crop"]["default"]["crop_w"], json!(10));
    assert_eq!(stored("default_og_image").await, Value::Null);
    assert_eq!(stored("noindex").await, json!(true));

    app.get("/admin/settings/identity")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.title.en", "Acme Studio")
        .equals("form.favicon.id", image.id);
}

#[laravel::test]
async fn social_links_keep_only_filled_valid_urls(app: Application) {
    let editor = editor().await;

    app.put("/admin/settings/social")
        .acting_as(&editor)
        .json(json!({ "links": { "github": "github.com/acme" }, "variant": "glow" }))
        .await
        .assert_invalid_messages(&[
            ("links.github", "Enter a valid GitHub URL."),
            ("variant", "Select an icon style."),
        ]);

    app.put("/admin/settings/social")
        .acting_as(&editor)
        .json(json!({
            "links": { "github": " https://github.com/acme ", "x": "", "myspace": "https://myspace.com/acme" },
            "variant": "outline",
        }))
        .await
        .assert_redirect()
        .assert_session_present("toast");

    assert_eq!(stored("social").await, json!({ "github": "https://github.com/acme" }));
    assert_eq!(stored("social_icon_variant").await, json!("outline"));
}

#[laravel::test]
async fn cookie_consent_shows_defaults_and_cleans_what_it_saves(app: Application) {
    let editor = editor().await;

    app.get("/admin/settings/cookie-consent")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.enabled", false)
        .equals("form.accept.en", "Accept")
        .equals(
            "form.message.en",
            "<p>We use cookies to understand how visitors use this site.</p>",
        );

    app.put("/admin/settings/cookie-consent")
        .acting_as(&editor)
        .json(json!({ "accept": { "en": "a".repeat(41) } }))
        .await
        .assert_invalid_messages(&[("accept.en", "The Accept button may not exceed 40 characters.")]);

    app.put("/admin/settings/cookie-consent")
        .acting_as(&editor)
        .json(json!({
            "enabled": true,
            "message": { "en": "<p>Cookies <script>alert(1)</script>help.</p>" },
            "accept": { "en": " Sure " },
            "decline": { "en": "" },
            "link": { "en": "<b></b>" },
        }))
        .await
        .assert_redirect()
        .assert_session_present("toast");

    assert_eq!(stored("cookie_consent_enabled").await, json!(true));
    assert!(
        !stored("cookie_consent_message").await["en"]
            .as_str()
            .unwrap()
            .contains("script")
    );
    assert_eq!(stored("cookie_consent_accept").await, json!({ "en": "Sure" }));
    assert_eq!(stored("cookie_consent_decline").await, json!({}));
    assert_eq!(stored("cookie_consent_link").await, json!({}));
}
