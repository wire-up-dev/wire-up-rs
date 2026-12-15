use app::integrations::{self, SettingKind};
use app::localization;
use app::models::{HasSlugs, HasTranslations, Locale, Page, Setting, TranslatedTexts};
use app::services::settings::{self, CACHE_KEY, SettingsMap};
use app::services::site_settings::{SiteSettings, deduce_currency, group_menu_items, group_thousands, normalize_menus};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::{cache, crypt};
use serde_json::{Value, json};

fn values(entries: Value) -> Vec<(String, Value)> {
    entries.as_object().cloned().unwrap().into_iter().collect()
}

fn site(entries: Value) -> SiteSettings {
    SiteSettings::from_map(
        entries
            .as_object()
            .cloned()
            .unwrap()
            .into_iter()
            .collect::<SettingsMap>(),
    )
}

async fn stored(key: &str) -> Option<Value> {
    Setting::query()
        .filter(Setting::key.eq(key))
        .first()
        .await
        .unwrap()
        .and_then(|setting| setting.value)
}

#[laravel::test]
fn the_registry_declares_the_fourteen_secret_settings() {
    let secrets = integrations::secret_keys();

    assert_eq!(secrets.len(), 14);
    assert!(secrets.contains(&"mail_password") && secrets.contains(&"stripe_webhook_secret"));
    assert_eq!(integrations::kind_of("ai_model"), Some(SettingKind::Exported));
    assert!(!integrations::unexported_keys().contains(&"google_analytics_id"));
    assert!(integrations::unexported_keys().contains(&"mail_host"));
    assert_eq!(integrations::setting_keys().len(), 42);
}

#[laravel::test]
async fn settings_are_cached_as_a_key_value_map(_: Application) {
    settings::set(values(json!({ "site_name": "Acme", "menus": [{ "key": "header" }] })))
        .await
        .unwrap();

    let cached = settings::cached().await.unwrap();

    assert_eq!(cached.get("site_name"), Some(&json!("Acme")));
    assert_eq!(settings::get("menus.0.key").await.unwrap(), Some(json!("header")));
    assert_eq!(settings::get("missing.key").await.unwrap(), None);
    assert_eq!(settings::get("site_name.first").await.unwrap(), None);
    assert!(cache::get::<SettingsMap>(CACHE_KEY).await.unwrap().is_some());
}

#[laravel::test]
async fn an_unreadable_cache_entry_falls_back_to_the_database(_: Application) {
    settings::set(values(json!({ "site_name": "Acme" }))).await.unwrap();
    cache::put(CACHE_KEY, &"not a map", 60.seconds()).await.unwrap();

    assert_eq!(settings::cached().await.unwrap().get("site_name"), Some(&json!("Acme")));
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn settings_read_as_empty_while_the_table_is_missing(_: Application) {
    laravel::db::query!("DROP TABLE settings").statement().await.unwrap();

    assert!(settings::cached().await.unwrap().is_empty());
    assert!(settings::uncached(&["site_name"]).await.unwrap().is_empty());
}

#[laravel::test]
async fn a_save_in_the_same_request_is_read_back_at_once(_: Application) {
    settings::set(values(json!({ "contact_email": "a@example.com" })))
        .await
        .unwrap();

    assert_eq!(SiteSettings::current().await.unwrap().contact_email(), "a@example.com");

    settings::set(values(json!({ "contact_email": "b@example.com" })))
        .await
        .unwrap();

    assert_eq!(SiteSettings::current().await.unwrap().contact_email(), "b@example.com");
}

#[laravel::test]
async fn secrets_are_encrypted_in_the_database_and_the_cache(_: Application) {
    settings::set(values(json!({ "mail_password": "hunter2", "site_name": "Acme" })))
        .await
        .unwrap();

    let ciphertext = stored("mail_password").await.unwrap();
    let ciphertext = ciphertext.as_str().unwrap();

    assert_ne!(ciphertext, "hunter2");
    assert_eq!(crypt::decrypt_string(ciphertext).unwrap(), "hunter2");
    assert_eq!(stored("site_name").await, Some(json!("Acme")));
    assert_eq!(settings::get("mail_password").await.unwrap(), Some(json!("hunter2")));

    let cached = cache::get::<SettingsMap>(CACHE_KEY).await.unwrap().unwrap();

    assert_eq!(cached.get("mail_password"), Some(&json!(ciphertext)));
}

#[laravel::test]
async fn saving_the_same_secret_again_is_no_change(_: Application) {
    let password = |value: &str| values(json!({ "mail_password": value }));

    assert_eq!(settings::set(password("hunter2")).await.unwrap(), vec!["mail_password"]);
    assert!(settings::set(password("hunter2")).await.unwrap().is_empty());
    assert_eq!(
        settings::set(password("swordfish")).await.unwrap(),
        vec!["mail_password"]
    );
    assert_eq!(settings::get("mail_password").await.unwrap(), Some(json!("swordfish")));
    assert!(settings::set(values(json!({ "site_name": null }))).await.unwrap() == vec!["site_name"]);
    assert_eq!(stored("site_name").await, None);
}

#[laravel::test]
async fn an_undecryptable_secret_reads_as_empty_and_can_be_cleared(_: Application) {
    create!(Setting {
        key: "ai_api_key",
        value: json!("not-encrypted-with-this-key")
    })
    .await
    .unwrap();
    settings::flush().await.unwrap();

    assert_eq!(settings::get("ai_api_key").await.unwrap(), Some(json!("")));
    assert_eq!(
        settings::set(values(json!({ "ai_api_key": "" }))).await.unwrap(),
        vec!["ai_api_key"]
    );
    assert_eq!(stored("ai_api_key").await, Some(json!("")));
}

#[laravel::test]
async fn chosen_settings_are_read_from_the_database_without_the_cache(_: Application) {
    settings::set(values(
        json!({ "mail_password": "hunter2", "site_name": "Acme", "site_tagline": "Hello" }),
    ))
    .await
    .unwrap();
    cache::forget(CACHE_KEY).await.unwrap();

    let read = settings::uncached(&["mail_password", "site_name", "missing"])
        .await
        .unwrap();

    assert_eq!(read.len(), 2);
    assert_eq!(read.get("mail_password"), Some(&json!("hunter2")));
    assert_eq!(read.get("site_name"), Some(&json!("Acme")));
    assert!(!cache::has(CACHE_KEY).await.unwrap());
}

#[laravel::test]
async fn the_title_falls_back_through_the_locales(_: Application) {
    let settings = site(json!({ "title": { "en": "Wire Up" }, "description": { "en": "A tagline" } }));

    assert_eq!(settings.title(), "Wire Up");
    assert_eq!(settings.description(), "A tagline");
    assert_eq!(
        localization::with_locale("nl", async { settings.title() }).await,
        "Wire Up"
    );
    assert_eq!(
        site(json!({ "title": { "de": "Deutscher Titel" } })).title(),
        "Deutscher Titel"
    );
    assert_eq!(site(json!({ "title": { "en": "" } })).title(), "");
    assert_eq!(site(json!({})).description(), "");
    assert_eq!(site(json!({})).brand_name(), laravel::config().app.name);
    assert_eq!(settings.brand_name(), "Wire Up");
}

#[laravel::test]
fn flags_and_backups_have_the_php_defaults_and_bounds() {
    let defaults = site(json!({}));

    assert!(!defaults.noindex() && !defaults.allows_registration() && !defaults.requires_two_factor());
    assert!(defaults.caches_pages() && defaults.backup_includes_files());
    assert!(!defaults.backups_enabled());
    assert_eq!(defaults.backup_frequency(), "daily");
    assert_eq!(defaults.backups_to_keep(), 5);
    assert_eq!(defaults.offsite_backups_to_keep(), 14);

    let saved = site(json!({
        "noindex": "1",
        "page_cache": 0,
        "backups_enabled": true,
        "backup_frequency": "weekly",
        "backups_to_keep": "90",
        "offsite_backups_to_keep": 0,
        "backup_include_files": false,
    }));

    assert!(saved.noindex() && !saved.caches_pages() && saved.backups_enabled());
    assert_eq!(saved.backup_frequency(), "weekly");
    assert_eq!(saved.backups_to_keep(), 30);
    assert_eq!(saved.offsite_backups_to_keep(), 1);
    assert!(!saved.backup_includes_files());
    assert_eq!(
        site(json!({ "backup_frequency": "hourly" })).backup_frequency(),
        "daily"
    );
}

#[laravel::test]
fn text_settings_are_read_and_trimmed(_: Application) {
    let settings = site(json!({
        "contact_email": "hi@example.com",
        "google_analytics_id": "G-123",
        "head_scripts": "  <script>a</script>\n",
        "custom_css": " body { color: red } </style> ",
        "cookie_consent_title": { "en": "Cookies" },
        "auth_image_side": "right",
        "social": { "x": "https://x.com/a", "facebook": "https://facebook.com/a", "github": "" },
        "social_icon_variant": "outline",
    }));

    assert_eq!(settings.contact_email(), "hi@example.com");
    assert_eq!(settings.google_analytics_id(), "G-123");
    assert_eq!(settings.head_scripts(), "<script>a</script>");
    assert_eq!(settings.body_scripts(), "");
    assert_eq!(settings.custom_css(), "body { color: red } \\3C /style>");
    assert_eq!(settings.cookie_consent_text("title"), "Cookies");
    assert_eq!(settings.auth_image_side(), "right");
    assert_eq!(
        settings.social_links(),
        vec![
            ("facebook", "https://facebook.com/a".to_owned()),
            ("x", "https://x.com/a".to_owned())
        ]
    );
    assert_eq!(settings.social_icon_variant(), "outline");
    assert_eq!(
        site(json!({ "social_icon_variant": "neon" })).social_icon_variant(),
        "solid"
    );
    assert_eq!(site(json!({})).auth_image_side(), "left");
}

#[laravel::test]
fn smtp_and_assistant_guides_need_their_required_fields() {
    let complete = site(json!({
        "mail_host": "smtp.example.com",
        "mail_username": "user",
        "mail_password": "secret",
        "mail_from_address": "hi@example.com",
    }));

    assert!(complete.smtp_settings_complete());
    assert!(!site(json!({ "mail_host": "smtp.example.com" })).smtp_settings_complete());

    let guides = site(json!({ "assistant_guides": [
        { "name": "tone", "description": "House tone", "instructions": "Be brief" },
        { "name": "", "description": "Nameless", "instructions": "x" },
        { "name": "named", "title": "Named", "description": "d", "instructions": "i" },
        "not a guide",
    ] }))
    .assistant_guides();

    assert_eq!(guides.len(), 2);
    assert_eq!(guides[0].title, "tone");
    assert_eq!(guides[1].title, "Named");
}

#[laravel::test]
async fn money_uses_the_configured_or_deduced_currency(_: Application) {
    let pounds = site(json!({ "currency": "GBP" }));

    assert_eq!(pounds.currency().await.unwrap(), "GBP");
    assert_eq!(pounds.currency_symbol().await.unwrap(), "£");
    assert_eq!(pounds.currency_decimals().await.unwrap(), 2);
    assert_eq!(site(json!({ "currency": "ZZZ" })).currency().await.unwrap(), "USD");

    let dollars = site(json!({ "currency": "USD" }));

    assert_eq!(dollars.format_money(&json!(1234.5)).await.unwrap(), "$1,234.50");
    assert_eq!(dollars.format_money(&json!("99")).await.unwrap(), "$99.00");
    assert_eq!(dollars.format_money(&Value::Null).await.unwrap(), "");
    assert_eq!(dollars.format_money(&json!("nope")).await.unwrap(), "");
    assert_eq!(
        site(json!({ "currency": "JPY" }))
            .format_money(&json!(1500))
            .await
            .unwrap(),
        "¥1,500"
    );
    assert_eq!(group_thousands(-1234567.891, 2), "-1,234,567.89");

    assert_eq!(deduce_currency().await.unwrap(), "USD");

    update!(Locale::query().filter(Locale::code.eq("en")) { regional: Some("de-DE".to_owned()) })
        .await
        .unwrap();

    assert_eq!(deduce_currency().await.unwrap(), "EUR");

    update!(Locale::query() { active: false, regional: None })
        .await
        .unwrap();

    assert_eq!(deduce_currency().await.unwrap(), "USD");
}

#[laravel::test]
fn menus_keep_the_builtins_first_and_group_by_heading() {
    let menus = normalize_menus(Some(&json!([
        { "key": "sidebar", "name": "", "items": [{ "label": "A" }] },
        { "key": "footer", "display": { "position": "right", "sticky": true, "mobile": "hide", "background": false } },
        { "name": "Keyless" },
        "malformed",
    ])));

    assert_eq!(
        menus.iter().map(|menu| menu.key.as_str()).collect::<Vec<_>>(),
        vec!["header", "footer", "sidebar"]
    );
    assert_eq!(menus[0].name, "Header");
    assert!(menus[0].builtin && menus[0].display.background);
    assert_eq!(menus[0].items, json!([]));
    assert_eq!(
        (
            menus[1].display.position.as_str(),
            menus[1].display.sticky,
            menus[1].display.mobile.as_str()
        ),
        ("right", true, "hide")
    );
    assert!(!menus[1].display.background);
    assert_eq!((menus[2].name.as_str(), menus[2].builtin), ("Sidebar", false));
    assert_eq!(normalize_menus(None).len(), 2);

    let groups = group_menu_items(&[
        json!({ "type": "link", "label": "Loose" }),
        json!({ "type": "heading", "label": "Product" }),
        json!({ "type": "link", "label": "Features" }),
        json!({ "type": "link", "label": "Pricing" }),
        json!({ "type": "heading", "label": "Company" }),
        json!({ "label": "About" }),
    ]);

    assert_eq!(groups.len(), 3);
    assert_eq!((groups[0].heading.as_str(), groups[0].items.len()), ("", 1));
    assert_eq!((groups[1].heading.as_str(), groups[1].items.len()), ("Product", 2));
    assert_eq!((groups[2].heading.as_str(), groups[2].items.len()), ("Company", 1));
    assert!(group_menu_items(&[]).is_empty());
    assert!(group_menu_items(&[json!({ "type": "heading" })]).is_empty());
}

#[laravel::test]
fn menus_saved_as_a_keyed_object_keep_the_last_entry_for_each_key() {
    let menus = normalize_menus(Some(&json!({
        "a": { "key": "sidebar", "name": "First" },
        "b": { "key": "sidebar", "name": "Second", "items": [{ "label": "Kept" }] },
    })));

    assert_eq!(
        menus.iter().map(|menu| menu.key.as_str()).collect::<Vec<_>>(),
        vec!["header", "footer", "sidebar"]
    );
    assert_eq!(menus[2].name, "Second");
    assert_eq!(menus[2].items, json!([{ "label": "Kept" }]));
}

#[laravel::test]
fn numbers_and_flags_saved_in_text_settings_read_as_text() {
    let settings = site(json!({
        "head_scripts": 42,
        "body_scripts": true,
        "heading_font_custom": false,
        "radius": 2,
        "button_radius": true,
        "border_width": false,
        "container": "0",
        "assistant_guides": { "name": "tone", "description": "House tone", "instructions": "Be brief" },
    }));

    assert_eq!(settings.head_scripts(), "42");
    assert_eq!(settings.body_scripts(), "1");
    assert_eq!(settings.custom_font("heading"), "");
    assert_eq!(settings.setting_or("radius", "md"), "2");
    assert_eq!(settings.setting_or("button_radius", "md"), "1");
    assert_eq!(settings.setting_or("border_width", "thin"), "thin");
    assert_eq!(settings.setting_or("container", "wide"), "wide");
    assert!(settings.assistant_guides().is_empty());
}

#[laravel::test]
fn surface_logos_follow_how_dark_each_palette_paints_the_surface() {
    let logos = json!({
        "logo_header": { "source": "images/light.png" },
        "logo_header_dark": { "source": "images/dark.png" },
    });
    let with = |extra: Value| {
        let mut entries = logos.clone();
        entries
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().cloned().unwrap());
        site(entries).logos_for_surface("logo_header", "header_bg")
    };
    let source = |logo: Option<app::models::ImageRequest>| logo.map(|logo| logo.source);

    let without_dark_mode = with(json!({
        "theme": "custom",
        "theme_dark": "none",
        "colors": { "header_bg": "#ffffff" },
    }));
    assert_eq!(source(without_dark_mode.light), Some("images/light.png".to_owned()));
    assert_eq!(source(without_dark_mode.dark), Some("images/light.png".to_owned()));

    let dark_header_at_night = with(json!({
        "theme": "custom",
        "theme_dark": "custom",
        "colors": { "header_bg": "#ffffff" },
        "colors_dark": { "header_bg": "#000000" },
    }));
    assert_eq!(source(dark_header_at_night.light), Some("images/light.png".to_owned()));
    assert_eq!(source(dark_header_at_night.dark), Some("images/dark.png".to_owned()));
}

#[laravel::test]
fn image_settings_become_transform_requests() {
    let settings = site(json!({
        "logo_header": {
            "source": "images/logo.jpg",
            "crop": { "default": { "crop_w": 600, "crop_h": 600, "crop_x": 10, "crop_y": 20 } },
        },
        "logo_footer": { "source": "media/brand-logo.svg", "crop": [] },
        "logo_empty": { "id": 7 },
        "favicon": { "source": "images/favicon.png" },
        "default_og_image": {
            "source": "images/og.jpg",
            "crop": { "default": { "crop_w": 1200, "crop_h": 630, "crop_x": 0, "crop_y": 5 } },
        },
    }));

    let logo = settings.logo_url("logo_header", "default", 320).unwrap();

    assert_eq!(logo.source, "images/logo.jpg");
    assert_eq!(logo.options, "h=320,q=80,fm=png,crop=600-600-10-20");
    assert_eq!(
        settings.logo_url("logo_footer", "default", 320).unwrap().options,
        "h=320,q=80,fm=png"
    );
    assert!(settings.logo_url("logo_empty", "default", 320).is_none());
    assert_eq!(
        settings.favicon_url("default").unwrap().options,
        "w=1200,h=800,q=80,fm=png"
    );
    assert_eq!(
        settings.default_og_image_url("default").unwrap().options,
        "w=1200,h=630,crop=1200-630-0-5,q=80,fm=jpg"
    );
    assert!(settings.auth_image_url("default").is_none());
}

#[laravel::test]
async fn the_home_page_is_the_configured_page_or_the_home_slug(_: Application) {
    let titled = async |title: &str| {
        let page = Page::factory().published().create().await.unwrap();
        let texts: TranslatedTexts = [("title".to_owned(), [("en".to_owned(), title.to_owned())].into())].into();
        page.store_translations(&texts).await.unwrap();
        page.set_slugs().await.unwrap();

        page
    };

    assert!(site(json!({})).home_page(true).await.unwrap().is_none());

    let home = titled("Home").await;
    let about = titled("About").await;
    let draft = Page::factory().create().await.unwrap();

    assert_eq!(site(json!({})).home_page_id().await.unwrap(), Some(home.id));
    assert_eq!(
        site(json!({ "home_page_id": about.id })).home_page_id().await.unwrap(),
        Some(about.id)
    );
    assert_eq!(
        site(json!({ "home_page_id": draft.id.to_string() }))
            .home_page_id()
            .await
            .unwrap(),
        Some(home.id)
    );
    assert_eq!(
        site(json!({ "home_page_id": draft.id }))
            .home_page(false)
            .await
            .unwrap()
            .map(|page| page.id),
        Some(draft.id)
    );
}

#[laravel::test]
async fn interface_translation_locales_put_the_default_last(_: Application) {
    update!(Locale::query().filter(Locale::code.is_in(["fr", "de"])) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;

    let locales = site(json!({})).interface_translation_locales().await.unwrap();

    assert_eq!(locales.last().map(String::as_str), Some("en"));
    assert_eq!(locales.len(), 3);
}
