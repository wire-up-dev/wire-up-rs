use std::collections::BTreeMap;

use app::models::behaviours::{BlockInput, HasBlocks};
use app::models::{ElementStat, HasSlugs, HasTranslations, Page, PageView, Record, RecordType, Role, User};
use app::services::visitor_stats::{self, EventKind};
use laravel::db;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan, civil};
use serde_json::{Value, json};

const BROWSER: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 Safari/605.1.15";

async fn send(app: &Application, mut payload: Value) -> TestResponse {
    payload["_token"] = json!("token");
    app.post("/pan/events")
        .header("user-agent", BROWSER)
        .header("sec-fetch-site", "same-origin")
        .json(payload)
        .await
}

async fn views(path: &str) -> u32 {
    PageView::query()
        .filter(PageView::path.eq(path))
        .get()
        .await
        .unwrap()
        .iter()
        .map(|row| row.views)
        .sum()
}

async fn element(name: &str) -> Option<ElementStat> {
    ElementStat::query()
        .filter(ElementStat::name.eq(name))
        .first()
        .await
        .unwrap()
}

#[laravel::test]
async fn page_views_and_element_events_are_counted_per_day(app: Application) {
    send(
        &app,
        json!({
            "path": "/About/?ref=mail",
            "events": [
                { "type": "view", "name": "page" },
                { "type": "impression", "name": "get-started" },
                { "type": "click", "name": "get-started" },
                { "type": "click", "name": "get-started" },
                { "type": "hover", "name": "<script>" },
                { "type": "scroll", "name": "get-started" },
            ],
        }),
    )
    .await
    .assert_no_content();
    send(&app, json!({ "path": "/about", "events": [{ "type": "view", "name": "page" }, { "type": "click", "name": "get-started" }] }))
        .await
        .assert_no_content();

    assert_eq!(views("/about").await, 2);
    let button = element("get-started").await.unwrap();
    assert_eq!(button.path, "/about");
    assert_eq!((button.impressions, button.hovers, button.clicks), (1, 0, 2));
    assert_eq!(ElementStat::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn bots_tokenless_batches_other_sites_staff_and_system_paths_are_not_counted(app: Application) {
    let view = json!({ "path": "/about", "events": [{ "type": "view", "name": "page" }], "_token": "token" });

    app.post("/pan/events")
        .header("user-agent", BROWSER)
        .json(json!({ "path": "/about", "events": [{ "type": "view", "name": "page" }] }))
        .await
        .assert_no_content();

    app.post("/pan/events")
        .header(
            "user-agent",
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
        )
        .json(view.clone())
        .await
        .assert_no_content();
    app.post("/pan/events").json(view.clone()).await.assert_no_content();
    app.post("/pan/events")
        .header("user-agent", BROWSER)
        .header("sec-fetch-site", "cross-site")
        .json(view.clone())
        .await
        .assert_forbidden();

    let editor = create!(User::factory().role(&Role::preset("editor").await.unwrap()) {})
        .await
        .unwrap();
    app.post("/pan/events")
        .acting_as(&editor)
        .header("user-agent", BROWSER)
        .json(view)
        .await
        .assert_no_content();

    send(
        &app,
        json!({ "path": "/admin/pages", "events": [{ "type": "view", "name": "page" }] }),
    )
    .await;

    assert_eq!(PageView::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn members_are_counted(app: Application) {
    let member = create!(User::factory().role(&Role::preset("member").await.unwrap()) {})
        .await
        .unwrap();

    app.post("/pan/events")
        .acting_as(&member)
        .header("user-agent", BROWSER)
        .json(json!({ "path": "/", "events": [{ "type": "view", "name": "page" }], "_token": "token" }))
        .await
        .assert_no_content();

    assert_eq!(views("/").await, 1);
}

#[laravel::test]
async fn stats_older_than_a_year_are_pruned(app: Application) {
    app.travel_to("2026-12-11T12:00:00Z".parse::<Timestamp>().unwrap());
    let today = visitor_stats::today();
    create!(PageView {
        day: today - 365.days(),
        path: "/kept",
        views: 3
    })
    .await
    .unwrap();
    create!(PageView {
        day: today - 366.days(),
        path: "/old",
        views: 3
    })
    .await
    .unwrap();
    create!(ElementStat {
        day: today - 400.days(),
        path: "/old",
        name: "old-button",
        clicks: 1
    })
    .await
    .unwrap();

    assert_eq!(visitor_stats::prune().await.unwrap(), 2);
    assert_eq!(views("/kept").await, 3);
    assert_eq!(views("/old").await, 0);
    assert!(element("old-button").await.is_none());
}

#[laravel::test]
async fn the_report_sums_the_chosen_days(_app: Application) {
    let day = |text: &str| text.parse::<civil::Date>().unwrap();
    create!(PageView {
        day: day("2026-12-01"),
        path: "/",
        views: 4
    })
    .await
    .unwrap();
    create!(PageView {
        day: day("2026-12-02"),
        path: "/",
        views: 1
    })
    .await
    .unwrap();
    create!(PageView {
        day: day("2026-12-02"),
        path: "/about",
        views: 2
    })
    .await
    .unwrap();
    create!(PageView {
        day: day("2026-11-01"),
        path: "/about",
        views: 50
    })
    .await
    .unwrap();
    create!(ElementStat {
        day: day("2026-12-01"),
        path: "/",
        name: "get-started",
        impressions: 10,
        clicks: 2
    })
    .await
    .unwrap();
    create!(ElementStat {
        day: day("2026-12-02"),
        path: "/",
        name: "get-started",
        impressions: 10,
        clicks: 1
    })
    .await
    .unwrap();

    let report = visitor_stats::report(day("2026-12-01"), day("2026-12-03"))
        .await
        .unwrap();

    assert_eq!(report["views"], 7);
    assert_eq!(
        report["series"],
        json!([
            { "date": "2026-12-01", "value": 4 },
            { "date": "2026-12-02", "value": 3 },
            { "date": "2026-12-03", "value": 0 },
        ])
    );
    assert_eq!(
        report["pages"],
        json!([{ "title": null, "path": "/", "views": 5 }, { "title": null, "path": "/about", "views": 2 }])
    );
    assert_eq!(
        report["elements"],
        json!([{ "path": "/", "name": "get-started", "impressions": 20, "hovers": 0, "clicks": 3 }])
    );
}

#[laravel::test]
async fn public_pages_carry_the_script_token_and_tagged_buttons(app: Application) {
    let page = Page::factory().published().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Home".to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "buttons".to_owned(),
        content: json!({ "items": [{ "text": { "en": "Book a Call!" }, "link": { "type": "url", "value": "https://example.com/go" } }] })
            .as_object()
            .cloned()
            .unwrap(),
    }])
    .await
    .unwrap();

    app.get("/")
        .await
        .assert_ok()
        .assert_see_html(r#"<meta name="pan""#)
        .assert_see_html(r#"data-pan="book-a-call""#);

    app.get("/no-such-page")
        .await
        .assert_not_found()
        .assert_dont_see_html(r#"<meta name="pan""#);
}

#[laravel::test]
async fn a_full_day_only_counts_paths_and_elements_it_already_knows(_app: Application) {
    let today = visitor_stats::today();
    let page_views: Vec<_> = (1..=2000)
        .map(|i| db::values! { day: today, path: format!("/p{i}"), views: 1 })
        .collect();
    for chunk in page_views.chunks(500) {
        db::table("page_views").insert(chunk.to_vec()).await.unwrap();
    }
    let clicks: Vec<_> = (1..=500)
        .map(|i| db::values! { day: today, path: "/p1", name: format!("b{i}"), clicks: 1 })
        .collect();
    db::table("element_stats").insert(clicks).await.unwrap();

    visitor_stats::record(
        "/p1",
        &[(EventKind::View, String::new()), (EventKind::Click, "b1".to_owned())],
    )
    .await
    .unwrap();
    visitor_stats::record(
        "/fresh",
        &[
            (EventKind::View, String::new()),
            (EventKind::Click, "new-button".to_owned()),
        ],
    )
    .await
    .unwrap();

    assert_eq!(views("/p1").await, 2);
    assert_eq!(views("/fresh").await, 0);
    assert_eq!(element("b1").await.unwrap().clicks, 2);
    assert!(element("new-button").await.is_none());
}

#[laravel::test]
async fn the_most_viewed_pages_come_with_their_titles(_: Application) {
    let day = |date: &str| date.parse::<civil::Date>().unwrap();
    let titled = |title: &str| {
        BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), title.to_owned())]),
        )])
    };
    for title in ["Home", "Contact us"] {
        let page = Page::factory().published().create().await.unwrap();
        page.store_translations(&titled(title)).await.unwrap();
        page.set_slugs().await.unwrap();
    }
    let products = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .name("Products")
                .slug_prefix("products")
                .has_index_page(true)
                .has_detail_page(true)
        })
        .create()
        .await
        .unwrap();
    let chair = create!(Record::factory() { record_type_id: products.id })
        .await
        .unwrap();
    chair.store_translations(&titled("Oak chair")).await.unwrap();
    chair.set_slugs().await.unwrap();

    for (path, views) in [
        ("/", 5),
        ("/products", 4),
        ("/products/oak-chair", 3),
        ("/contact-us", 2),
        ("/chair/contact-us", 1),
    ] {
        create!(PageView {
            day: day("2026-12-01"),
            path,
            views
        })
        .await
        .unwrap();
    }

    let report = visitor_stats::report(day("2026-12-01"), day("2026-12-01"))
        .await
        .unwrap();
    let titles: Vec<&Value> = report["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|page| &page["title"])
        .collect();
    assert_eq!(
        json!(titles),
        json!(["Home", "Products", "Oak chair", "Contact us", null])
    );
}
