use std::collections::BTreeMap;

use app::models::behaviours::BlockInput;
use app::models::{ContentStatus, HasBlocks, HasSlugs, HasTranslations, Page, Record, Role, User};
use app::services::page_cache;
use app::services::settings;
use app::services::site_forms;
use laravel::axum::body::{Body, to_bytes};
use laravel::http::Response;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Map, json};

fn texts(title: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )])
}

async fn cached_page(title: &str) -> Page {
    let page = Page::factory().published().create().await.unwrap();
    page.store_translations(&texts(title)).await.unwrap();
    page.set_slugs().await.unwrap();

    page
}

#[test]
fn only_the_page_number_may_vary_the_address() {
    assert!(page_cache::has_cacheable_query(None));
    assert!(page_cache::has_cacheable_query(Some("")));
    assert!(page_cache::has_cacheable_query(Some("page=1")));
    assert!(page_cache::has_cacheable_query(Some("page=50")));
    assert!(!page_cache::has_cacheable_query(Some("page=51")));
    assert!(!page_cache::has_cacheable_query(Some("page=0")));
    assert!(!page_cache::has_cacheable_query(Some("page=-1")));
    assert!(!page_cache::has_cacheable_query(Some("page=")));
    assert!(!page_cache::has_cacheable_query(Some("page=2a")));
    assert!(!page_cache::has_cacheable_query(Some("page[]=2")));
    assert!(!page_cache::has_cacheable_query(Some("utm_source=news")));
    assert!(!page_cache::has_cacheable_query(Some("page=2&ref=x")));
}

#[laravel::test]
async fn a_guest_gets_the_second_visit_from_the_saved_copy(app: Application) {
    cached_page("Cached Test Page").await;

    app.get("/cached-test-page")
        .await
        .assert_ok()
        .assert_header("x-page-cache", "miss")
        .assert_see("Cached Test Page");
    app.get("/cached-test-page")
        .await
        .assert_ok()
        .assert_header("x-page-cache", "hit")
        .assert_header("vary", "Accept")
        .assert_header_contains("content-type", "text/html")
        .assert_see("Cached Test Page");
}

#[laravel::test]
async fn signed_in_visitors_carts_messages_and_odd_addresses_skip_the_cache(app: Application) {
    cached_page("Cached Test Page").await;
    let member = User::factory().create().await.unwrap();
    let role = Role::factory().bypass().create().await.unwrap();
    let staff = User::factory()
        .state(move |user, _| user.role_id(Some(role.id)))
        .create()
        .await
        .unwrap();

    for path in ["/cached-test-page?utm_source=news", "/cached-test-page?page=99"] {
        app.get(path).await.assert_header_missing("x-page-cache");
    }
    app.get("/cached-test-page")
        .with_session(json!({ "cart": { "1": 1 } }))
        .await
        .assert_header_missing("x-page-cache");
    app.get("/cached-test-page")
        .with_session(json!({ "_flash": { "old": [], "new": ["status"] }, "status": "Saved" }))
        .await
        .assert_header_missing("x-page-cache");
    app.get("/cached-test-page")
        .with_session(json!({ "errors": { "default": { "email": ["Wrong"] } } }))
        .await
        .assert_header_missing("x-page-cache");
    app.get("/cached-test-page")
        .acting_as(&member)
        .await
        .assert_header_missing("x-page-cache");
    app.get("/cached-test-page")
        .acting_as(&staff)
        .await
        .assert_header_missing("x-page-cache");
    app.post("/cached-test-page")
        .await
        .assert_header_missing("x-page-cache");
}

#[laravel::test]
async fn each_page_number_and_markdown_get_their_own_copy(app: Application) {
    cached_page("Cached Test Page").await;

    app.get("/cached-test-page?page=2")
        .await
        .assert_header("x-page-cache", "miss");
    app.get("/cached-test-page").await.assert_header("x-page-cache", "miss");
    app.get("/cached-test-page?page=1")
        .await
        .assert_header("x-page-cache", "hit");
    app.get("/cached-test-page")
        .header("accept", "text/markdown")
        .await
        .assert_header("x-page-cache", "miss");
    app.get("/cached-test-page")
        .header("accept", "text/markdown")
        .await
        .assert_header("x-page-cache", "hit")
        .assert_header("content-type", "text/markdown; charset=UTF-8")
        .assert_see("# Cached Test Page");
}

#[laravel::test]
async fn content_and_settings_changes_drop_the_saved_copies(app: Application) {
    let mut page = cached_page("Cached Test Page").await;
    app.get("/cached-test-page").await.assert_header("x-page-cache", "miss");

    page.update_translations(&texts("Cached Page Renamed")).await.unwrap();
    update!(page {
        metadata: Some(json!({ "seo": {} }))
    })
    .await
    .unwrap();

    app.get("/cached-test-page")
        .await
        .assert_header("x-page-cache", "miss")
        .assert_see("Cached Page Renamed");
    app.get("/cached-test-page").await.assert_header("x-page-cache", "hit");

    settings::set(vec![("contact_email".to_owned(), json!("hello@example.com"))])
        .await
        .unwrap();

    app.get("/cached-test-page").await.assert_header("x-page-cache", "miss");
}

#[laravel::test]
async fn a_scheduled_page_appears_on_time(app: Application) {
    cached_page("Cached Test Page").await;
    Page::factory()
        .state(|page, _| {
            page.status(ContentStatus::Published)
                .published_at(Some(laravel::now() + 10.minutes()))
        })
        .create()
        .await
        .unwrap();

    app.get("/cached-test-page").await.assert_header("x-page-cache", "miss");
    app.get("/cached-test-page").await.assert_header("x-page-cache", "hit");

    app.travel(11.minutes());

    app.get("/cached-test-page").await.assert_header("x-page-cache", "miss");
}

#[laravel::test]
async fn error_pages_and_redirects_are_not_kept(app: Application) {
    let home = cached_page("Home").await;
    settings::set(vec![("home_page_id".to_owned(), json!(home.id))])
        .await
        .unwrap();

    app.get("/missing-page").await.assert_not_found();
    app.get("/missing-page")
        .await
        .assert_not_found()
        .assert_header("x-page-cache", "miss")
        .assert_see("Page not found");

    app.get("/home")
        .await
        .assert_status(301)
        .assert_header("x-page-cache", "miss");
    app.get("/home")
        .await
        .assert_status(301)
        .assert_header("x-page-cache", "miss");
}

fn between<'a>(body: &'a str, start: &str, end: &str) -> Vec<&'a str> {
    body.split(start)
        .skip(1)
        .map(|rest| &rest[..rest.find(end).unwrap()])
        .collect()
}

#[laravel::test]
async fn a_saved_copy_restarts_the_form_timer_for_each_visitor(app: Application) {
    let page = cached_page("Cached Test Page").await;
    let blocks = ["contact-form", "newsletter", "booking"].map(|block| BlockInput {
        id: None,
        r#type: block.to_owned(),
        content: Map::new(),
    });
    page.update_blocks(&blocks).await.unwrap();

    let first = app.get("/cached-test-page").await;
    first.assert_ok().assert_header("x-page-cache", "miss");
    let first = first.text();
    let first_started = between(&first, r#"name="_started" value=""#, "\"")[0].to_owned();

    app.travel(10.minutes());
    let second = app.get("/cached-test-page").await;
    second.assert_ok().assert_header("x-page-cache", "hit");
    let second = second.text();
    let started = between(&second, r#"name="_started" value=""#, "\"");

    assert_eq!(started.len(), 2);
    assert_eq!(started[0], started[1]);
    assert_ne!(started[0], first_started);
    assert_eq!(second.matches(started[0]).count(), 3);
    assert!(!second.contains(&first_started));
    assert!(!second.contains("__page_cache_"));
    assert!(!site_forms::filled_too_fast(Some(&first_started)));
    assert!(site_forms::filled_too_fast(Some(started[0])));

    app.travel(5.seconds());
    assert!(!site_forms::filled_too_fast(Some(started[0])));
}

#[laravel::test]
async fn the_switch_in_settings_turns_the_cache_off(app: Application) {
    cached_page("Cached Test Page").await;
    settings::set(vec![("page_cache".to_owned(), json!(false))])
        .await
        .unwrap();

    app.get("/cached-test-page")
        .await
        .assert_ok()
        .assert_header_missing("x-page-cache");
}

#[laravel::test]
async fn seo_files_are_kept_until_content_changes(app: Application) {
    let mut page = cached_page("Cached Test Page").await;

    app.get("/llms.txt").await.assert_ok().assert_see("Cached Test Page");

    let version = page_cache::version().await.unwrap();
    let kept = laravel::cache::get::<String>(&format!("seo:llms:{version}"))
        .await
        .unwrap()
        .unwrap();
    assert!(kept.contains("Cached Test Page"));
    assert!(
        laravel::cache::get::<String>(&format!("seo:sitemap:en:{version}"))
            .await
            .unwrap()
            .is_none()
    );

    app.get("/sitemap.xml").await.assert_ok();
    assert!(
        laravel::cache::get::<String>(&format!("seo:sitemap:en:{version}"))
            .await
            .unwrap()
            .is_some()
    );

    page.update_translations(&texts("Renamed Page")).await.unwrap();
    update!(page {
        metadata: Some(json!({ "seo": {} }))
    })
    .await
    .unwrap();

    app.get("/llms.txt").await.assert_ok().assert_see("Renamed Page");
}

async fn body_of(response: Response) -> String {
    let bytes = to_bytes(response.into_http().into_body(), usize::MAX).await.unwrap();

    String::from_utf8(bytes.to_vec()).unwrap()
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn copies_saved_outside_a_visit_keep_their_headers_and_skip_broken_bodies(app: Application) {
    cached_page("Cached Test Page").await;
    app.get("/llms.txt").await.assert_ok();
    app.get("/llms.txt").await.assert_ok().assert_see("Cached Test Page");
    Record::factory()
        .state(|record, _| {
            record
                .status(ContentStatus::Published)
                .published_at(Some(laravel::now() + 5.minutes()))
        })
        .create()
        .await
        .unwrap();

    let saved = page_cache::put("plain", Response::new("Hello").with_header("vary", "accept")).await;
    assert_eq!(body_of(saved).await, "Hello");
    let hit = page_cache::get("plain").await.unwrap().unwrap();
    assert_eq!(hit.headers()["vary"], "accept");
    assert_eq!(hit.headers()["x-page-cache"], "hit");
    assert_eq!(body_of(hit).await, "Hello");
    assert_eq!(
        body_of(page_cache::put("bare", Response::new("Bare")).await).await,
        "Bare"
    );
    let bare = page_cache::get("bare").await.unwrap().unwrap();
    assert!(bare.headers().get("vary").is_none());

    let broken = Body::from_stream(laravel::stream::iter([Err::<Vec<u8>, _>(std::io::Error::other(
        "dropped",
    ))]));
    let kept = page_cache::put(
        "broken",
        Response::from_http(laravel::axum::http::Response::new(broken)),
    )
    .await;
    assert_eq!(kept.status().as_u16(), 200);
    assert_eq!(body_of(kept).await, "");
    assert_eq!(body_of(page_cache::put("empty", Response::new("")).await).await, "");
    assert!(page_cache::get("broken").await.unwrap().is_none());
    assert!(page_cache::get("empty").await.unwrap().is_none());

    laravel::db::query!("DROP TABLE records").statement().await.unwrap();
    assert_eq!(
        body_of(page_cache::put("unscheduled", Response::new("Later")).await).await,
        "Later"
    );
    assert!(page_cache::get("unscheduled").await.unwrap().is_none());
}

fn csrf_of(body: &str) -> String {
    let start = body.find(r#"<meta name="pan" content=""#).unwrap() + r#"<meta name="pan" content=""#.len();
    body[start..start + body[start..].find('"').unwrap()].to_owned()
}

#[laravel::test]
async fn a_saved_copy_carries_each_visitors_own_form_token(app: Application) {
    cached_page("Cached Test Page").await;

    let first = app.get("/cached-test-page").await;
    first.assert_header("x-page-cache", "miss");
    let first_token = csrf_of(&first.text());

    let second = app.get("/cached-test-page").await;
    second.assert_header("x-page-cache", "hit");
    let body = second.text();
    let second_token = csrf_of(&body);

    assert!(!first_token.is_empty() && !second_token.is_empty());
    assert_ne!(first_token, second_token);
    assert!(!body.contains(&first_token));
    assert!(!body.contains("__page_cache_csrf_token__"));
}
