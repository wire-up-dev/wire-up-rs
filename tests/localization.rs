use app::localization::{self, ActiveLocale, UiLines};
use app::models::Locale;
use app::services::settings;
use app::services::ui_strings::{self, CatalogGroup};
use laravel::model::update;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::view::minijinja::{Environment, context};
use serde_json::json;

fn fixtures() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/views")
}

async fn probe() -> String {
    format!(
        "{}|{}|{}",
        localization::current_locale(),
        localization::locale_direction(None).await,
        localization::t("Sign in").await
    )
}

async fn translated() -> laravel::view::View {
    view("fixtures::translated", data! {})
}

fn localized_app() -> Application {
    app::testing::configure()
        .with_views(|views, _| {
            views.namespace("fixtures", fixtures());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/probe", probe);
                route.get("/translated", translated);
                route.post("/probe", probe);
            });
        })
        .create()
}

async fn locales() {
    update!(Locale::query().filter(Locale::code.is_in(["fr", "ar"])) { active: true })
        .await
        .unwrap();
}

async fn translations() {
    settings::set(vec![(
        "ui_translations".to_owned(),
        json!({
            "fr": { "Sign in": "Se connecter", "Hello, :name": "Bonjour, :Name", "Empty": "" },
            "ar": { "Sign in": "تسجيل الدخول" },
        }),
    )])
    .await
    .unwrap();
}

#[laravel::test]
async fn active_locales_are_cached_and_refreshed_when_a_locale_changes(_: Application) {
    locales().await;

    let codes = localization::active_locale_codes().await.unwrap();
    assert_eq!(codes.len(), 3);
    assert!(codes.iter().all(|code| ["en", "fr", "ar"].contains(&code.as_str())));
    assert!(localization::is_multilingual().await.unwrap());
    assert!(localization::is_active_locale("fr").await);
    assert!(!localization::is_active_locale("de").await);
    assert!(laravel::cache::has("site-locales").await.unwrap());

    let mut german = Locale::query().filter(Locale::code.eq("de")).sole().await.unwrap();
    update!(german { active: true }).await.unwrap();

    assert!(localization::is_active_locale("de").await);
}

#[laravel::test]
async fn locale_details_come_from_the_active_locale_rows(_: Application) {
    locales().await;

    assert_eq!(
        localization::active_locale("fr").await,
        Some(ActiveLocale {
            code: "fr".to_owned(),
            name: "French".to_owned(),
            endonym: Some("Français".to_owned()),
            regional: Some("fr-FR".to_owned()),
            rtl: false,
        })
    );
    assert_eq!(localization::locale_name(Some("ar")).await.as_deref(), Some("Arabic"));
    assert_eq!(
        localization::locale_endonym(Some("fr")).await.as_deref(),
        Some("Français")
    );
    assert_eq!(
        localization::locale_regional(Some("fr")).await.as_deref(),
        Some("fr-FR")
    );
    assert_eq!(localization::locale_regional(Some("de")).await, None);
    assert_eq!(localization::locale_direction(Some("ar")).await, "rtl");
    assert_eq!(localization::locale_direction(Some("fr")).await, "ltr");
    assert_eq!(localization::locale_name(Some("de")).await, None);
    assert_eq!(
        localization::with_locale("ar", localization::locale_direction(None)).await,
        "rtl"
    );
}

#[laravel::test]
async fn urls_are_localized_with_the_default_locale_unprefixed(_: Application) {
    locales().await;

    assert_eq!(localization::localized_url("/about", "fr").await, "/fr/about");
    assert_eq!(localization::localized_url("/fr/about", "en").await, "/about");
    assert_eq!(localization::localized_url("/fr/about", "ar").await, "/ar/about");
    assert_eq!(localization::localized_url("/", "fr").await, "/fr");
    assert_eq!(localization::localized_url("/fr", "en").await, "/");
    assert_eq!(localization::localized_url("/de/about", "fr").await, "/fr/de/about");
    assert_eq!(
        localization::localized_url("https://example.com/fr/blog/post?page=2#top", "en").await,
        "https://example.com/blog/post?page=2#top"
    );
    assert_eq!(
        localization::localized_url("https://example.com", "fr").await,
        "https://example.com/fr"
    );
    assert_eq!(localization::strip_default_locale("/en/about?x=1"), "/about?x=1");
    assert_eq!(localization::strip_default_locale("/en"), "/");
    assert_eq!(localization::strip_default_locale("/english/about"), "/english/about");
}

#[laravel::test(app = localized_app)]
async fn a_non_default_locale_prefix_sets_the_locale_and_routes_without_it(app: Application) {
    locales().await;
    translations().await;

    app.get("/fr/probe").await.assert_ok().assert_see("fr|ltr|Se connecter");
    app.get("/ar/probe").await.assert_ok().assert_see("ar|rtl|تسجيل الدخول");
    app.get("/probe").await.assert_ok().assert_see("en|ltr|Sign in");
    app.get("/de/probe").await.assert_not_found();
}

#[laravel::test(app = localized_app)]
async fn the_default_locale_prefix_redirects_to_the_unprefixed_url(app: Application) {
    locales().await;

    app.get("/en/probe?page=2")
        .await
        .assert_redirect_to("/probe?page=2")
        .assert_header("vary", "Accept-Language");
    app.get("/en").await.assert_redirect_to("/");
    app.post("/en/probe").await.assert_status(405);
}

#[laravel::test(app = localized_app)]
async fn templates_translate_with_t_and_know_the_text_direction(app: Application) {
    locales().await;
    translations().await;

    app.get("/fr/translated")
        .await
        .assert_ok()
        .assert_see(r#"lang="fr" dir="ltr""#)
        .assert_see("Se connecter")
        .assert_see("Bonjour, Ana")
        .assert_see("Untranslated");
    app.get("/ar/translated").await.assert_see(r#"dir="rtl""#);
    app.get("/translated")
        .await
        .assert_see(r#"lang="en""#)
        .assert_see("<p>Sign in</p>")
        .assert_see("Hello, ana");
}

#[laravel::test]
async fn interface_lines_skip_empty_translations(_: Application) {
    translations().await;

    let french = localization::ui_lines("fr").await;
    assert_eq!(french.get("Sign in").map(String::as_str), Some("Se connecter"));
    assert!(!french.contains_key("Empty"));
    assert!(localization::ui_lines("es").await.is_empty());
    assert_eq!(localization::with_locale("fr", localization::t("Empty")).await, "Empty");
    assert_eq!(
        localization::with_locale("fr", localization::t_with("Hello, :name", &[("name", "léa")])).await,
        "Bonjour, Léa"
    );
}

#[test]
fn placeholders_follow_the_laravel_replacement_rules() {
    let replace = [("name", "ana"), ("names", "ana and léa")];

    assert_eq!(localization::replace_placeholders("Hi :name", &replace), "Hi ana");
    assert_eq!(localization::replace_placeholders("Hi :Name", &replace), "Hi Ana");
    assert_eq!(localization::replace_placeholders("Hi :NAME", &replace), "Hi ANA");
    assert_eq!(
        localization::replace_placeholders("Hi :names", &replace),
        "Hi ana and léa"
    );
    assert_eq!(
        localization::replace_placeholders("Time 10:30 :other", &replace),
        "Time 10:30 :other"
    );

    let lines = UiLines::from([("Hi :name".to_owned(), "Salut :name".to_owned())]);
    assert_eq!(localization::translate(&lines, "Hi :name", &replace), "Salut ana");
    assert_eq!(localization::translate(&lines, "Bye", &[]), "Bye");
}

#[test]
fn the_template_function_reads_the_shared_interface_lines() {
    let mut environment = Environment::new();
    environment.add_function("t", localization::template_t);
    environment
        .add_template(
            "page",
            r#"{{ t("Sign in") }}|{{ t("Hi :name", name=who) }}|{{ t("Other") }}"#,
        )
        .unwrap();

    let template = environment.get_template("page").unwrap();
    let ui_strings = json!({ "Sign in": "Se connecter", "Hi :name": "Salut :name" });

    assert_eq!(
        template
            .render(context! { ui_strings => ui_strings, who => "ana" })
            .unwrap(),
        "Se connecter|Salut ana|Other"
    );
    assert_eq!(
        template.render(context! { who => "ana" }).unwrap(),
        "Sign in|Hi ana|Other"
    );
}

#[test]
fn the_catalogue_groups_template_strings_by_area_without_duplicates() {
    assert_eq!(
        ui_strings::scan(&fixtures()),
        vec![
            CatalogGroup {
                group: "Account".to_owned(),
                strings: vec!["Sign out".to_owned(), "Your account".to_owned()],
            },
            CatalogGroup {
                group: "Cart".to_owned(),
                strings: vec!["Your cart".to_owned()],
            },
            CatalogGroup {
                group: "Sign in".to_owned(),
                strings: vec!["Email".to_owned(), "Sign in".to_owned()],
            },
            CatalogGroup {
                group: "Site".to_owned(),
                strings: vec!["About us".to_owned(), "It's \"quoted\"".to_owned(), "Menu".to_owned()],
            },
        ]
    );
}

#[test]
fn the_catalogue_reads_single_files_and_skips_unreadable_ones() {
    let views = std::env::temp_dir().join(format!("wireup-ui-strings-{}", laravel::str::random(16)));
    std::fs::create_dir_all(views.join("site")).unwrap();
    std::fs::write(views.join("auth"), r#"{{ t("Welcome back") }}"#).unwrap();
    std::fs::write(views.join("site/broken.html"), [0xff, 0xfe, 0x00]).unwrap();

    let catalog = ui_strings::scan(&views);
    std::fs::remove_dir_all(&views).unwrap();

    assert_eq!(
        catalog,
        vec![CatalogGroup {
            group: "Sign in".to_owned(),
            strings: vec!["Welcome back".to_owned()],
        }]
    );
}

#[test]
fn extraction_reads_both_quote_styles_and_ignores_other_calls() {
    assert_eq!(
        ui_strings::extract(
            r#"{{ t("A") }} {{ t( 'B\'s' ) }} {{ format("C") }} {{ x.t("D") }} {{ t(name) }} {{t("E\nF")}}"#
        ),
        ["A", "B's", "E\nF"]
    );
}

#[test]
fn extraction_reads_tabs_and_returns_and_skips_unfinished_strings() {
    assert_eq!(
        ui_strings::extract(r#"{{ t("A\tB\rC") }} {{ t("never closed"#),
        ["A\tB\rC"]
    );
    assert_eq!(ui_strings::extract(r#"{{ t("ends in \"#), Vec::<String>::new());
    assert!(ui_strings::code_messages(r#"t("Never closed"#).is_empty());
    assert_eq!(
        ui_strings::with_code_messages(
            vec![CatalogGroup {
                group: "Site".to_owned(),
                strings: vec!["Already listed".to_owned()],
            }],
            ui_strings::FORM_MESSAGES,
            &[r#"t("Already listed")"#],
        )
        .len(),
        1
    );
}

#[test]
fn code_messages_come_from_translating_calls_and_sentence_constants() {
    let source = r#"
        pub const SAVED: &str = "Your details have been saved.";
        const SESSION_KEY: &str = "account.codes";
        async fn submit() {
            errors.add("form", t("Pick a time first.").await);
            t_with("Only :count left.", &[("count", "2")]).await;
            refuse("time", "That time is no longer available.").await;
            saved(SAVED).await;
            content.get("Ignored getter");
            log("Not translated at all");
        }
    "#;

    assert_eq!(
        ui_strings::code_messages(source),
        [
            "Your details have been saved.",
            "Pick a time first.",
            "Only :count left.",
            "That time is no longer available.",
            "Your details have been saved.",
        ]
    );

    let catalog = ui_strings::with_code_messages(
        vec![CatalogGroup {
            group: "Site".to_owned(),
            strings: vec!["Pick a time first.".to_owned()],
        }],
        ui_strings::FORM_MESSAGES,
        &[source],
    );
    assert_eq!(
        catalog[1],
        CatalogGroup {
            group: "Form messages".to_owned(),
            strings: vec![
                "Only :count left.".to_owned(),
                "That time is no longer available.".to_owned(),
                "Your details have been saved.".to_owned(),
            ],
        }
    );
}

#[laravel::test]
async fn messages_set_in_code_are_listed_for_translation(_app: Application) {
    let form_messages = ui_strings::catalog()
        .iter()
        .find(|group| group.group == "Form messages")
        .unwrap();

    for message in [
        "Enter your email address.",
        "Fill in “:attribute”.",
        "Tick this box to continue.",
        "Too many attempts. Please try again in :seconds seconds.",
        "That time was just taken. Please pick another.",
        "This link has expired or is no longer valid. Request a new one.",
    ] {
        assert!(
            form_messages.strings.iter().any(|string| string == message),
            "{message}"
        );
    }
}

#[laravel::test]
async fn emails_and_page_messages_are_listed_for_translation(_app: Application) {
    for (group, messages) in [
        (
            "Emails",
            [
                "Your booking is confirmed: :service",
                "Thank you for your order",
                "Your order :reference is confirmed. Here is what you bought.",
                "Thanks for your message",
                "You have been invited to join :app_name",
                "Reset your password",
                "All rights reserved.",
            ]
            .as_slice(),
        ),
        (
            "Form messages",
            &[
                "Page not found",
                "You don’t have permission to view this page.",
                "This booking is cancelled.",
                "Your email",
                ":item just sold out, so your cart has been updated.",
                "Enter a new password.",
                "Use at least :min characters.",
                "The passwords don’t match.",
                "Log In",
            ],
        ),
    ] {
        let listed = ui_strings::catalog().iter().find(|entry| entry.group == group).unwrap();

        for message in messages {
            assert!(
                listed.strings.iter().any(|string| string == message),
                "{group}: {message}"
            );
        }
    }
}
