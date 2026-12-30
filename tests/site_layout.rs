use std::collections::BTreeMap;

use app::localization;
use app::models::behaviours::normalize_layout;
use app::models::{HasSlugs, HasTranslations, Locale, Media, Page, User};
use app::services::menu_resolver::MenuResolver;
use app::services::settings;
use app::services::site_settings::SiteSettings;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn page(title: &str, layout: Value) -> Page {
    let page = Page::factory()
        .published()
        .state(move |page, _| {
            page.metadata(Some(
                json!({ "layout": layout.clone(), "published_locales": ["en", "fr"] }),
            ))
        })
        .create()
        .await
        .unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();

    page
}

async fn configure(entries: Value) {
    settings::set(entries.as_object().cloned().unwrap().into_iter().collect::<Vec<_>>())
        .await
        .unwrap();
}

fn menu(key: &str, items: Value) -> Value {
    json!({ "key": key, "items": { "en": items } })
}

#[laravel::test]
async fn the_header_lists_resolved_menu_items(app: Application) {
    page("Home", json!({})).await;
    let about = page("About", json!({})).await;
    let draft = Page::factory().create().await.unwrap();
    configure(json!({
        "header_layout": "split",
        "menus": [menu("header", json!([
            { "type": "page", "label": "About us", "page_id": about.id, "badge": "New", "badgeColor": "green", "icon": "home" },
            { "type": "page", "label": "Hidden draft", "page_id": draft.id },
            { "type": "link", "label": "Docs", "url": "https://docs.example.com", "target": "_blank", "badgeColor": "neon" },
            { "type": "link", "label": "Pricing", "url": "/pricing", "appearance": "button" },
            { "type": "link", "label": "", "url": "/empty" },
            { "type": "page", "label": "Sign up", "page_id": "auth:register" },
        ]))],
    }))
    .await;

    app.get("/about")
        .await
        .assert_ok()
        .assert_see_html(r#"data-layout="split""#)
        .assert_see_html(r#"href="/about""#)
        .assert_see("About us")
        .assert_see("New")
        .assert_see_html(r#"href="https://docs.example.com" target="_blank" rel="noopener noreferrer""#)
        .assert_see("Pricing")
        .assert_dont_see("Hidden draft")
        .assert_dont_see_html(r#"href="/empty""#)
        .assert_dont_see_html(r#"href="/register""#)
        .assert_see_html(r#"data-dialog-open="site-menu""#);
}

#[laravel::test]
async fn account_items_follow_the_visitor_and_registration(app: Application) {
    page("Home", json!({})).await;
    configure(json!({ "menus": [menu("header", json!([{ "type": "account" }]))] })).await;

    app.get("/")
        .await
        .assert_see_html(r#"href="/login""#)
        .assert_dont_see_html(r#"href="/register""#);

    configure(json!({ "allow_registration": true })).await;
    app.get("/").await.assert_see_html(r#"href="/register""#);

    let user = User::factory().create().await.unwrap();
    app.get("/")
        .acting_as(&user)
        .await
        .assert_see_html(r#"href="/account""#)
        .assert_see_html(r#"action="/logout""#)
        .assert_dont_see_html(r#"href="/login""#);
}

#[laravel::test]
async fn the_resolver_validates_icons_badges_and_appearance(_: Application) {
    configure(json!({ "menus": [menu("footer", json!([
        { "type": "heading", "label": "Company" },
        { "type": "link", "label": "Blog", "url": "/blog", "icon": "not-an-icon", "badge": "3", "badgeColor": "neon" },
        { "type": "link", "label": "Shop", "url": "/shop", "icon": "home", "badgeColor": "blue", "appearance": "icon" },
        { "type": "link", "label": "Chat", "url": "/chat", "appearance": "icon", "icon_svg": "<svg></svg>" },
        { "type": "page", "label": "Gone", "page_id": 999_999 },
    ]))] }))
    .await;
    let settings = SiteSettings::current().await.unwrap();

    let items = MenuResolver::new(&settings, false).menu("footer").await.unwrap();

    let summary: Vec<_> = items
        .iter()
        .map(|item| {
            (
                item.r#type.as_str(),
                item.label.as_str(),
                item.appearance.as_str(),
                item.icon.as_deref(),
                item.badge_color.as_str(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("heading", "Company", "link", None, "zinc"),
            ("link", "Blog", "link", None, "zinc"),
            ("link", "Shop", "link", Some("home"), "blue"),
            ("link", "Chat", "icon", None, "zinc"),
        ]
    );
    assert_eq!(items[3].icon_svg, "<svg></svg>");
    assert!(
        MenuResolver::new(&settings, false)
            .menu_for_display("missing")
            .await
            .unwrap()
            .is_none()
    );
}

#[laravel::test]
async fn menus_fall_back_to_the_default_locale_and_list_languages(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    page("Home", json!({})).await;
    configure(json!({ "menus": [menu("header", json!([{ "type": "link", "label": "Contact", "url": "/contact" }]))] }))
        .await;

    app.get("/fr")
        .await
        .assert_ok()
        .assert_see_html(r#"<html lang="fr""#)
        .assert_see("Contact")
        .assert_see_html("data-dropdown")
        .assert_see_html(r#"href="http://localhost/" hreflang="en""#)
        .assert_see("Français");
}

#[laravel::test]
async fn other_languages_fall_back_to_a_main_language_that_is_not_english(app: Application) {
    if localization::default_locale() != "fr" {
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "site_layout::other_languages_fall_back_to_a_main_language_that_is_not_english",
            ])
            .env("APP_LOCALE", "fr")
            .env("DATABASE_URL", "sqlite::memory:")
            .output()
            .unwrap();
        let output = String::from_utf8_lossy(&run.stdout);
        assert!(run.status.success() && output.contains("1 passed"), "{output}");

        return;
    }

    update!(Locale::query().filter(Locale::code.is_in(["en", "nl"])) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    for _ in ["fresh", "cached"] {
        assert_eq!(localization::active_locale_codes().await.unwrap(), ["fr", "en", "nl"]);
    }
    let mut home = page("Home", json!({})).await;
    update!(home {
        metadata: json!({ "published_locales": ["en", "fr", "nl"] })
    })
    .await
    .unwrap();
    configure(json!({
        "title": { "en": "Linden", "fr": "Tilleul" },
        "menus": [{ "key": "header", "items": { "fr": [{ "type": "link", "label": "Nous joindre", "url": "/contact" }] } }],
    }))
    .await;

    app.get("/en").await.assert_ok().assert_see("Nous joindre");
    app.get("/nl")
        .await
        .assert_ok()
        .assert_see("Nous joindre")
        .assert_see("Tilleul")
        .assert_dont_see("Linden");
}

#[laravel::test]
async fn the_footer_renders_groups_social_links_and_credit(app: Application) {
    page("Home", json!({})).await;
    configure(json!({
        "footer_layout": "columns",
        "footer_credit": "Built by Acme",
        "footer_credit_url": "javascript:alert(1)",
        "social": { "x": "https://x.com/acme" },
        "menus": [menu("footer", json!([
            { "type": "heading", "label": "Company" },
            { "type": "link", "label": "Careers", "url": "/careers" },
        ]))],
    }))
    .await;

    app.get("/")
        .await
        .assert_see_html(r#"data-site-footer data-layout="columns""#)
        .assert_see_in_order(&["Company", "Careers"])
        .assert_see_html("/images/socials/x-twitter-")
        .assert_see("Built by Acme")
        .assert_dont_see("javascript:alert");
}

#[laravel::test]
async fn the_logo_states_its_size_in_the_header_and_footer(app: Application) {
    page("Home", json!({})).await;
    for (source, width, height) in [("media/logo.png", 1280u32, 640u32), ("media/logo-dark.png", 900, 300)] {
        Media::factory()
            .state(move |media, _| media.source(source).width(width).height(height))
            .create()
            .await
            .unwrap();
    }
    configure(json!({
        "theme_dark": "auto",
        "logo_header": { "source": "media/logo.png" },
        "logo_header_dark": { "source": "media/logo-dark.png" },
        "logo_footer": { "source": "media/logo.png", "crop": {
            "default": { "crop_x": 0, "crop_y": 0, "crop_w": 1280, "crop_h": 320 },
        } },
    }))
    .await;

    let html = app.get("/").await.text();
    let header = html.split("<header").nth(1).unwrap().split("</header>").next().unwrap();
    let footer = html.split("<footer").nth(1).unwrap().split("</footer>").next().unwrap();

    assert!(header.contains(r#"width="640" height="320""#));
    assert!(header.contains(r#"width="900" height="300""#));
    assert!(footer.contains(r#"width="1280" height="320""#));
}

#[laravel::test]
async fn page_transitions_are_off_until_turned_on(app: Application) {
    page("Home", json!({})).await;

    app.get("/").await.assert_ok().assert_dont_see_html("@view-transition");

    configure(json!({ "page_transitions": true })).await;

    app.get("/")
        .await
        .assert_see_html("@media (prefers-reduced-motion: no-preference) { @view-transition { navigation: auto; } }");
}

#[laravel::test]
async fn sidebars_come_from_the_page_layout(app: Application) {
    page("Home", json!({})).await;
    page("Guide", json!({ "sidebar": { "menus": ["docs", "missing"] } })).await;
    configure(json!({ "menus": [{
        "key": "docs",
        "display": { "position": "right", "mobile": "toggle" },
        "items": { "en": [
            { "type": "heading", "label": "Basics" },
            { "type": "link", "label": "Guide", "url": "/guide" },
            { "type": "link", "label": "Install", "url": "/guide#install" },
        ] },
    }] }))
    .await;

    app.get("/guide")
        .await
        .assert_ok()
        .assert_see_html("data-site-sidebar")
        .assert_see_html(r#"id="sidebar-right-1""#)
        .assert_see_html(r#"data-spy="install""#)
        .assert_see_in_order(&["Basics", "Guide"]);

    app.get("/").await.assert_dont_see_html("data-site-sidebar");
}

#[laravel::test]
async fn page_layout_options_shape_the_document(app: Application) {
    page(
        "Landing",
        json!({
            "hideHeader": true,
            "hideFooter": "1",
            "backgroundColor": " #fff000 ",
            "customCss": "body { color: red; }</style><script>alert(1)</script>",
        }),
    )
    .await;

    app.get("/landing")
        .await
        .assert_ok()
        .assert_dont_see_html("data-site-header")
        .assert_dont_see_html("data-site-footer")
        .assert_see_html("background-color:#fff000")
        .assert_see_html("body { color: red; }")
        .assert_dont_see_html("</style><script>");
}

#[laravel::test]
async fn page_css_stays_inside_its_style_tag_when_the_closing_tag_is_split(app: Application) {
    page(
        "Split",
        json!({
            "customCss": ".a { background: url(\"data:image/svg+xml,<svg></svg>\"); } </sty</stylele><script>alert(1)</script>",
        }),
    )
    .await;

    app.get("/split")
        .await
        .assert_ok()
        .assert_see_html(r#"url("data:image/svg+xml,\3C svg>\3C /svg>")"#)
        .assert_dont_see_html("<script>alert(1)");
}

#[laravel::test]
async fn unknown_and_unpublished_pages_are_not_found(app: Application) {
    app.get("/missing").await.assert_status(404);

    let draft = Page::factory().create().await.unwrap();
    draft
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), "Draft".to_owned())]),
        )]))
        .await
        .unwrap();
    draft.set_slugs().await.unwrap();

    app.get("/draft").await.assert_status(404);
}

#[laravel::test]
async fn layouts_normalize_background_images_and_custom_css(_: Application) {
    let layout = normalize_layout(&json!({
        "backgroundImage": { "source": "hero shot.png", "crop": { "default": { "crop_w": 800, "crop_h": "600", "crop_x": 10, "crop_y": 0 } } },
        "backgroundFixed": true,
        "customCss": "  a{}</STYLE>  ",
        "structuredData": " {\"@type\":\"Thing\"} ",
        "sidebar": { "menus": ["docs", "", 4] },
    }));

    assert_eq!(
        layout.background_image.as_deref(),
        Some(app::services::image_service::url("w=1920,q=80,fm=webp,crop=800-600-10-0", "hero shot.png").as_str())
    );
    assert!(
        layout
            .background_image
            .as_deref()
            .unwrap()
            .starts_with("/img/w=1920,q=80,fm=webp,crop=800-600-10-0/hero%20shot.png?signature=")
    );
    assert!(layout.background_fixed && !layout.hide_header);
    assert_eq!(layout.custom_css, "a{}>");
    assert_eq!(layout.structured_data, r#"{"@type":"Thing"}"#);
    assert_eq!(layout.sidebar_menus, vec!["docs"]);
    assert_eq!(normalize_layout(&json!("nope")), Default::default());
}

#[laravel::test]
async fn cookie_consent_shows_the_banner_and_holds_back_custom_code(app: Application) {
    page("Home", json!({})).await;
    configure(json!({
        "head_scripts": "<script>trackHead()</script>",
        "body_scripts": "<script>chatWidget()</script>",
    }))
    .await;

    app.get("/")
        .await
        .assert_see_html("<script>trackHead()</script>")
        .assert_dont_see_html(r#"<template data-consent="head">"#)
        .assert_dont_see_html("data-cookie-consent")
        .assert_dont_see_html("data-cookie-settings");

    configure(json!({
        "cookie_consent_enabled": true,
        "cookie_consent_accept": { "en": "Sure" },
        "footer_layout": "columns",
    }))
    .await;

    app.get("/")
        .await
        .assert_see_in_order(&[
            r#"<template data-consent="head">"#,
            "<script>trackHead()</script>",
            "</template>",
        ])
        .assert_see_html(r#"<template data-consent="body"><script>chatWidget()</script></template>"#)
        .assert_see_html("data-cookie-consent")
        .assert_see("We use cookies to understand how visitors use this site.")
        .assert_see_in_order(&["Decline", "Sure"])
        .assert_see_html("data-cookie-settings");

    configure(json!({ "cookie_consent_message": { "en": "<p>Read our <a href=\"/privacy\">policy</a>.</p>" } })).await;

    app.get("/")
        .await
        .assert_see_html(r#"<p>Read our <a href="/privacy">policy</a>.</p>"#)
        .assert_dont_see("We use cookies to understand");
}

#[laravel::test]
async fn analytics_waits_for_cookie_consent(app: Application) {
    page("Home", json!({})).await;
    configure(json!({ "google_analytics_id": "G-TEST123", "cookie_consent_enabled": true })).await;

    app.get("/")
        .await
        .assert_see_in_order(&[
            r#"<template data-consent="head">"#,
            "googletagmanager.com/gtag/js?id=G-TEST123",
            "</template>",
        ])
        .assert_see_html(r#"data-consent-choice="accept""#)
        .assert_see_html(r#"data-consent-choice="decline""#);

    let body = app.get("/").await.text();
    let template = body.find(r#"<template data-consent="head">"#).unwrap();
    assert!(body.find("googletagmanager.com").unwrap() > template);
    assert_eq!(body.matches("googletagmanager.com/gtag/js").count(), 1);
}

#[laravel::test]
async fn the_resolver_reads_menus_stored_as_maps_and_odd_page_ids(_: Application) {
    let slugless = Page::factory()
        .published()
        .state(|page, _| page.metadata(Some(json!({ "published_locales": ["en"] }))))
        .create()
        .await
        .unwrap();
    configure(json!({ "menus": [{ "key": "footer", "items": { "en": {
        "a": { "type": "page", "label": "Untitled", "page_id": slugless.id },
        "b": { "type": "page", "label": "Flag", "page_id": true },
        "c": { "type": "page", "label": "Nothing", "page_id": null },
        "d": { "type": "widget", "label": "Widget" },
        "e": { "type": "account", "appearance": "button" },
    } } }] }))
    .await;
    let settings = SiteSettings::current().await.unwrap();
    let resolver = MenuResolver::new(&settings, false);

    let items = resolver.menu("footer").await.unwrap();

    assert_eq!(
        items
            .iter()
            .map(|item| (item.label.as_str(), item.appearance.as_str()))
            .collect::<Vec<_>>(),
        vec![("Log in", "button")]
    );
    assert!(resolver.menu("missing").await.unwrap().is_empty());
}

#[laravel::test]
async fn left_sidebars_backgrounds_credits_and_language_names(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true, endonym: Some(String::new()) })
        .await
        .unwrap();
    Locale::factory()
        .state(|locale, _| locale.code("zz").name(""))
        .create()
        .await
        .unwrap();
    localization::flush_locales().await;
    page("Home", json!({})).await;
    page(
        "Guide",
        json!({
            "sidebar": { "menus": ["docs"] },
            "backgroundImage": { "source": "media/backdrop.jpg" },
            "backgroundFixed": true,
        }),
    )
    .await;
    configure(json!({
        "footer_credit": "Built by Acme",
        "footer_credit_url": "https://acme.example",
        "menus": [{
            "key": "docs",
            "display": { "mobile": "toggle" },
            "items": { "en": [
                { "type": "link", "label": "Install", "url": "/install" },
                { "type": "link", "label": "Usage", "url": "/usage" },
            ] },
        }],
    }))
    .await;

    let response = app.get("/guide").await;
    response
        .assert_ok()
        .assert_see_html(r#"id="sidebar-left-1""#)
        .assert_see("Menu")
        .assert_see_html("background-attachment:fixed")
        .assert_see_html(r#"href="https://acme.example""#)
        .assert_see("French");
    app.get("/cart")
        .await
        .assert_ok()
        .assert_see("French")
        .assert_see_html(r#"hreflang="zz""#);
}

#[laravel::test]
async fn logout_items_post_a_form_with_the_csrf_token_in_the_header_and_sidebars(app: Application) {
    page("Home", json!({})).await;
    page("Guide", json!({ "sidebar": { "menus": ["docs"] } })).await;
    configure(json!({ "menus": [
        menu("header", json!([{ "type": "account" }])),
        menu("docs", json!([{ "type": "account" }])),
    ] }))
    .await;
    let member = User::factory().create().await.unwrap();

    let html = app.get("/guide").acting_as(&member).await.assert_ok().text();
    let forms: Vec<&str> = html.split(r#"<form method="POST" action="/logout""#).skip(1).collect();

    assert!(forms.len() >= 2, "{}", forms.len());
    assert!(forms.iter().any(|form| form.contains("-ms-px flex w-full")));
    for form in forms {
        let form = &form[..form.find("</form>").unwrap()];
        assert!(form.contains(r#"name="_token""#), "{form}");
    }
}

fn sidebar_html(html: &str) -> &str {
    let start = html.find("<aside data-site-sidebar").expect("sidebar");
    let end = html[start..].find("</aside>").unwrap();

    &html[start..start + end]
}

#[laravel::test]
async fn a_sidebar_follows_its_menus_display_settings(app: Application) {
    page("Home", json!({})).await;
    page("Handbook", json!({ "sidebar": { "menus": ["docs-nav"] } })).await;
    configure(json!({ "menus": [{
        "key": "docs-nav",
        "display": { "background": false, "position": "right", "sticky": true, "mobile": "hide" },
        "items": { "en": [
            { "type": "link", "appearance": "link", "target": "_self", "label": "Installation", "url": "https://example.com/install", "icon": "home", "badge": "New", "badgeColor": "green" },
        ] },
    }] }))
    .await;

    let html = app.get("/handbook").await.assert_ok().text();
    let sidebar = sidebar_html(&html);

    assert!(sidebar.contains("Installation"));
    assert!(sidebar.contains(r#"href="https://example.com/install""#));
    assert!(sidebar.contains("New"));
    assert!(sidebar.contains("md:sticky"));
    assert!(sidebar.contains("hidden md:block"));
    assert!(!sidebar.contains("bg-(--wire-card-bg)"));
    assert!(!sidebar.contains("md:hidden"));
    assert!(html.contains(r#"<main class="flex-1 flex flex-col">"#));
}

#[laravel::test]
async fn a_sidebar_marks_the_current_page_and_stacks_links_on_phones(app: Application) {
    page("Home", json!({})).await;
    let handbook = page("Handbook", json!({ "sidebar": { "menus": ["docs-nav"] } })).await;
    configure(json!({ "menus": [{
        "key": "docs-nav",
        "display": { "background": true, "position": "left", "sticky": false, "mobile": "collapse" },
        "items": { "en": [
            { "type": "page", "appearance": "link", "target": "_self", "label": "This page", "page_id": handbook.id },
            { "type": "link", "appearance": "link", "target": "_self", "label": "Installation", "url": "https://example.com/install" },
        ] },
    }] }))
    .await;

    let html = app.get("/handbook").await.assert_ok().text();
    let sidebar = sidebar_html(&html);

    assert!(sidebar.contains(r#"aria-current="page""#));
    let phones = &sidebar[sidebar
        .find(r#"<nav class="flex flex-wrap items-center gap-x-6 gap-y-2 md:hidden"#)
        .expect("phone nav")..];
    assert!(phones.contains("Installation"));
    assert!(phones.contains(r#"aria-current="page""#));
    assert!(sidebar.contains("bg-(--wire-card-bg)"));
}

async fn french_site() {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
}

#[laravel::test]
async fn french_visitors_get_the_french_menu_and_only_pages_live_in_french(app: Application) {
    french_site().await;
    page("Home", json!({})).await;
    let english_only = Page::factory()
        .published()
        .state(|page, _| page.metadata(Some(json!({ "published_locales": ["en"] }))))
        .create()
        .await
        .unwrap();
    english_only
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), "Pricing".to_owned())]),
        )]))
        .await
        .unwrap();
    english_only.set_slugs().await.unwrap();
    configure(json!({ "menus": [{
        "key": "header",
        "items": {
            "en": [
                { "type": "link", "label": "Contact us", "url": "/contact" },
                { "type": "page", "label": "Pricing page", "page_id": english_only.id },
            ],
            "fr": [
                { "type": "link", "label": "Nous joindre", "url": "/fr/contact" },
                { "type": "page", "label": "Page tarifs", "page_id": english_only.id },
            ],
        },
    }] }))
    .await;

    let english = app.get("/").await.assert_ok().text();
    assert!(english.contains("Contact us") && english.contains("Pricing page"));

    let french = app.get("/fr").await.assert_ok().text();
    assert!(french.contains("Nous joindre"));
    assert!(!french.contains("Contact us"));
    assert!(!french.contains("Page tarifs"));
}

#[laravel::test]
async fn the_language_switcher_points_at_each_languages_own_address(app: Application) {
    french_site().await;
    page("Home", json!({})).await;
    let about = Page::factory()
        .published()
        .state(|page, _| page.metadata(Some(json!({ "published_locales": ["en", "fr"] }))))
        .create()
        .await
        .unwrap();
    about
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([
                ("en".to_owned(), "About".to_owned()),
                ("fr".to_owned(), "A propos".to_owned()),
            ]),
        )]))
        .await
        .unwrap();
    about.set_slugs().await.unwrap();

    app.get("/about")
        .await
        .assert_ok()
        .assert_see_html(r#"href="http://localhost/fr/a-propos" hreflang="fr""#)
        .assert_dont_see_html(r#"href="http://localhost/fr" hreflang="fr""#);
}

async fn home_in(locales: &[&str]) {
    let mut home = Page::query().first_or_fail().await.unwrap();
    update!(home {
        metadata: Some(json!({ "published_locales": locales }))
    })
    .await
    .unwrap();
    laravel::cache::flush().await.unwrap();
}

#[laravel::test]
async fn the_logo_leads_to_the_homepage_in_the_visitors_language(app: Application) {
    french_site().await;
    page("Home", json!({})).await;
    home_in(&["en", "fr"]).await;

    for address in ["/fr", "/fr/cart", "/fr/missing", "/fr/login"] {
        let html = app.get(address).await.text();
        assert!(html.contains(r#"<a href="/fr" class="#), "{address}");
        assert!(!html.contains(r#"<a href="/" class="#), "{address}");
    }
    app.get("/cart").await.assert_see_html(r#"<a href="/" class="#);
}

#[laravel::test]
async fn links_home_use_the_main_language_when_the_homepage_has_no_translation(app: Application) {
    french_site().await;
    page("Home", json!({})).await;
    home_in(&["en"]).await;
    let member = User::factory().create().await.unwrap();

    app.get("/fr").await.assert_not_found();
    for address in ["/fr/cart", "/fr/login"] {
        let html = app.get(address).await.assert_ok().text();
        assert!(html.contains(r#"<a href="/" class="#), "{address}");
        assert!(!html.contains(r#"<a href="/fr" class="#), "{address}");
    }
    app.get("/fr/login").acting_as(&member).await.assert_redirect_to("/");
    app.post("/fr/logout").acting_as(&member).await.assert_redirect_to("/");
}

#[laravel::test]
async fn the_language_menu_leaves_out_languages_with_nothing_to_show(app: Application) {
    french_site().await;
    page("Home", json!({})).await;
    let mut about = page("About", json!({})).await;
    update!(about {
        metadata: Some(json!({ "published_locales": ["en"] }))
    })
    .await
    .unwrap();
    let french = r#"hreflang="fr" class"#;
    let menu = r#"data-dialog-open="site-menu""#;

    home_in(&["en"]).await;
    for address in ["/", "/about"] {
        app.get(address)
            .await
            .assert_ok()
            .assert_dont_see_html(french)
            .assert_dont_see_html("<details data-dropdown")
            .assert_dont_see_html(menu);
    }
    app.get("/cart")
        .await
        .assert_ok()
        .assert_see_html(r#"href="http://localhost/fr/cart" hreflang="fr" class"#);

    home_in(&["en", "fr"]).await;
    app.get("/about")
        .await
        .assert_ok()
        .assert_see_html(r#"href="/fr" hreflang="fr" class"#)
        .assert_see_html(menu);

    home_in(&["fr"]).await;
    app.get("/fr")
        .await
        .assert_ok()
        .assert_see_html(r#"<html lang="fr""#)
        .assert_dont_see_html(r#"hreflang="en" class"#);
}

#[laravel::test]
async fn analytics_load_straight_away_unless_consent_is_on(app: Application) {
    page("Home", json!({})).await;
    configure(json!({ "google_analytics_id": "G-TEST123" })).await;
    let tag = r#"<script async src="https://www.googletagmanager.com/gtag/js?id=G-TEST123"></script>"#;

    let open = app.get("/").await.assert_ok().text();
    assert!(open.contains(tag));
    assert!(!open.contains("<template data-consent"));

    configure(json!({ "cookie_consent_enabled": true })).await;
    let held = app.get("/").await.assert_ok().text();
    let template = &held[held.find(r#"<template data-consent="head">"#).expect("held back")..];
    assert!(template[..template.find("</template>").unwrap()].contains(tag));
    assert_eq!(held.matches(tag).count(), 1);
}
