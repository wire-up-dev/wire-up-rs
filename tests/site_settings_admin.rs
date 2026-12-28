use std::collections::BTreeMap;

use app::localization;
use app::models::{Activity, HasTranslations, Locale, Media, Page, Role, User};
use app::services::{page_cache, settings};
use app::theme;
use laravel::db::Json;
use laravel::model::{create, update};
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
        ("/admin/settings/design", "Settings/Design"),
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
            "require_two_factor": true,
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
    assert_eq!(stored("require_two_factor").await, json!(true));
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

    app.get("/admin/settings/social")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.links.github", "https://github.com/acme")
        .equals("form.links.x", "")
        .equals("form.variant", "outline");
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

fn design(overrides: Value) -> Value {
    let mut design = json!({
        "theme": "default",
        "theme_dark": true,
        "heading_font": "inter",
        "body_font": "inter",
        "heading_size": "default",
        "body_size": "default",
        "body_leading": "relaxed",
        "list_indent": "default",
        "radius": "default",
        "button_radius": "inherit",
        "border_width": "thin",
        "container": "medium",
        "block_spacing": "default",
        "block_space_top": true,
        "header_layout": "simple",
        "header_logo_size": "md",
        "header_nav_size": "md",
        "header_nav_hover": "opacity",
        "footer_layout": "simple",
        "auth_layout": "simple",
        "auth_image_side": "left",
    });

    for (key, value) in overrides.as_object().unwrap() {
        design[key] = value.clone();
    }

    json!({ "design": design })
}

fn default_palette() -> Value {
    let preset = theme::preset("default").unwrap();

    Value::Object(
        preset
            .colors
            .iter()
            .map(|(slot, hex)| ((*slot).to_owned(), json!(hex)))
            .collect(),
    )
}

#[laravel::test]
async fn design_shows_the_current_theme_with_every_option(app: Application) {
    let editor = editor().await;

    app.get("/admin/settings/design")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Design")
        .equals("form.theme", "default")
        .equals("form.theme_dark", true)
        .equals("form.colors.background", "#ffffff")
        .equals("form.header_layout", "simple")
        .equals("options.presets.0.key", "default")
        .equals("options.slots.0.key", "background")
        .equals("options.limits.gutter.max", 96)
        .equals("can_edit", true);
}

#[laravel::test]
async fn design_rejects_values_outside_the_choices(app: Application) {
    let editor = editor().await;
    let mut colors = default_palette();
    colors["background"] = json!("white");
    colors.as_object_mut().unwrap().remove("text");

    app.put("/admin/settings/design")
        .acting_as(&editor)
        .json(design(json!({
            "theme": "custom",
            "colors": colors,
            "colors_dark": default_palette(),
            "radius": "huge",
            "heading_font": "custom",
            "body_font": "custom",
            "body_font_custom": "Comic<Sans>",
            "container": "custom",
            "gutter": 500,
            "footer_credit_url": "example.com",
            "logo_header": { "id": 999_999 },
        })))
        .await
        .assert_invalid_messages(&[
            ("radius", "Select one of the options."),
            ("colors.background", "Enter a color like #1a2b3c."),
            ("colors.text", "Pick a color for text."),
            ("heading_font_custom", "Enter the Google font name for the heading."),
            (
                "body_font_custom",
                "Use only letters, numbers and spaces for the font name.",
            ),
            ("container_width", "Enter a content width between 480 and 2400 pixels."),
            ("gutter", "Enter a side gutter between 0 and 96 pixels."),
            ("footer_credit", "Add the credit text to go with the link."),
            (
                "footer_credit_url",
                "Enter a full web address that starts with https://.",
            ),
            ("logo_header", "The selected logo is no longer available."),
        ]);
}

#[laravel::test]
async fn design_saves_a_custom_theme_layout_and_logos(app: Application) {
    let editor = editor().await;
    let logo = Media::factory().create().await.unwrap();
    let mut colors = default_palette();
    colors["primary_bg"] = json!("#ff6600");

    app.put("/admin/settings/design")
        .acting_as(&editor)
        .from("/admin/settings/design")
        .json(design(json!({
            "theme": "custom",
            "colors": colors,
            "colors_dark": default_palette(),
            "theme_dark": false,
            "heading_font": "custom",
            "heading_font_custom": " Playfair Display ",
            "container": "custom",
            "container_width": "1440",
            "gutter": "",
            "header_layout": "split",
            "header_sticky": true,
            "page_transitions": true,
            "footer_credit": "Website by Acme",
            "footer_credit_url": "https://acme.test",
            "custom_css": " .hero { color: red; } ",
            "logo_header": { "id": logo.id, "crop": {} },
        })))
        .await
        .assert_redirect_to("/admin/settings/design")
        .assert_session_present("toast");

    assert_eq!(stored("theme").await, json!("custom"));
    assert_eq!(stored("colors").await["primary_bg"], json!("#ff6600"));
    assert_eq!(stored("theme_dark").await, json!("none"));
    assert_eq!(stored("heading_font_custom").await, json!("Playfair Display"));
    assert_eq!(stored("container_width").await, json!(1440));
    assert_eq!(stored("gutter").await, Value::Null);
    assert_eq!(stored("header_layout").await, json!("split"));
    assert_eq!(stored("header_sticky").await, json!(true));
    assert_eq!(stored("page_transitions").await, json!(true));
    assert_eq!(stored("footer_credit_url").await, json!("https://acme.test"));
    assert_eq!(stored("custom_css").await, json!(".hero { color: red; }"));
    assert_eq!(stored("logo_header").await["source"], json!(logo.source));

    app.get("/admin/settings/design")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.theme_dark", false)
        .equals("form.colors.primary_bg", "#ff6600")
        .equals("form.logo_header.id", logo.id);
}

#[laravel::test]
async fn identity_cookie_consent_and_menus_open_in_the_requested_language(app: Application) {
    let editor = editor().await;
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;

    for screen in [
        "/admin/settings/identity",
        "/admin/settings/cookie-consent",
        "/admin/settings/menus",
    ] {
        app.get(format!("{screen}?locale=fr"))
            .acting_as(&editor)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("locale", "fr");
        app.get(format!("{screen}?locale=xx"))
            .acting_as(&editor)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("locale", "en");
    }
}

async fn preview_design(app: &Application, user: &User, overrides: Value) -> u16 {
    app.post("/admin/settings/design/preview")
        .acting_as(user)
        .json(design(overrides))
        .await
        .status()
        .into()
}

#[laravel::test]
async fn an_unsaved_design_shows_on_the_homepage_for_its_editor_only(app: Application) {
    let editor = editor().await;
    let home = Page::factory().published().create().await.unwrap();
    home.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Lamps and chairs".to_owned())]),
    )]))
    .await
    .unwrap();
    settings::set([
        ("home_page_id".to_owned(), json!(home.id)),
        ("google_analytics_id".to_owned(), json!("G-TEST123")),
        ("head_scripts".to_owned(), json!("<script>headCode()</script>")),
        ("body_scripts".to_owned(), json!("<script>bodyCode()</script>")),
        ("cookie_consent_enabled".to_owned(), json!(true)),
        ("container_width".to_owned(), json!(900)),
    ])
    .await
    .unwrap();
    let before = settings::cached().await.unwrap();

    app.get("/admin/settings/design/preview/homepage")
        .acting_as(&editor)
        .await
        .assert_not_found();
    let unsaved = json!({ "container": "custom", "container_width": 1111, "custom_css": ".unsaved { color: red }" });
    assert_eq!(preview_design(&app, &editor, unsaved).await, 204);

    app.get("/admin/settings/design/preview/homepage?_scheme=light&v=1")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-robots-tag", "noindex")
        .assert_see("Lamps and chairs")
        .assert_see_html("--wire-container:1111px")
        .assert_see_html(".unsaved { color: red }")
        .assert_dont_see("G-TEST123")
        .assert_dont_see("headCode")
        .assert_dont_see("bodyCode")
        .assert_dont_see_html("data-consent-choice");

    app.get("/")
        .await
        .assert_ok()
        .assert_dont_see_html("1111px")
        .assert_dont_see(".unsaved")
        .assert_see("G-TEST123");
    settings::flush().await.unwrap();
    assert_eq!(settings::cached().await.unwrap(), before);

    let viewer = user_with_abilities(&["settings.view"]).await;
    app.get("/admin/settings/design/preview/homepage")
        .acting_as(&viewer)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn an_unfinished_design_keeps_the_last_preview(app: Application) {
    let editor = editor().await;
    let preview = |width: i64| json!({ "container": "custom", "container_width": width });

    assert_eq!(preview_design(&app, &editor, preview(1111)).await, 204);
    assert_eq!(preview_design(&app, &editor, preview(5)).await, 422);
    app.get("/admin/settings/design/preview/sample")
        .acting_as(&editor)
        .await
        .assert_see_html("--wire-container:1111px");
}

#[laravel::test]
async fn the_design_preview_has_a_sample_page_and_the_sign_in_page(app: Application) {
    let editor = editor().await;
    assert_eq!(
        preview_design(&app, &editor, json!({ "auth_layout": "split-card" })).await,
        204
    );

    app.get("/admin/settings/design")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("has_homepage", false);
    app.get("/admin/settings/design/preview/homepage")
        .acting_as(&editor)
        .await
        .assert_not_found();
    app.get("/admin/settings/design/preview/sample")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "A large heading",
            "Main button",
            "First card",
            "First list item",
            "Form",
        ]);
    app.get("/admin/settings/design/preview/sign-in")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_see_html("data-auth-layout=\"split-card\"")
        .assert_dont_see_html("autofocus")
        .assert_dont_see_html("data-passkey-sign-in");
    app.get("/admin/settings/design/preview/other")
        .acting_as(&editor)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn design_limits_fonts_credits_and_custom_css(app: Application) {
    let editor = editor().await;

    app.put("/admin/settings/design")
        .acting_as(&editor)
        .json(design(json!({
            "heading_font": "custom",
            "heading_font_custom": "A".repeat(61),
            "body_font": "custom",
            "body_font_custom": "",
            "footer_credit": "C".repeat(81),
            "footer_credit_url": format!("https://acme.test/{}", "a".repeat(255)),
            "custom_css": "x".repeat(50_001),
        })))
        .await
        .assert_invalid_messages(&[
            ("heading_font_custom", "Keep the font name under 60 characters."),
            ("body_font_custom", "Enter the Google font name for the body."),
            ("footer_credit", "Keep the credit under 80 characters."),
            ("footer_credit_url", "Use a web address under 255 characters."),
            ("custom_css", "Keep the custom CSS under 50,000 characters."),
        ]);
    assert_eq!(stored("custom_css").await, Value::Null);
}

#[laravel::test]
async fn a_preset_theme_saves_switches_sent_as_numbers_or_text(app: Application) {
    let editor = editor().await;

    app.put("/admin/settings/design")
        .acting_as(&editor)
        .json(design(
            json!({ "theme_dark": 1, "header_sticky": "on", "page_transitions": "0" }),
        ))
        .await
        .assert_redirect();

    assert_eq!(stored("theme").await, json!("default"));
    assert_eq!(stored("theme_dark").await, json!("on"));
    assert_eq!(stored("header_sticky").await, json!(true));
    assert_eq!(stored("page_transitions").await, json!(false));
    assert_eq!(stored("colors").await, Value::Null);
}

#[laravel::test]
async fn general_settings_need_a_homepage_and_keep_unchanged_languages_quiet(app: Application) {
    let editor = editor().await;
    let home = Page::factory().published().create().await.unwrap();
    update!(Locale::query().filter(Locale::code.eq("fr")) { endonym: None::<String> })
        .await
        .unwrap();

    app.get("/admin/settings/general")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies("locales", |locales: Vec<Value>| {
            let labels: Vec<&str> = locales.iter().map(|locale| locale["label"].as_str().unwrap()).collect();
            labels.contains(&"French") && labels.contains(&"English (English)")
        });

    app.put("/admin/settings/general")
        .acting_as(&editor)
        .json(json!({ "languages": ["en"], "currency": "EUR" }))
        .await
        .assert_invalid_messages(&[("home_page_id", "Select a homepage.")]);

    app.put("/admin/settings/general")
        .acting_as(&editor)
        .json(json!({ "languages": ["en", "en"], "home_page_id": home.id, "currency": "EUR" }))
        .await
        .assert_redirect();

    assert_eq!(active_codes().await, ["en"]);
    let languages_logged = Activity::query()
        .filter(Activity::event.eq("settings.languages_updated"))
        .count()
        .await
        .unwrap();
    assert_eq!(languages_logged, 0);
}

#[laravel::test]
async fn identity_titles_are_limited_to_120_characters(app: Application) {
    let editor = editor().await;

    app.put("/admin/settings/identity")
        .acting_as(&editor)
        .json(json!({ "title": { "en": "T".repeat(121) } }))
        .await
        .assert_invalid_messages(&[("title.en", "The title may not exceed 120 characters.")]);
}

#[laravel::test]
async fn saved_cookie_notice_text_is_shown_and_long_messages_are_refused(app: Application) {
    let editor = editor().await;
    settings::set([("cookie_consent_accept".to_owned(), json!({ "en": "Fine by me" }))])
        .await
        .unwrap();

    app.get("/admin/settings/cookie-consent")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.accept.en", "Fine by me")
        .equals("form.decline.en", "Decline");

    app.put("/admin/settings/cookie-consent")
        .acting_as(&editor)
        .json(json!({ "message": { "en": format!("<p>{}</p>", "m".repeat(1001)) } }))
        .await
        .assert_invalid_messages(&[("message.en", "The message may not exceed 1000 characters.")]);
}

#[laravel::test]
async fn a_draft_homepage_is_listed_preselected_and_can_be_kept(app: Application) {
    let editor = editor().await;
    let home = Page::factory().create().await.unwrap();
    let published = Page::factory().published().create().await.unwrap();
    let other_draft = Page::factory().create().await.unwrap();
    settings::update([("home_page_id".to_owned(), json!(home.id))])
        .await
        .unwrap();

    let page = app.get("/admin/settings/general").acting_as(&editor).await;
    let props = serde_json::to_value(&page.assert_inertia().page().props).unwrap();
    let listed: Vec<i64> = props["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|page| page["id"].as_i64().unwrap())
        .collect();

    assert_eq!(props["form"]["home_page_id"], home.id);
    assert!(listed.contains(&home.id));
    assert!(listed.contains(&published.id));
    assert!(!listed.contains(&other_draft.id));

    app.put("/admin/settings/general")
        .acting_as(&editor)
        .json(json!({ "languages": ["en"], "home_page_id": home.id, "currency": "EUR" }))
        .await
        .assert_redirect();
    assert_eq!(stored("home_page_id").await, json!(home.id));
}

#[laravel::test]
async fn saving_languages_turns_off_the_ones_left_out_and_refreshes_the_cached_list(app: Application) {
    let editor = editor().await;
    let home = Page::factory().published().create().await.unwrap();
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    assert!(
        localization::active_locale_codes()
            .await
            .unwrap()
            .contains(&"fr".to_owned())
    );

    app.put("/admin/settings/general")
        .acting_as(&editor)
        .from("/admin/settings/general")
        .json(json!({
            "languages": ["en", "nl"],
            "home_page_id": home.id,
            "contact_email": "",
            "currency": "USD",
        }))
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(active_codes().await, ["en", "nl"]);
    let cached = laravel::cache::get::<Value>("site-locales").await.unwrap();
    assert!(cached.is_none_or(|locales| !locales.to_string().contains("\"fr\"")));
    app.get("/admin/settings/general")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies::<Vec<String>>("form.languages", |mut codes| {
            codes.sort();
            codes == ["en", "nl"]
        });
}

#[laravel::test]
async fn identity_shows_the_saved_search_engine_switch_and_keeps_the_share_image(app: Application) {
    let editor = editor().await;
    let share = Media::factory().create().await.unwrap();

    app.put("/admin/settings/identity")
        .acting_as(&editor)
        .json(json!({
            "title": { "en": "Acme Studio" },
            "default_og_image": { "id": share.id },
            "noindex": true,
        }))
        .await
        .assert_redirect();

    assert_eq!(stored("default_og_image").await["id"], json!(share.id));
    assert_eq!(stored("default_og_image").await["source"], json!(share.source));
    app.get("/admin/settings/identity")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.noindex", true)
        .equals("form.default_og_image.id", share.id);
}

#[laravel::test]
async fn a_saved_custom_palette_comes_back_while_a_preset_is_active(app: Application) {
    let editor = editor().await;
    let mut colors = default_palette();
    colors["primary_bg"] = json!("#abcdef");

    app.put("/admin/settings/design")
        .acting_as(&editor)
        .json(design(
            json!({ "theme": "custom", "colors": colors, "colors_dark": default_palette() }),
        ))
        .await
        .assert_redirect();
    app.put("/admin/settings/design")
        .acting_as(&editor)
        .json(design(json!({ "theme": "slate" })))
        .await
        .assert_redirect();

    app.get("/admin/settings/design")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.theme", "slate")
        .equals("form.colors.primary_bg", "#abcdef");
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn settings_that_cannot_be_read_are_neither_shown_blank_nor_saved_over(app: Application) {
    let editor = editor().await;
    settings::set([
        ("site_name".to_owned(), json!("Acme")),
        ("social".to_owned(), json!({ "github": "https://github.com/acme" })),
    ])
    .await
    .unwrap();
    laravel::db::query!("UPDATE settings SET value = 'broken' WHERE \"key\" = 'site_name'")
        .statement()
        .await
        .unwrap();
    settings::flush().await.unwrap();

    for uri in [
        "/admin/settings/general",
        "/admin/settings/social",
        "/admin/settings/design",
    ] {
        app.get(uri).acting_as(&editor).await.assert_redirect_to("/admin");
    }

    app.put("/admin/settings/social")
        .acting_as(&editor)
        .header("referer", "/admin/settings/social")
        .header("x-inertia", "true")
        .json(json!({ "links": { "github": "" }, "variant": "solid" }))
        .await
        .assert_redirect_to("/admin/settings/social");
    let kept = settings::uncached(&["social"]).await.unwrap();
    assert_eq!(kept["social"], json!({ "github": "https://github.com/acme" }));

    app.get("/admin/settings/export-import")
        .acting_as(&editor)
        .await
        .assert_ok();

    laravel::db::query!("UPDATE settings SET value = '\"Acme\"' WHERE \"key\" = 'site_name'")
        .statement()
        .await
        .unwrap();
    app.get("/admin/settings/general").acting_as(&editor).await.assert_ok();
}
