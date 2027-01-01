use app::jobs::FetchSiteFonts;
use app::models::{Role, User};
use app::services::site_fonts::{self, FontError};
use app::services::site_settings::SiteSettings;
use app::services::{font_metrics, page_cache, settings, theme_css};
use laravel::db::Json;
use laravel::http::client::{self, HttpFake};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const STYLESHEETS: &str = "https://fonts.googleapis.com/*";
const FILES: &str = "https://fonts.gstatic.com/*";
const MEASURED: &str = "https://fonts.googleapis.com/*&text=*";
const MEASURED_FILES: &str = "https://fonts.gstatic.com/l/*";

fn fonts_app() -> Application {
    app::testing::configure()
        .with_env("WIREUP_LOCAL_FONTS", "true")
        .create()
}

fn face(weight: u16, file: &str, range: &str) -> String {
    format!(
        "/* latin */\n@font-face {{\n  font-family: 'Inter';\n  font-style: normal;\n  font-weight: {weight};\n  font-display: swap;\n  src: url(https://fonts.gstatic.com/s/{file}) format('woff2');\n  unicode-range: {range};\n}}\n"
    )
}

fn inter() -> String {
    [
        face(400, "inter/greek.woff2", "U+0370-0377, U+037A-037F"),
        face(400, "inter/latin.woff2", "U+0000-00FF"),
        face(700, "inter/greek.woff2", "U+0370-0377, U+037A-037F"),
        face(700, "inter/latin.woff2", "U+0000-00FF"),
    ]
    .concat()
}

fn small_font() -> Vec<u8> {
    let words = |values: &[u16]| -> Vec<u8> { values.iter().flat_map(|value| value.to_be_bytes()).collect() };
    let glyphs = 95;
    let mut head = vec![0; 54];
    head[18..20].copy_from_slice(&1000_u16.to_be_bytes());
    let mut hhea = vec![0; 36];
    hhea[4..10].copy_from_slice(&words(&[950, 250_u16.wrapping_neg(), 0]));
    hhea[34..36].copy_from_slice(&u16::to_be_bytes(glyphs));
    let hmtx = words(&[500, 0].repeat(usize::from(glyphs)));
    let cmap = words(&[
        0,
        1,
        3,
        1,
        0,
        12,
        4,
        32,
        0,
        4,
        0,
        0,
        0,
        0x7E,
        0xFFFF,
        0,
        0x20,
        0xFFFF,
        0x20_u16.wrapping_neg(),
        1,
        0,
        0,
    ]);

    let tables: [(&[u8; 4], Vec<u8>); 4] = [(b"cmap", cmap), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx)];
    let mut font = words(&[0, 1, 4, 0, 0, 0]);
    let mut offset = 12 + tables.len() * 16;
    for (tag, table) in &tables {
        font.extend_from_slice(*tag);
        font.extend_from_slice(&[0; 4]);
        font.extend_from_slice(&u32::try_from(offset).unwrap().to_be_bytes());
        font.extend_from_slice(&u32::try_from(table.len()).unwrap().to_be_bytes());
        offset += table.len();
    }
    for (_, table) in tables {
        font.extend(table);
    }

    font
}

fn measured() -> String {
    [400, 700]
        .map(|weight| face(weight, "x", "U+0-FF").replace("/s/x", "/l/font?kit=small"))
        .concat()
}

fn google(stylesheet: &str) -> HttpFake {
    client::fake()
        .with(MEASURED, client::response().status(200).body(measured()))
        .with(MEASURED_FILES, client::response().status(200).body(small_font()))
        .with(STYLESHEETS, client::response().status(200).body(stylesheet.to_owned()))
        .with(FILES, |request: &client::Request| {
            client::response().status(200).body(format!("wOF2{}", request.url()))
        })
        .prevent_stray_requests()
}

async fn choose(values: Value) {
    settings::set(
        values
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone())),
    )
    .await
    .unwrap();
}

async fn head() -> theme_css::ThemeHead {
    theme_css::head(&SiteSettings::current().await.unwrap())
}

async fn editor() -> User {
    let abilities = vec!["settings.view".to_owned(), "settings.edit".to_owned()];
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(abilities.clone())))
        .create()
        .await
        .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn design(font: &str) -> Value {
    json!({ "design": {
        "theme": "default",
        "theme_dark": true,
        "heading_font": "custom",
        "body_font": "system",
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
        "heading_font_custom": font,
    } })
}

#[test]
fn weights_that_share_a_file_become_one_rule() {
    let faces = site_fonts::read_faces(&inter()).unwrap();

    assert_eq!(faces.len(), 2);
    assert_eq!(faces[0].weights, (400, 700));
    assert_eq!(faces[1].source, "https://fonts.gstatic.com/s/inter/latin.woff2");

    let separate = [
        face(400, "lato/a.woff2", "U+0000-00FF"),
        face(700, "lato/b.woff2", "U+0000-00FF"),
    ]
    .concat();
    let faces = site_fonts::read_faces(&separate).unwrap();
    assert_eq!(
        faces.iter().map(|face| face.weights).collect::<Vec<_>>(),
        [(400, 400), (700, 700)]
    );
}

#[test]
fn a_stylesheet_with_anything_unexpected_is_refused() {
    let good = face(400, "inter/latin.woff2", "U+0000-00FF");

    for bad in [
        String::new(),
        "<html>Not found</html>".to_owned(),
        good.replace("fonts.gstatic.com", "fonts.gstatic.com.example.test"),
        good.replace(".woff2", ".ttf"),
        good.replace("U+0000-00FF", "U+0000</style>"),
        good.replace("font-style: normal", "font-style: url(x)"),
        good.replace("font-weight: 400", "font-weight: heavy"),
    ] {
        assert_eq!(site_fonts::read_faces(&bad), None, "{bad}");
        assert_eq!(
            site_fonts::read_faces(&format!("{good}{bad}")).is_some(),
            !bad.contains("@font-face")
        );
    }
}

#[laravel::test(app = fonts_app)]
async fn pages_use_the_sites_own_copy_once_it_is_there(app: Application) {
    choose(json!({ "heading_font": "inter", "body_font": "inter" })).await;
    let before = head().await;
    assert_eq!(before.font_faces, "");
    assert!(before.google_fonts_url.unwrap().contains("family=Inter"));

    let version = page_cache::version().await.unwrap();
    let http = google(&inter());
    let refreshed = site_fonts::fetch_missing().await.unwrap();
    assert_eq!(refreshed.added, ["Inter"]);
    assert_eq!(refreshed.matched, ["Inter"]);
    http.assert_sent_count(6);
    assert!(page_cache::version().await.unwrap() > version);

    let after = head().await;
    assert_eq!(after.google_fonts_url, None);
    assert_eq!(after.font_faces.matches("url(").count(), 2);
    assert!(after.font_faces.contains("font-weight:400 700"));
    assert!(after.font_faces.contains("unicode-range:U+0370-0377,U+037A-037F"));
    assert!(!after.font_faces.contains("gstatic"));

    app.get("/missing")
        .await
        .assert_not_found()
        .assert_see_html("<style>@font-face{font-family:\"Inter\"")
        .assert_dont_see("fonts.googleapis.com");

    let url = after
        .font_faces
        .split("url(")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .unwrap()
        .to_owned();
    let response = app.get(&url).await;
    response
        .assert_ok()
        .assert_header("content-type", "font/woff2")
        .assert_header("cache-control", "public, max-age=31536000, immutable");

    site_fonts::fetch_missing().await.unwrap();
    http.assert_sent_count(6);
}

#[laravel::test(app = fonts_app)]
async fn a_failed_copy_leaves_google_in_place_and_no_files_behind(_app: Application) {
    choose(json!({ "heading_font": "inter", "body_font": "lora" })).await;
    let http = client::fake()
        .with("https://fonts.googleapis.com/css2?family=Inter*", inter())
        .with(STYLESHEETS, client::failed_connection())
        .with("*/latin.woff2", client::response().status(500))
        .with(FILES, "wOF2")
        .prevent_stray_requests();

    let refreshed = site_fonts::fetch_missing().await.unwrap();
    assert!(refreshed.added.is_empty());
    assert_eq!(refreshed.failed.len(), 2);
    assert_eq!(std::fs::read_dir(site_fonts::root()).unwrap().count(), 0);

    let head = head().await;
    assert_eq!(head.font_faces, "");
    let url = head.google_fonts_url.unwrap();
    assert!(url.contains("family=Inter") && url.contains("family=Lora"));
    drop(http);

    let _http = google(&inter());
    assert_eq!(site_fonts::fetch_missing().await.unwrap().added, ["Inter", "Lora"]);
}

#[laravel::test(app = fonts_app)]
async fn files_that_are_not_fonts_and_very_large_families_stay_on_google(_app: Application) {
    choose(json!({ "heading_font": "inter", "body_font": "system" })).await;
    {
        let _http = client::fake().with(STYLESHEETS, inter()).with(FILES, "<html>");
        let refreshed = site_fonts::fetch_missing().await.unwrap();
        assert!(matches!(refreshed.failed[0].1, FontError::Unreadable));
    }

    let many: String = (0..=site_fonts::MAX_FILES)
        .map(|index| face(400, &format!("noto/{index}.woff2"), "U+0000-00FF"))
        .collect();
    let http = google(&many);
    let refreshed = site_fonts::fetch_missing().await.unwrap();
    assert!(matches!(refreshed.failed[0].1, FontError::TooManyFiles(31)));
    http.assert_sent_count(1);
    assert!(head().await.google_fonts_url.is_some());
}

#[laravel::test(app = fonts_app)]
async fn the_nightly_command_removes_fonts_no_longer_used(app: Application) {
    let _http = google(&inter());
    choose(json!({ "heading_font": "inter", "body_font": "lora" })).await;
    app.command("wireup:fonts:fetch").await.assert_successful();
    assert!(site_fonts::local_rules("Lora").is_some());

    choose(json!({ "body_font": "system" })).await;
    site_fonts::fetch_missing().await.unwrap();
    assert!(site_fonts::local_rules("Lora").is_some());

    app.command("wireup:fonts:fetch").await.assert_successful();
    assert!(site_fonts::local_rules("Lora").is_none());
    assert!(site_fonts::local_rules("Inter").is_some());
}

#[laravel::test(app = fonts_app)]
async fn only_stored_font_files_are_served(app: Application) {
    let _http = google(&inter());
    choose(json!({ "heading_font": "inter", "body_font": "system" })).await;
    site_fonts::fetch_missing().await.unwrap();

    for path in [
        "/site-fonts/inter/faces.css",
        "/site-fonts/inter/missing.woff2",
        "/site-fonts/%2e%2e/x.woff2",
        "/site-fonts/inter/..%2Finter%2Fx.woff2",
    ] {
        app.get(path).await.assert_not_found();
    }
}

#[laravel::test(app = fonts_app)]
async fn saving_the_design_checks_a_custom_name_and_queues_the_copy(app: Application) {
    let editor = editor().await;
    let queue = queue::fake();
    let _http = client::fake()
        .with("*family=Zila+Slab*", client::response().status(400))
        .with("*family=Zilla+Slab*", inter())
        .with(STYLESHEETS, client::failed_connection())
        .prevent_stray_requests();

    app.put("/admin/settings/design")
        .acting_as(&editor)
        .json(design("Zila Slab"))
        .await
        .assert_unprocessable()
        .assert_see("Google Fonts has no font with this name.");
    queue.assert_not_pushed::<FetchSiteFonts>();

    for name in ["Zilla Slab", "Unreachable Sans"] {
        app.put("/admin/settings/design")
            .acting_as(&editor)
            .json(design(name))
            .await
            .assert_session_present("toast");
    }
    queue.assert_pushed_times::<FetchSiteFonts>(2);
}

#[test]
fn a_font_is_measured_and_damaged_files_are_not() {
    let font = small_font();
    let metrics = font_metrics::read(&font).unwrap();
    assert!((metrics.width - 0.5).abs() < 1e-9);
    assert!((metrics.ascent - 0.95).abs() < 1e-9);
    assert!((metrics.descent - 0.25).abs() < 1e-9);

    let end_of_used_widths = font.len() - 18;
    for length in 0..end_of_used_widths {
        assert_eq!(font_metrics::read(&font[..length]), None, "{length}");
    }
    assert_eq!(font_metrics::read(b"<html>Not found</html>"), None);
}

#[laravel::test(app = fonts_app)]
async fn fallback_fonts_take_the_same_space_as_the_real_ones(_app: Application) {
    choose(json!({ "heading_font": "lora", "body_font": "inter" })).await;
    let _http = google(&inter());
    site_fonts::fetch_missing().await.unwrap();

    let head = head().await;
    assert!(head.font_faces.contains(
        "font-family:\"Inter Fallback\";font-weight:400 500;src:local(\"Arial\"),local(\"ArialMT\"),local(\"Liberation Sans\"),local(\"LiberationSans\");size-adjust:110.74%;ascent-override:85.78%;descent-override:22.57%;line-gap-override:0.00%"
    ));
    assert!(
        head.font_faces
            .contains("font-family:\"Inter Fallback Android\";font-weight:600 700;src:local(\"Roboto Bold\")")
    );
    assert!(
        head.font_faces
            .contains("font-family:\"Lora Fallback\";font-weight:400 500;src:local(\"Times New Roman\")")
    );
    assert!(
        head.css
            .contains("--wire-heading-font:\"Lora\", \"Lora Fallback\", \"Lora Fallback Android\", serif;")
    );
    for name in ["--wire-body-font", "--font-sans"] {
        assert!(head.css.contains(&format!(
            "{name}:\"Inter\", \"Inter Fallback\", \"Inter Fallback Android\", sans-serif;"
        )));
    }
}

#[laravel::test(app = fonts_app)]
async fn fonts_copied_earlier_are_measured_later_and_others_keep_their_plain_stack(_app: Application) {
    choose(json!({ "heading_font": "caveat", "body_font": "inter" })).await;
    {
        let _http = client::fake()
            .with(MEASURED, client::failed_connection())
            .with(STYLESHEETS, inter())
            .with(FILES, "wOF2");
        let refreshed = site_fonts::fetch_missing().await.unwrap();
        assert_eq!(refreshed.added, ["Caveat", "Inter"]);
        assert!(refreshed.matched.is_empty() && refreshed.failed.is_empty());
        assert!(!head().await.font_faces.contains("Fallback"));
        assert!(head().await.css.contains("--wire-body-font:\"Inter\", sans-serif;"));
    }

    let version = page_cache::version().await.unwrap();
    let http = google(&inter());
    let refreshed = site_fonts::fetch_missing().await.unwrap();
    assert!(refreshed.added.is_empty());
    assert_eq!(refreshed.matched, ["Inter"]);
    http.assert_sent_count(3);
    assert!(page_cache::version().await.unwrap() > version);
    assert!(head().await.css.contains("--wire-heading-font:\"Caveat\", cursive;"));
}
