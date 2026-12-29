use std::collections::BTreeMap;

use app::localization;
use app::models::{ContentStatus, HasSlugs, HasTranslations, Locale, Page, Record, RecordType, Role, User};
use app::services::previews::{draft_preview_url, page_preview_url, record_preview_url};
use app::services::settings;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn texts(title: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )])
}

async fn page(title: &str, status: ContentStatus, metadata: Value) -> Page {
    let page = Page::factory()
        .state(move |page, _| {
            let page = page.status(status).metadata(Some(metadata.clone()));
            if status == ContentStatus::Published {
                page.published_at(Some(laravel::now() - 1.hours()))
            } else {
                page
            }
        })
        .create()
        .await
        .unwrap();
    page.store_translations(&texts(title)).await.unwrap();
    page.set_slugs().await.unwrap();

    page
}

async fn record_type(prefix: &str, has_detail_page: bool) -> RecordType {
    let prefix = prefix.to_owned();

    RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .key(prefix.clone())
                .name(prefix.clone())
                .slug_prefix(prefix.clone())
                .has_detail_page(has_detail_page)
        })
        .create()
        .await
        .unwrap()
}

async fn record(record_type: &RecordType, title: &str, status: ContentStatus, metadata: Value) -> Record {
    let record = Record::factory()
        .for_(Record::record_type, record_type)
        .state(move |record, _| {
            let record = record.status(status).metadata(Some(metadata.clone()));
            if status == ContentStatus::Published {
                record.published_at(Some(laravel::now() - 1.hours()))
            } else {
                record
            }
        })
        .create()
        .await
        .unwrap();
    record.store_translations(&texts(title)).await.unwrap();
    record.set_slugs().await.unwrap();

    record
}

async fn staff() -> User {
    let role = Role::factory().bypass().create().await.unwrap();

    User::factory()
        .state(move |user, _| user.role_id(Some(role.id)))
        .create()
        .await
        .unwrap()
}

fn path_of(url: &str) -> &str {
    url.strip_prefix("http://localhost").unwrap_or(url)
}

#[laravel::test]
async fn missing_pages_get_the_themed_not_found_page(app: Application) {
    app.get("/nowhere")
        .await
        .assert_not_found()
        .assert_see("Error 404")
        .assert_see("Page not found")
        .assert_see("doesn’t exist or has been moved")
        .assert_see_html("<header");

    app.get("/nowhere")
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_dont_see("Page not found");
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_not_found_page_that_cannot_be_themed_keeps_the_plain_answer(app: Application) {
    settings::set([(
        "menus".to_owned(),
        json!([{ "key": "header", "items": { "en": [{ "type": "page", "page_id": 1, "label": "About" }] } }]),
    )])
    .await
    .unwrap();
    laravel::db::query!("DROP TABLE pages").statement().await.unwrap();

    app.get("/booking/manage/short")
        .await
        .assert_not_found()
        .assert_dont_see("doesn’t exist or has been moved")
        .assert_dont_see("<header");
}

#[laravel::test]
async fn error_pages_have_themed_and_static_forms(_app: Application) {
    let current = app::services::site_view::CurrentRequest {
        url: "http://localhost/secret".to_owned(),
        path: "/secret".to_owned(),
        full_url: "http://localhost/secret".to_owned(),
        signed_in: false,
        impersonating: None,
        member: None,
        cart_count: 0,
    };
    let forbidden = app::http::handlers::site::error_page(403, &current).await.unwrap();
    assert_eq!(forbidden.status().as_u16(), 403);

    let server_error = laravel::view::view("errors.500", laravel::view::data! {})
        .render()
        .unwrap()
        .to_string();
    assert!(server_error.contains("Something went wrong"));
    assert!(server_error.contains("Error 500"));
    assert!(server_error.contains("<html lang=\"en\">"));

    let maintenance = laravel::view::view("errors.503", laravel::view::data! {})
        .render()
        .unwrap()
        .to_string();
    assert!(maintenance.contains("Down for maintenance"));
    assert!(maintenance.contains("We’re making some improvements"));
}

#[laravel::test]
async fn staff_see_unpublished_pages_with_a_notice(app: Application) {
    page("Draft plan", ContentStatus::Draft, json!({})).await;
    let member = User::factory().create().await.unwrap();
    let staff = staff().await;

    app.get("/draft-plan").await.assert_not_found();
    app.get("/draft-plan").acting_as(&member).await.assert_not_found();
    app.get("/draft-plan")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_see("Draft plan")
        .assert_see("This page is not published")
        .assert_see_html("noindex");
    app.get("/draft-plan")
        .acting_as(&staff)
        .header("accept", "text/markdown")
        .await
        .assert_not_found();

    page("Live page", ContentStatus::Published, json!({})).await;
    app.get("/live-page")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_dont_see("This page is not published");
}

#[laravel::test]
async fn signed_preview_links_open_unpublished_content(app: Application) {
    let draft = page("Draft plan", ContentStatus::Draft, json!({})).await;
    let url = page_preview_url(&draft, None).await.unwrap();

    assert!(url.starts_with("http://localhost/draft-plan?expires="));
    app.get(path_of(&url))
        .await
        .assert_ok()
        .assert_see("This page is not published");
    app.get(path_of(&url.replace("signature=", "signature=0")))
        .await
        .assert_not_found();

    app.travel(8.days());
    app.get(path_of(&url)).await.assert_not_found();
}

#[laravel::test]
async fn preview_links_carry_the_language_prefix(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    let draft = page("Draft plan", ContentStatus::Draft, json!({})).await;

    let url = page_preview_url(&draft, Some("fr")).await.unwrap();

    assert!(url.starts_with("http://localhost/fr/draft-plan?expires="));
    app.get(path_of(&url))
        .await
        .assert_ok()
        .assert_see("This page is not published");
}

#[laravel::test]
async fn the_unpublished_home_page_previews_at_the_root(app: Application) {
    let home = page("Home", ContentStatus::Draft, json!({})).await;
    settings::set(vec![("home_page_id".to_owned(), json!(home.id))])
        .await
        .unwrap();

    app.get("/").await.assert_ok().assert_see_html("data-welcome");

    let url = page_preview_url(&home, None).await.unwrap();
    assert!(url.starts_with("http://localhost/?expires="));
    app.get(path_of(&url))
        .await
        .assert_ok()
        .assert_see("This page is not published");
    app.get("/")
        .acting_as(&staff().await)
        .await
        .assert_ok()
        .assert_see_html("data-welcome");
    app.get("/home")
        .acting_as(&staff().await)
        .await
        .assert_ok()
        .assert_see("This page is not published");
}

#[laravel::test]
async fn staff_see_unpublished_and_unreachable_records(app: Application) {
    let projects = record_type("projects", true).await;
    let draft = record(&projects, "Bridge", ContentStatus::Draft, json!({})).await;
    let notes = record_type("notes", false).await;
    let note = record(&notes, "Memo", ContentStatus::Published, json!({})).await;
    let staff = staff().await;

    app.get("/projects/bridge").await.assert_not_found();
    app.get("/projects/bridge")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_see("This project is not published");
    app.get("/notes/memo").await.assert_not_found();
    app.get("/notes/memo")
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_see("This content type has no detail pages, so visitors cannot reach this")
        .assert_dont_see("This project is not published");

    let url = record_preview_url(&draft, None).await.unwrap();
    assert!(url.starts_with("http://localhost/projects/bridge?expires="));
    app.get(path_of(&url)).await.assert_ok().assert_see("Bridge");

    let url = record_preview_url(&note, None).await.unwrap();
    app.get(path_of(&url))
        .await
        .assert_ok()
        .assert_see("visitors cannot reach this");

    for (id, notice) in [
        (draft.id, "This project is not published"),
        (note.id, "visitors cannot reach this"),
    ] {
        let url = draft_preview_url("record", id, "en").await.unwrap();
        app.get(path_of(&url)).await.assert_ok().assert_see(notice);
    }
}

#[laravel::test]
async fn members_only_content_sends_guests_to_log_in(app: Application) {
    page(
        "Members lounge",
        ContentStatus::Published,
        json!({ "members_only": true }),
    )
    .await;
    let projects = record_type("projects", true).await;
    record(
        &projects,
        "Vault",
        ContentStatus::Published,
        json!({ "members_only": true }),
    )
    .await;
    let member = User::factory().create().await.unwrap();

    app.get("/members-lounge?tab=1")
        .await
        .assert_redirect_to("/login")
        .assert_session_has("url.intended", "http://localhost/members-lounge?tab=1");
    app.get("/projects/vault").await.assert_redirect_to("/login");
    app.get("/members-lounge")
        .header("accept", "text/markdown")
        .await
        .assert_not_found();

    app.get("/members-lounge")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_see("Members lounge");
    app.get("/projects/vault").acting_as(&member).await.assert_ok();
    app.get("/members-lounge")
        .acting_as(&staff().await)
        .await
        .assert_ok()
        .assert_dont_see("This page is not published");
}

#[laravel::test]
async fn records_without_an_address_have_no_preview_link(_app: Application) {
    let projects = record_type("projects", true).await;
    let record = Record::factory()
        .for_(Record::record_type, &projects)
        .create()
        .await
        .unwrap();

    assert!(record_preview_url(&record, None).await.is_err());
}

#[laravel::test]
async fn a_home_page_not_published_in_a_language_is_not_found_there(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    let home = page("Home", ContentStatus::Published, json!({ "published_locales": ["en"] })).await;
    settings::set(vec![("home_page_id".to_owned(), json!(home.id))])
        .await
        .unwrap();

    app.get("/").await.assert_ok().assert_see("Home");
    app.get("/fr").await.assert_not_found();
}

#[laravel::test]
async fn record_indexes_and_unpublished_records_have_no_markdown(app: Application) {
    let projects = record_type("projects", true).await;
    update!(RecordType::query().filter(RecordType::id.eq(projects.id)) { has_index_page: true })
        .await
        .unwrap();
    record(&projects, "Bridge", ContentStatus::Draft, json!({})).await;
    record(&projects, "Tower", ContentStatus::Published, json!({})).await;

    app.get("/projects").await.assert_ok().assert_see("Tower");
    app.get("/projects")
        .header("accept", "text/markdown")
        .await
        .assert_not_found();
    app.get("/projects/bridge")
        .acting_as(&staff().await)
        .header("accept", "text/markdown")
        .await
        .assert_not_found();
}

#[test]
fn query_strings_are_decoded_like_a_form() {
    assert_eq!(
        app::http::handlers::site::parse_query("q=caf%C3%A9+au+lait&bad=%zz&end=%4&flag&&x=%41"),
        vec![
            ("q".to_owned(), "café au lait".to_owned()),
            ("bad".to_owned(), "%zz".to_owned()),
            ("end".to_owned(), "%4".to_owned()),
            ("flag".to_owned(), String::new()),
            ("x".to_owned(), "A".to_owned()),
        ]
    );
}

#[laravel::test]
async fn a_preview_link_only_opens_the_page_it_was_made_for(app: Application) {
    let draft = page("Draft plan", ContentStatus::Draft, json!({})).await;
    page("Secret plan", ContentStatus::Draft, json!({})).await;
    let url = page_preview_url(&draft, None).await.unwrap();

    app.get(path_of(&url)).await.assert_ok();
    app.get(path_of(&url.replace("/draft-plan?", "/secret-plan?")))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn a_shared_draft_link_opens_a_members_only_page_for_guests(app: Application) {
    let draft = page("Members plan", ContentStatus::Draft, json!({ "members_only": true })).await;
    let url = page_preview_url(&draft, None).await.unwrap();

    app.get(path_of(&url))
        .await
        .assert_ok()
        .assert_see("This page is not published");
}

#[laravel::test]
async fn a_wrong_admin_address_keeps_staff_in_the_admin(app: Application) {
    let role = Role::preset("owner").await.unwrap();
    let owner = create!(User::factory().role(&role) {}).await.unwrap();
    let member = User::factory().create().await.unwrap();

    for path in ["/admin/nowhere", "/admin/pages/999999/edit"] {
        app.get(path)
            .acting_as(&owner)
            .await
            .assert_not_found()
            .assert_inertia()
            .component("Error")
            .equals("error.status", 404)
            .equals("admin.user.email", owner.email.as_str());
    }

    app.get("/administration")
        .acting_as(&owner)
        .await
        .assert_not_found()
        .assert_see("Page not found")
        .assert_see_html("<header");
    app.get("/admin/nowhere")
        .acting_as(&member)
        .await
        .assert_not_found()
        .assert_see_html("<header");
    app.get("/admin/nowhere")
        .await
        .assert_not_found()
        .assert_see_html("<header");
}

#[laravel::test]
async fn unpublished_content_is_shown_without_tracking(app: Application) {
    let home = page("Home", ContentStatus::Published, json!({})).await;
    let draft = page("Sale", ContentStatus::Draft, json!({})).await;
    let projects = record_type("projects", true).await;
    let bridge = record(&projects, "Bridge", ContentStatus::Draft, json!({})).await;
    let staff = staff().await;
    settings::set([
        ("home_page_id".to_owned(), json!(home.id)),
        ("google_analytics_id".to_owned(), json!("G-TEST123")),
        (
            "head_scripts".to_owned(),
            json!("<style>.sale{color:red}</style><script>trackHead()</script>"),
        ),
        (
            "body_scripts".to_owned(),
            json!("<noscript><img src=\"/pixel\"></noscript><script>chatWidget()</script>"),
        ),
    ])
    .await
    .unwrap();
    let tracking = ["googletagmanager.com", "trackHead()", "chatWidget()", "/pixel"];

    for url in ["/sale", "/projects/bridge"] {
        let response = app.get(url).acting_as(&staff).await;
        for code in tracking {
            response.assert_dont_see_html(code);
        }
        response.assert_ok().assert_see_html("<style>.sale{color:red}</style>");
    }

    for url in [
        page_preview_url(&draft, None).await.unwrap(),
        record_preview_url(&bridge, None).await.unwrap(),
        draft_preview_url("page", draft.id, "en").await.unwrap(),
        draft_preview_url("record", bridge.id, "en").await.unwrap(),
    ] {
        let response = app.get(path_of(&url)).await;
        for code in tracking {
            response.assert_dont_see_html(code);
        }
        response.assert_ok().assert_see_html("<style>.sale{color:red}</style>");
    }

    let live = app.get("/").acting_as(&staff).await;
    for code in tracking {
        live.assert_see_html(code);
    }
}
