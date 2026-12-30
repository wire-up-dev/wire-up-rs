use std::collections::BTreeMap;

use app::models::behaviours::BlockInput;
use app::models::{
    Category, ContentStatus, Field, FieldPlacement, FieldType, HasBlocks, HasCategories, HasSlugs, HasTranslations,
    Media, Mediable, Page, Record, RecordType,
};
use app::services::breadcrumbs::{self, Crumb, Crumbable};
use app::services::record_view::{self, is_email, is_hex_color, parse_date, url_host};
use app::services::{record_collection_query, record_field_text, record_neighbour_query, site_search_query};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

fn texts(entries: &[(&str, &str)]) -> BTreeMap<String, BTreeMap<String, String>> {
    entries
        .iter()
        .map(|(attribute, body)| {
            (
                (*attribute).to_owned(),
                BTreeMap::from([("en".to_owned(), (*body).to_owned())]),
            )
        })
        .collect()
}

async fn record_type(key: &str, prefix: &str, name: &str, fields: Value) -> RecordType {
    let (key, prefix, name) = (key.to_owned(), prefix.to_owned(), name.to_owned());

    RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .key(key.clone())
                .slug_prefix(prefix.clone())
                .name(name.clone())
                .fields(Some(fields.clone()))
                .has_detail_page(true)
                .has_index_page(true)
                .breadcrumbs(true)
        })
        .create()
        .await
        .unwrap()
}

async fn record_at(record_type: &RecordType, title: &str, data: Value, hours_ago: i64) -> Record {
    let record = Record::factory()
        .for_(Record::record_type, record_type)
        .state(move |record, _| {
            record
                .status(ContentStatus::Published)
                .published_at(laravel::now() - hours_ago.hours())
                .data(Some(data.clone()))
        })
        .create()
        .await
        .unwrap();
    record.store_translations(&texts(&[("title", title)])).await.unwrap();
    record.set_slugs().await.unwrap();

    record
}

async fn record(record_type: &RecordType, title: &str, data: Value) -> Record {
    record_at(record_type, title, data, 1).await
}

async fn page(title: &str) -> Page {
    let page = Page::factory().published().create().await.unwrap();
    page.store_translations(&texts(&[("title", title)])).await.unwrap();
    page.set_slugs().await.unwrap();

    page
}

fn input(block_type: &str, content: Value) -> BlockInput {
    BlockInput {
        id: None,
        r#type: block_type.to_owned(),
        content: content.as_object().cloned().unwrap_or_default(),
    }
}

async fn attach_image(record: &Record, role: &str, source: &str) {
    let source = source.to_owned();
    let media = Media::factory()
        .state(move |media, _| media.source(source.clone()).width(2000u32).height(1000u32))
        .create()
        .await
        .unwrap();
    let role = role.to_owned();
    Mediable::factory()
        .for_(Mediable::mediable, record)
        .for_(Mediable::media, &media)
        .state(move |item, _| item.role(role.clone()).locale("en"))
        .create()
        .await
        .unwrap();
}

async fn html(app: &Application, path: &str) -> String {
    let response = app.get(path).await;
    assert_eq!(response.status(), 200, "{path}");

    response.text()
}

fn chunks(html: &str, block_type: &str) -> Vec<String> {
    html.split(&format!(r#"data-block="{block_type}""#))
        .skip(1)
        .map(|chunk| chunk.split("data-block=").next().unwrap_or_default().to_owned())
        .collect()
}

fn events_fields() -> Value {
    json!([
        { "key": "heading", "type": "text", "translatable": true, "label": { "en": "Heading" } },
        { "key": "overview", "type": "rich-text", "translatable": true, "label": { "en": "Overview" } },
        { "key": "starts_at", "type": "datetime", "label": { "en": "Starts" } },
        { "key": "ends_at", "type": "datetime", "label": { "en": "Ends" }, "placement": "hidden" },
        { "key": "location", "type": "text", "label": { "en": "Location" }, "searchable": true },
        { "key": "website", "type": "url", "label": { "en": "Website" }, "placement": "sidebar" },
        { "key": "contact", "type": "email", "label": { "en": "Contact" }, "placement": "sidebar" },
        { "key": "tags", "type": "tags", "label": { "en": "Tags" }, "placement": "sidebar" },
        { "key": "accent", "type": "color", "label": { "en": "Accent" }, "placement": "sidebar" },
        { "key": "free", "type": "boolean", "label": { "en": "Free entry" }, "placement": "sidebar" },
        { "key": "fee", "type": "money", "label": { "en": "Fee" }, "placement": "sidebar" },
        { "key": "photo", "type": "photo", "label": { "en": "Photo" } },
        { "key": "secret", "type": "text", "label": { "en": "Secret" } },
    ])
}

#[laravel::test]
async fn dates_and_values_format_like_the_php_views(_: Application) {
    let date = parse_date(&json!("2026-07-04T16:05")).unwrap();
    assert_eq!(date.long_date("en").await, "July 4, 2026");
    assert_eq!(date.time("en"), "4:05 PM");
    assert_eq!(parse_date(&json!("2026-01-09")).unwrap().time("en"), "12:00 AM");
    assert_eq!(parse_date(&json!("2026-02-30")), None);
    assert_eq!(parse_date(&json!("2026-04-31")), None);
    assert_eq!(parse_date(&json!("2026-07-04T24:00")), None);
    assert_eq!(parse_date(&json!("soon")), None);
    assert_eq!(parse_date(&json!(20260704)), None);

    assert_eq!(url_host("https://www.example.com/fair?x=1"), "www.example.com");
    assert_eq!(url_host("https://user@example.com:8080"), "example.com");
    assert_eq!(url_host("http://[::1]:8080/admin"), "[::1]");
    assert!(is_email("fair@example.com"));
    assert!(!is_email("fair@example"));
    assert!(!is_email("two@@example.com"));
    assert!(is_hex_color("#ff8800") && is_hex_color("#FFF"));
    assert!(!is_hex_color("#ff88001122") && !is_hex_color("red"));
}

#[laravel::test]
async fn fields_are_placed_by_the_stored_choice_then_the_template(_: Application) {
    let products = record_type(
        "product",
        "product",
        "Products",
        json!([
            { "key": "gallery", "type": "media-gallery" },
            { "key": "current_price", "type": "money", "placement": "main" },
            { "key": "related", "type": "relationship" },
            { "key": "notes", "type": "text" },
        ]),
    )
    .await;
    let field = |key: &str| products.field_by_key(key).unwrap();

    assert_eq!(products.placement_for(&field("gallery")), FieldPlacement::Main);
    assert_eq!(products.placement_for(&field("current_price")), FieldPlacement::Main);
    assert_eq!(products.placement_for(&field("related")), FieldPlacement::Main);
    assert_eq!(products.placement_for(&field("notes")), FieldPlacement::Hidden);
    assert_eq!(products.field_label(&field("notes")), "notes");
    assert!(products.pick_fields(&["gallery".to_owned(), "notes".to_owned()]).len() == 1);
}

#[laravel::test]
async fn column_text_formats_each_field_type(_: Application) {
    let events = record_type("event", "events", "Events", events_fields()).await;
    let fair = record(
        &events,
        "Summer fair",
        json!({ "starts_at": "2026-07-04T10:00", "free": false, "tags": ["Outdoor", "Family"], "overview": { "en": "<p>Bring <b>friends</b></p>" } }),
    )
    .await;
    let column = async |key: &str| {
        let field: Field = events.field_by_key(key).unwrap();
        record_field_text::column(&fair, &events, &field, true).await.unwrap()
    };

    assert_eq!(column("starts_at").await, "July 4, 2026 · 10:00 AM");
    let starts = events.field_by_key("starts_at").unwrap();
    assert_eq!(
        record_field_text::column(&fair, &events, &starts, false).await.unwrap(),
        "Jul 4, 2026, 10:00 AM"
    );
    assert_eq!(column("free").await, "No");
    assert_eq!(column("tags").await, "Outdoor, Family");
    assert_eq!(column("overview").await, "Bring friends");
    assert_eq!(column("location").await, "—");
    assert_eq!(column("photo").await, "0");
}

#[laravel::test]
async fn a_record_page_renders_its_fields_in_main_and_sidebar(app: Application) {
    let events = record_type("event", "events", "Events", events_fields()).await;
    let fair = record(
        &events,
        "Summer fair",
        json!({
            "heading": { "en": "The summer fair" },
            "overview": { "en": "<p>Bring <script>alert(1)</script>friends</p>" },
            "starts_at": "2026-07-04T10:00",
            "ends_at": "2026-07-04T16:30",
            "location": "Town hall",
            "website": "https://www.example.com/fair",
            "contact": "fair@example.com",
            "tags": ["Outdoor", " ", "Family"],
            "accent": "#ff8800",
            "free": true,
            "fee": "12.5",
            "secret": "hidden value",
        }),
    )
    .await;
    attach_image(&fair, "photo", "media/fair.jpg").await;

    let html = html(&app, "/events/summer-fair").await;

    assert!(html.contains("<title>Summer fair"));
    assert!(html.contains(r#"data-record="event""#));
    assert!(html.contains("The summer fair"));
    assert!(html.contains(r#"data-field="overview""#));
    assert!(!html.contains("<script>alert"));
    assert!(html.contains("July 4, 2026 · 10:00 AM – 4:30 PM"));
    assert!(html.contains("Town hall"));
    assert!(html.contains(r#"data-placement="sidebar""#));
    assert!(html.contains(r#"href="https://www.example.com/fair""#));
    assert!(html.contains(">example.com</a>"));
    assert!(html.contains(r#"href="mailto:fair@example.com""#));
    assert_eq!(
        html.matches(r#"<li class="rounded-full bg-current/10 px-3 py-1 text-sm font-normal">"#)
            .count(),
        2
    );
    assert!(html.contains("background-color: #ff8800"));
    assert!(html.contains("Yes"));
    assert!(html.contains("12.50"));
    assert!(html.contains("/img/w=900,q=80,fm=webp/media/fair.jpg"));
    assert!(html.contains(r#"width="900" height="450""#));
    assert!(html.contains("aspect-square max-w-xs"));
    assert!(!html.contains("hidden value"));
    assert!(html.contains(r#"<a href="/" class="hover:underline">Home</a>"#));
    assert!(html.contains(r#"<a href="/events" class="hover:underline">Events</a>"#));
    assert!(html.contains(r#"<span aria-current="page">Summer fair</span>"#));
}

#[laravel::test]
async fn record_headings_follow_the_heading_field(app: Application) {
    let notes = record_type("notes", "notes", "Notes", json!([])).await;
    let note = record(&notes, "First note", json!({})).await;
    note.store_translations(&texts(&[("title", "First note"), ("description", "A short note")]))
        .await
        .unwrap();
    let people = record_type(
        "people",
        "people",
        "People",
        json!([
            { "key": "heading", "type": "text", "translatable": true, "placement": "hidden" },
            { "key": "role", "type": "text", "placement": "sidebar", "label": { "en": "Role" } },
        ]),
    )
    .await;
    record(&people, "Ana", json!({ "role": "Chair" })).await;

    let note_html = html(&app, "/notes/first-note").await;
    assert!(note_html.contains(r#"<h1 class="text-(length:--wire-heading-size) tracking-tight">First note</h1>"#));
    assert!(note_html.contains(r#"<p class="leading-(--wire-body-leading)">A short note</p>"#));

    let person_html = html(&app, "/people/ana").await;
    assert!(person_html.contains(r#"<h1 class="sr-only">Ana</h1>"#));
    assert!(person_html.contains("Chair"));
    assert!(!person_html.contains(r#"data-placement="sidebar""#));
}

#[laravel::test]
async fn records_that_visitors_cannot_reach_are_not_found(app: Application) {
    let events = record_type("event", "events", "Events", json!([])).await;
    let hidden = RecordType::factory()
        .state(|record_type, _| record_type.slug_prefix("hidden").has_detail_page(false))
        .create()
        .await
        .unwrap();
    record(&events, "Live", json!({})).await;
    record(&hidden, "Unlisted", json!({})).await;
    let draft = record(&events, "Draft", json!({})).await;
    laravel::model::update!(Record::query().filter(Record::id.eq(draft.id)) { status: ContentStatus::Draft })
        .await
        .unwrap();

    app.get("/events/live").await.assert_ok();
    app.get("/events/draft").await.assert_not_found();
    app.get("/hidden/unlisted").await.assert_not_found();
    app.get("/missing/live").await.assert_not_found();
}

#[laravel::test]
async fn a_record_type_index_lists_twelve_records_a_page(app: Application) {
    let news = record_type("news", "news", "News", json!([])).await;
    for index in 1..=13 {
        record_at(&news, &format!("Story {index:02}"), json!({}), index).await;
    }
    let closed = RecordType::factory()
        .state(|record_type, _| record_type.slug_prefix("closed").has_index_page(false))
        .create()
        .await
        .unwrap();
    record(&closed, "Secret", json!({})).await;

    let first = html(&app, "/news").await;
    assert!(first.contains("<title>News"));
    assert_eq!(first.matches(r#"<h3 class="text-lg font-semibold"#).count(), 12);
    assert!(first.find("Story 01").unwrap() < first.find("Story 12").unwrap());
    assert!(first.contains(r#"href="/news/story-01""#));
    assert!(first.contains("Showing 1 to 12 of 13 results"));
    assert!(first.contains("page=2"));

    let second = html(&app, "/news?page=2").await;
    assert_eq!(second.matches(r#"<h3 class="text-lg font-semibold"#).count(), 1);
    assert!(second.contains("Story 13"));

    app.get("/closed").await.assert_not_found();

    page("News").await;
    let landing = html(&app, "/news").await;
    assert!(!landing.contains("Story 01"));
}

#[laravel::test]
async fn collection_blocks_list_records_by_source(app: Application) {
    let events = record_type("event", "events", "Events", events_fields()).await;
    let first = record_at(&events, "First", json!({ "location": "Hall" }), 3).await;
    let second = record_at(&events, "Second", json!({}), 2).await;
    let third = record_at(&events, "Third", json!({}), 1).await;
    let category = Category::factory().create().await.unwrap();
    second.categories().attach(&category).await.unwrap();
    let admin = RecordType::factory()
        .state(|record_type, _| record_type.admin_only(true))
        .create()
        .await
        .unwrap();
    record(&admin, "Internal", json!({})).await;

    let listing = page("Listing").await;
    listing
        .update_blocks(&[
            input(
                "collection",
                json!({ "recordTypeId": events.id, "limit": 2, "fields": ["location"] }),
            ),
            input(
                "collection",
                json!({ "recordTypeId": events.id, "source": "manual", "recordIds": [first.id, third.id] }),
            ),
            input(
                "collection",
                json!({ "recordTypeId": events.id, "source": "category", "categoryId": category.id }),
            ),
            input("collection", json!({ "recordTypeId": admin.id })),
            input(
                "collection",
                json!({ "recordTypeId": events.id, "layout": "carousel", "limit": 3 }),
            ),
        ])
        .await
        .unwrap();

    let html = html(&app, "/listing").await;
    let blocks = chunks(&html, "collection");

    assert!(blocks[0].contains("Third") && blocks[0].contains("Second") && !blocks[0].contains("First"));
    assert!(blocks[0].find("Third").unwrap() < blocks[0].find("Second").unwrap());
    assert!(blocks[1].find("First").unwrap() < blocks[1].find("Third").unwrap() && !blocks[1].contains("Second"));
    assert!(blocks[2].contains("Second") && !blocks[2].contains("Third"));
    assert!(!blocks[3].contains("Internal") && !blocks[3].contains("<section"));
    assert!(blocks[4].contains("data-carousel-track") && blocks[4].contains("data-carousel-next"));

    let located = page("Located").await;
    located
        .update_blocks(&[input(
            "collection",
            json!({ "recordTypeId": events.id, "source": "manual", "recordIds": [first.id], "fields": ["location"] }),
        )])
        .await
        .unwrap();
    assert!(
        html_of(&app, "/located")
            .await
            .contains(r#"<p class="mt-auto pt-1 font-medium">Hall</p>"#)
    );
}

async fn html_of(app: &Application, path: &str) -> String {
    html(app, path).await
}

#[laravel::test]
async fn paginated_collections_page_through_records(app: Application) {
    let events = record_type("event", "events", "Events", json!([])).await;
    for index in 1..=5 {
        record_at(&events, &format!("Event {index}"), json!({}), index).await;
    }
    let paged = page("Paged").await;
    paged
        .update_blocks(&[input(
            "collection",
            json!({ "recordTypeId": events.id, "pagination": "paged", "perPage": 2 }),
        )])
        .await
        .unwrap();
    let infinite = page("Infinite").await;
    infinite
        .update_blocks(&[input(
            "collection",
            json!({ "recordTypeId": events.id, "pagination": "infinite", "perPage": 2, "layout": "list" }),
        )])
        .await
        .unwrap();

    let first = html(&app, "/paged").await;
    assert!(first.contains("Event 1") && first.contains("Event 2") && !first.contains("Event 3"));
    assert!(first.contains("Showing 1 to 2 of 5 results"));
    assert!(first.contains(r#"aria-current="page""#));

    let last = html(&app, "/paged?page=3").await;
    assert!(last.contains("Event 5") && !last.contains("Event 4"));

    let more = html(&app, "/infinite").await;
    assert!(more.contains("data-load-more="));
    assert!(more.contains("/infinite?page=2"));
    assert!(!html(&app, "/infinite?page=3").await.contains("data-load-more="));
}

#[laravel::test]
async fn infinite_collections_stop_loading_more_after_twenty_pages(app: Application) {
    let events = record_type("event", "events", "Events", json!([])).await;
    for index in 1..=22 {
        record_at(&events, &format!("Event {index:02}"), json!({}), index).await;
    }
    page("Endless")
        .await
        .update_blocks(&[input(
            "collection",
            json!({ "recordTypeId": events.id, "pagination": "infinite", "perPage": 1, "layout": "list" }),
        )])
        .await
        .unwrap();

    assert!(html(&app, "/endless?page=19").await.contains("/endless?page=20"));
    let twentieth = html(&app, "/endless?page=20").await;
    assert!(twentieth.contains("Event 20") && !twentieth.contains("data-load-more="));
    let beyond = html(&app, "/endless?page=21").await;
    assert!(beyond.contains("Event 20") && !beyond.contains("Event 21"));
}

#[laravel::test]
async fn records_show_related_records_and_their_neighbours(app: Application) {
    let events = record_type("event", "events", "Events", json!([])).await;
    let category = Category::factory().create().await.unwrap();
    let older = record_at(&events, "Older", json!({}), 3).await;
    let middle = record_at(&events, "Middle", json!({}), 2).await;
    let newer = record_at(&events, "Newer", json!({}), 1).await;
    older.categories().attach(&category).await.unwrap();
    middle.categories().attach(&category).await.unwrap();
    middle
        .update_blocks(&[
            input("collection", json!({ "source": "related" })),
            input("record-nav", json!({ "previousLabel": { "en": "<p>Earlier</p>" } })),
            input("record-nav", json!({ "sameCategory": true, "showTitles": false })),
        ])
        .await
        .unwrap();

    let html = html(&app, "/events/middle").await;
    let related = &chunks(&html, "collection")[0];
    let navs = chunks(&html, "record-nav");

    assert!(related.contains("Older") && !related.contains("Newer") && !related.contains(">Middle<"));
    assert!(navs[0].contains(r#"href="/events/older""#) && navs[0].contains("Earlier"));
    assert!(navs[0].contains(r#"href="/events/newer""#) && navs[0].contains("Next"));
    assert!(navs[1].contains(r#"href="/events/older""#) && !navs[1].contains("/events/newer"));
    assert!(!navs[1].contains(r#"<span class="font-medium">Older</span>"#));
    let _ = newer;
}

#[laravel::test]
async fn search_blocks_find_pages_and_records(app: Application) {
    let events = record_type("event", "events", "Events", events_fields()).await;
    record_at(&events, "Summer fair", json!({}), 3).await;
    record_at(&events, "Gala", json!({ "heading": { "en": "Fair night" } }), 2).await;
    record_at(&events, "Market", json!({ "location": "The fairground" }), 1).await;
    record_at(&events, "Concert", json!({}), 1).await;
    page("Fair rules").await;
    let members = page("Fair members").await;
    laravel::model::update!(Page::query().filter(Page::id.eq(members.id)) { metadata: Some(json!({ "members_only": true })) })
        .await
        .unwrap();
    let find = page("Find").await;
    find.update_blocks(&[input(
        "search",
        json!({ "sources": ["pages", events.id.to_string()], "labels": { "pages": { "en": "Articles" } }, "placeholder": { "en": "Search the site" } }),
    )])
    .await
    .unwrap();

    let empty = html(&app, "/find").await;
    assert!(empty.contains(r#"placeholder="Search the site""#));
    assert!(!empty.contains("search-"));

    let found = html(&app, "/find?search=fair").await;
    assert!(found.contains(r#"value="fair""#));
    assert!(found.contains("1 Articles"));
    assert!(found.contains("3 Events"));
    assert!(found.contains("Fair rules") && !found.contains("Fair members"));
    assert!(found.contains("Fair night") && found.contains("Market") && !found.contains("Concert"));
    assert!(found.find("1 Articles").unwrap() < found.find("3 Events").unwrap());

    let missing = html(&app, "/find?search=zebra").await;
    assert!(missing.contains("No results for “zebra”."));
}

#[laravel::test]
async fn breadcrumb_blocks_trail_back_to_home(app: Application) {
    let about = page("About").await;
    about
        .update_blocks(&[
            input(
                "breadcrumb",
                json!({ "homeLabel": { "en": "<p>Start</p>" }, "separator": "›", "align": "left" }),
            ),
            input("breadcrumb", json!({ "showHome": false })),
        ])
        .await
        .unwrap();

    let html = html(&app, "/about").await;
    let crumbs = chunks(&html, "breadcrumb");

    assert!(crumbs[0].contains(r#"<a href="/" class="hover:underline">Start</a>"#));
    assert!(crumbs[0].contains(r#"<span aria-hidden="true">›</span>"#));
    assert!(!crumbs[0].contains("justify-center"));
    assert!(!crumbs[1].contains("<nav"));
}

#[laravel::test]
async fn a_breadcrumb_block_on_a_record_trails_through_its_landing_page(app: Application) {
    let news = record_type("news", "news", "News", json!([])).await;
    let story = record(&news, "Launch day", json!({})).await;
    page("News").await;
    story
        .update_blocks(&[input(
            "breadcrumb",
            json!({ "homeLabel": { "en": "Start" }, "separator": "/" }),
        )])
        .await
        .unwrap();

    let html = html(&app, "/news/launch-day").await;
    let crumbs = chunks(&html, "breadcrumb");

    assert_eq!(crumbs.len(), 1);
    assert!(crumbs[0].contains(r#"<a href="/" class="hover:underline">Start</a>"#));
    assert!(crumbs[0].contains(r#"<a href="/news" class="hover:underline">News</a>"#));
    assert!(crumbs[0].contains(r#"<span aria-current="page">Launch day</span>"#));
}

#[laravel::test]
async fn relationship_fields_link_published_records(app: Application) {
    let people = RecordType::factory()
        .state(|record_type, _| record_type.key("people").slug_prefix("people").has_detail_page(false))
        .create()
        .await
        .unwrap();
    let ana = record(&people, "Ana", json!({})).await;
    let draft = record(&people, "Bo", json!({})).await;
    laravel::model::update!(Record::query().filter(Record::id.eq(draft.id)) { status: ContentStatus::Draft })
        .await
        .unwrap();
    let projects = record_type(
        "projects",
        "projects",
        "Projects",
        json!([{ "key": "team", "type": "relationship", "record_type": "people", "label": { "en": "Team" } }]),
    )
    .await;
    record(&projects, "Bridge", json!({ "team": [draft.id, ana.id.to_string()] })).await;

    let html = html(&app, "/projects/bridge").await;

    assert!(html.contains(r#"data-field="team""#));
    assert!(html.contains("Team"));
    assert!(html.contains("Ana") && !html.contains("Bo<"));
    assert!(!html.contains("/people/ana"));
}

#[laravel::test]
async fn record_pages_survive_any_field_value(app: Application) {
    let values = [
        json!(null),
        json!(""),
        json!("<script>x</script>"),
        json!(-1),
        json!(1.5),
        json!(true),
        json!([]),
        json!(["a", 2, null, { "x": 1 }]),
        json!({ "en": ["nested"] }),
        json!("9999-99-99T99:99"),
        json!("javascript:alert(1)"),
    ];
    let fields: Vec<Value> = FieldType::ALL
        .iter()
        .flat_map(|field_type| {
            [FieldPlacement::Main, FieldPlacement::Sidebar].map(|placement| {
                let placement = if placement == FieldPlacement::Main { "main" } else { "sidebar" };
                json!({ "key": format!("{}_{placement}", field_type.value()), "type": field_type.value(), "placement": placement, "translatable": placement == "main" })
            })
        })
        .chain([json!({ "key": "starts_at", "type": "datetime" }), json!({ "key": "current_price", "type": "money" })])
        .collect();
    let keys: Vec<String> = fields
        .iter()
        .map(|field| field["key"].as_str().unwrap().to_owned())
        .collect();
    let junk = record_type("event", "junk", "Junk", Value::Array(fields)).await;

    for (index, value) in values.iter().enumerate() {
        let data: serde_json::Map<String, Value> = keys
            .iter()
            .map(|key| (key.clone(), value.clone()))
            .chain([
                ("ends_at".to_owned(), value.clone()),
                ("discount_price".to_owned(), value.clone()),
            ])
            .collect();
        record(&junk, &format!("Junk {index}"), Value::Object(data)).await;

        let html = html(&app, &format!("/junk/junk-{index}")).await;
        assert!(!html.contains("<script>x"), "{value}");
        assert!(!html.contains(r#"href="javascript:"#), "{value}");
    }
}

async fn media(kind: &str, source: &str, thumbnail: Option<&str>, alt: Option<&str>) -> Media {
    let (kind, source) = (kind.to_owned(), source.to_owned());
    let (thumbnail, alt) = (thumbnail.map(str::to_owned), alt.map(str::to_owned));

    Media::factory()
        .state(move |media, _| {
            media
                .r#type(kind.clone())
                .source(source.clone())
                .filename(source.rsplit('/').next().map(str::to_owned))
                .thumbnail(thumbnail.clone())
                .alt_text(alt.clone())
                .size(Some(2048u64))
        })
        .create()
        .await
        .unwrap()
}

async fn attach_media(record: &Record, role: &str, media: &Media, caption: Option<&str>, position: u16) {
    let role = role.to_owned();
    let metadata = caption.map(|caption| json!({ "caption": caption }));
    Mediable::factory()
        .for_(Mediable::mediable, record)
        .for_(Mediable::media, media)
        .state(move |item, _| {
            item.role(role.clone())
                .locale("en")
                .metadata(metadata.clone())
                .position(position)
        })
        .create()
        .await
        .unwrap();
}

#[laravel::test]
async fn record_details_describe_media_prices_and_values(_: Application) {
    let showcase = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("showcase".to_owned())
                .slug_prefix("showcase".to_owned())
                .bookable(true)
                .has_detail_page(true)
                .fields(Some(json!([
                    { "key": "overview", "type": "rich-text", "translatable": true, "placement": "main" },
                    { "key": "current_price", "type": "money", "placement": "main" },
                    { "key": "cover", "type": "photo", "placement": "main" },
                    { "key": "poster", "type": "photo", "placement": "sidebar" },
                    { "key": "gallery", "type": "media-gallery", "placement": "main" },
                    { "key": "clip", "type": "video", "placement": "main" },
                    { "key": "files", "type": "document", "placement": "sidebar" },
                    { "key": "labels", "type": "tags", "placement": "sidebar", "label": { "en": "Labels" } },
                    { "key": "duration_minutes", "type": "number", "placement": "sidebar" },
                    { "key": "starts_at", "type": "datetime", "placement": "sidebar" },
                    { "key": "ends_at", "type": "datetime", "placement": "hidden" },
                    { "key": "website", "type": "url", "placement": "sidebar" },
                    { "key": "day", "type": "date", "placement": "sidebar" },
                ])))
        })
        .create()
        .await
        .unwrap();
    let item = record(
        &showcase,
        "Workshop",
        json!({
            "overview": { "en": "" },
            "current_price": 8,
            "regular_price": "10",
            "labels": { "a": "Outdoor", "b": " " },
            "duration_minutes": 45,
            "starts_at": "2026-07-04T22:00",
            "ends_at": "2026-07-05T01:30",
            "website": "https:///nowhere",
            "day": "2026-07-04",
        }),
    )
    .await;
    item.store_translations(&texts(&[("title", "Workshop"), ("description", "Hands-on session")]))
        .await
        .unwrap();
    attach_media(
        &item,
        "cover",
        &media("image", "media/cover.jpg", None, Some("Cover alt")).await,
        None,
        0,
    )
    .await;
    attach_media(
        &item,
        "poster",
        &media("video", "media/poster.mp4", None, None).await,
        None,
        0,
    )
    .await;
    attach_media(
        &item,
        "gallery",
        &media("image", "media/front.jpg", None, None).await,
        Some("Front"),
        0,
    )
    .await;
    attach_media(
        &item,
        "gallery",
        &media("video", "media/tour.mp4", Some("media/tour.jpg"), None).await,
        None,
        1,
    )
    .await;
    attach_media(
        &item,
        "gallery",
        &media("video", "media/raw.mp4", None, None).await,
        None,
        2,
    )
    .await;
    attach_media(
        &item,
        "clip",
        &media("video", "media/clip.mp4", Some("media/clip.jpg"), None).await,
        Some(""),
        0,
    )
    .await;
    attach_media(
        &item,
        "files",
        &media("document", "media/brochure.pdf", None, None).await,
        Some("Brochure"),
        0,
    )
    .await;

    let detail = record_view::detail(&item, &showcase).await.unwrap();
    let main_keys: Vec<&str> = detail.main.iter().filter_map(|view| view["key"].as_str()).collect();
    let sidebar_keys: Vec<&str> = detail.sidebar.iter().filter_map(|view| view["key"].as_str()).collect();
    let view = |key: &str| {
        detail
            .main
            .iter()
            .chain(&detail.sidebar)
            .find(|view| view["key"] == key)
            .cloned()
            .unwrap()
    };

    assert_eq!(main_keys, ["overview", "current_price", "cover", "gallery", "clip"]);
    assert_eq!(
        sidebar_keys,
        ["files", "labels", "duration_minutes", "starts_at", "website", "day"]
    );
    assert_eq!(
        view("overview"),
        json!({ "kind": "description", "key": "overview", "text": "Hands-on session" })
    );
    let price = view("current_price");
    assert_eq!(
        (
            price["price"].as_str(),
            price["discount"].as_i64(),
            price["compare"].as_str()
        ),
        (Some("$8.00"), Some(20), Some("$10.00"))
    );
    assert_eq!(view("cover")["alt"], "Cover alt");

    let gallery = view("gallery")["items"].as_array().cloned().unwrap();
    let front = &gallery[0];
    assert_eq!(front["caption"], "Front");
    assert_eq!(front["alt"], "Workshop");
    assert!(
        front["thumb"]
            .as_str()
            .unwrap()
            .starts_with("/img/w=200,q=80,fm=webp/media/front.jpg")
    );
    let tour = &gallery[1];
    assert_eq!(tour["full"], "/storage/media/tour.mp4");
    assert!(
        tour["poster"]
            .as_str()
            .unwrap()
            .starts_with("/img/w=900/media/tour.jpg")
    );
    assert!(tour["thumb"].as_str().unwrap().starts_with("/img/w=200/media/tour.jpg"));
    let raw = &gallery[2];
    assert_eq!(raw["full"], "/storage/media/raw.mp4");
    assert!(raw["poster"].as_str().unwrap().starts_with("data:image/png;base64,"));
    assert_eq!(raw["poster"], raw["thumb"]);

    let clip = &view("clip")["items"][0];
    assert_eq!(
        (clip["label"].as_str(), clip["size"].as_u64()),
        (Some("clip.mp4"), Some(2048))
    );
    assert!(
        clip["poster"]
            .as_str()
            .unwrap()
            .starts_with("/img/w=1200/media/clip.jpg")
    );
    let brochure = &view("files")["items"][0];
    assert_eq!(
        (brochure["label"].as_str(), brochure["poster"].is_null()),
        (Some("Brochure"), true)
    );
    assert_eq!(brochure["filename"], "brochure.pdf");

    assert_eq!(view("labels")["items"], json!(["Outdoor"]));
    assert_eq!(view("duration_minutes")["text"], "45 min");
    assert_eq!(
        view("starts_at")["text"],
        "July 4, 2026 · 10:00 PM – July 5, 2026 · 1:30 AM"
    );
    let website = view("website");
    assert_eq!(
        (website["text"].as_str(), website["href"].as_str()),
        (Some("https:///nowhere"), Some("https:///nowhere"))
    );
    assert_eq!(view("day")["text"], "July 4, 2026");
    assert!(detail.buy_box.is_none() && !detail.loose_buy_box);

    let listed = record(&showcase, "Listed", json!({ "overview": { "en": ["Not text"] } })).await;
    let listed_detail = record_view::detail(&listed, &showcase).await.unwrap();
    assert!(listed_detail.main.iter().all(|view| view["key"] != "overview"));
}

#[laravel::test]
async fn record_cards_show_boolean_badges_meta_and_images(_: Application) {
    let notices = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("notices".to_owned())
                .slug_prefix("notices".to_owned())
                .has_detail_page(false)
                .fields(Some(json!([
                    { "key": "free", "type": "boolean", "label": { "en": "Free entry" } },
                    { "key": "location", "type": "text", "label": { "en": "Location" } },
                    { "key": "photo", "type": "photo" },
                ])))
        })
        .create()
        .await
        .unwrap();
    let open_day = record(&notices, "Open day", json!({ "free": true, "location": "Hall" })).await;
    let closed_day = record(&notices, "Closed day", json!({ "free": false })).await;
    attach_media(
        &open_day,
        "photo",
        &media("image", "media/open.jpg", None, None).await,
        None,
        0,
    )
    .await;
    let keys = ["free".to_owned(), "location".to_owned(), "photo".to_owned()];

    let (cards, fields) = record_view::cards(&[open_day.clone(), closed_day], true, true, &keys)
        .await
        .unwrap();

    assert_eq!(fields.len(), 2);
    assert_eq!(
        (cards[0].badges.clone(), cards[0].meta.clone()),
        (vec!["Free entry".to_owned()], vec!["Hall".to_owned()])
    );
    assert_eq!(cards[0].url, None);
    assert!(
        cards[0]
            .image
            .as_deref()
            .unwrap()
            .starts_with("/img/w=400,q=80,fm=webp/media/open.jpg")
    );
    assert!(
        cards[0]
            .srcset
            .as_deref()
            .unwrap()
            .contains("/img/w=200,q=80,fm=webp/media/open.jpg")
    );
    assert!(cards[1].badges.is_empty() && cards[1].meta.is_empty() && cards[1].image.is_none());

    let plain = record_view::card(&open_day, &notices, false, false, &fields)
        .await
        .unwrap();
    assert!(plain.image.is_none() && plain.srcset.is_none());
}

fn ids(records: &[Record]) -> Vec<i64> {
    records.iter().map(|record| record.id).collect()
}

#[laravel::test]
async fn collection_queries_choose_records_by_source(_: Application) {
    let people = record_type("people", "people", "People", json!([])).await;
    record(&people, "First", json!({})).await;
    let events = record_type("event", "events", "Events", json!([])).await;
    let oldest = record_at(&events, "Oldest", json!({}), 3).await;
    let middle = record_at(&events, "Middle", json!({}), 2).await;
    let newest = record_at(&events, "Newest", json!({}), 1).await;
    let category = Category::factory().create().await.unwrap();
    oldest.attach_categories(&[category.id]).await.unwrap();
    newest.attach_categories(&[category.id]).await.unwrap();
    let resolve = async |content: Value, current: Option<&Record>| {
        ids(&record_collection_query::resolve(&content, current).await.unwrap())
    };

    assert_eq!(
        resolve(json!({ "source": "category", "recordTypeId": events.id }), None).await,
        Vec::<i64>::new()
    );
    assert_eq!(
        resolve(
            json!({ "source": "category", "recordTypeId": events.id.to_string(), "categoryId": category.id as f64 }),
            None
        )
        .await,
        [newest.id, oldest.id]
    );
    assert_eq!(resolve(json!({ "source": "related" }), None).await, Vec::<i64>::new());
    assert_eq!(
        resolve(json!({ "source": "related" }), Some(&middle)).await,
        [newest.id, oldest.id]
    );
    assert_eq!(
        resolve(json!({ "source": "related" }), Some(&oldest)).await,
        [newest.id]
    );
    assert_eq!(
        resolve(json!({ "source": "manual", "recordTypeId": events.id, "recordIds": { "a": newest.id.to_string(), "b": oldest.id as f64 } }), None).await,
        [newest.id, oldest.id]
    );
    assert_eq!(
        resolve(
            json!({ "source": "manual", "recordTypeId": events.id, "recordIds": middle.id }),
            None
        )
        .await,
        [middle.id]
    );
    assert_eq!(
        resolve(
            json!({ "source": "manual", "recordTypeId": events.id, "recordIds": [true, null, "x"] }),
            None
        )
        .await,
        Vec::<i64>::new()
    );
    assert_eq!(
        resolve(
            json!({ "source": "manual", "recordTypeId": people.id, "recordIds": [true] }),
            None
        )
        .await,
        resolve(
            json!({ "source": "manual", "recordTypeId": people.id, "recordIds": [1] }),
            None
        )
        .await
    );
    assert_eq!(
        resolve(json!({ "source": "manual", "recordTypeId": events.id }), None).await,
        Vec::<i64>::new()
    );

    let empty = record_collection_query::paginate(&json!({}), 2, 1, None).await.unwrap();
    assert!(empty.items().is_empty());
    let uncategorised =
        record_collection_query::paginate(&json!({ "source": "category", "recordTypeId": events.id }), 2, 1, None)
            .await
            .unwrap();
    assert!(uncategorised.items().is_empty());
    let manual = record_collection_query::paginate(
        &json!({ "source": "manual", "recordTypeId": events.id, "recordIds": [oldest.id, middle.id, newest.id] }),
        2,
        2,
        None,
    )
    .await
    .unwrap();
    assert_eq!((ids(manual.items()), manual.last_page()), (vec![newest.id], 2));
}

#[laravel::test]
async fn unpublished_records_have_no_neighbours(_: Application) {
    let events = record_type("event", "events", "Events", json!([])).await;
    record_at(&events, "Older", json!({}), 2).await;
    let mut draft = record(&events, "Draft", json!({})).await;
    laravel::model::update!(draft { published_at: None }).await.unwrap();

    let neighbours = record_neighbour_query::for_record(&draft, false).await.unwrap();

    assert!(neighbours.previous.is_none() && neighbours.next.is_none());
}

#[laravel::test]
async fn field_text_formats_columns_and_exports_for_every_kind(_: Application) {
    let people = record_type("people", "people", "People", json!([])).await;
    let ana = record(&people, "Ana", json!({})).await;
    let services = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("services".to_owned())
                .bookable(true)
                .fields(Some(json!([
                    { "key": "hosts", "type": "relationship", "record_type": "people" },
                    { "key": "strangers", "type": "relationship", "record_type": "nobody" },
                    { "key": "photo", "type": "photo" },
                    { "key": "labels", "type": "tags" },
                    { "key": "duration_minutes", "type": "number" },
                    { "key": "day", "type": "date" },
                    { "key": "fee", "type": "money" },
                    { "key": "free", "type": "boolean" },
                    { "key": "starts_at", "type": "datetime" },
                    { "key": "notes", "type": "rich-text" },
                    { "key": "extra", "type": "text" },
                ])))
        })
        .create()
        .await
        .unwrap();
    let massage = record(
        &services,
        "Massage",
        json!({
            "hosts": [ana.id],
            "strangers": [ana.id],
            "labels": { "a": "Calm", "b": 2, "c": null },
            "duration_minutes": "60",
            "fee": "12.5",
            "free": false,
            "starts_at": "2026-07-04T10:00",
            "notes": "<p>One</p><p>Two &amp; three</p><br/>unclosed < tag",
            "extra": null,
        }),
    )
    .await;
    let lonely = record(
        &services,
        "Lonely",
        json!({ "duration_minutes": 30, "day": "2026-07-04T10:00" }),
    )
    .await;
    let photo = media("image", "media/massage.jpg", None, None).await;
    attach_media(&massage, "photo", &photo, None, 0).await;
    attach_media(&massage, "photo", &photo, None, 1).await;
    let unnamed = Media::factory()
        .state(|media, _| media.source("media/unnamed.png".to_owned()).filename(None::<String>))
        .create()
        .await
        .unwrap();
    attach_media(&massage, "photo", &unnamed, None, 2).await;
    let field = |key: &str| services.field_by_key(key).unwrap();
    let column = async |record: &Record, key: &str| {
        record_field_text::column(record, &services, &field(key), true)
            .await
            .unwrap()
    };
    let export = async |record: &Record, key: &str| record_field_text::export(record, &field(key)).await.unwrap();

    assert_eq!(column(&massage, "hosts").await, "Ana");
    assert_eq!(column(&lonely, "hosts").await, "—");
    assert_eq!(column(&massage, "photo").await, "3");
    assert_eq!(column(&massage, "labels").await, "Calm, 2");
    assert_eq!(column(&massage, "duration_minutes").await, "60 min");
    assert_eq!(column(&lonely, "duration_minutes").await, "30 min");
    assert_eq!(column(&lonely, "day").await, "July 4, 2026");
    let listed = async |locale: &'static str| {
        let day = field("day");
        app::localization::with_locale(locale, record_field_text::column(&lonely, &services, &day, false))
            .await
            .unwrap()
    };
    assert_eq!(listed("en").await, "Jul 4, 2026");
    assert_eq!(listed("fr").await, "4 Jul 2026");
    assert_eq!(column(&massage, "fee").await, "$12.50");
    let fee = field("fee");
    let french_fee = async |published_only: bool| {
        app::localization::with_locale(
            "fr",
            record_field_text::column(&massage, &services, &fee, published_only),
        )
        .await
        .unwrap()
    };
    assert_eq!(french_fee(true).await, "12,50\u{a0}$");
    assert_eq!(french_fee(false).await, "$12.50");

    assert_eq!(export(&massage, "hosts").await, "Ana");
    assert_eq!(export(&massage, "photo").await, "massage.jpg; unnamed.png");
    assert_eq!(export(&massage, "labels").await, "Calm; 2");
    assert_eq!(export(&massage, "free").await, "No");
    assert_eq!(export(&massage, "starts_at").await, "2026-07-04 10:00");
    assert_eq!(export(&massage, "notes").await, "One Two & three unclosed");
    assert_eq!(export(&massage, "extra").await, "");

    assert!(
        record_field_text::linked_titles(&[lonely], &field("hosts"))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        record_field_text::linked_titles(std::slice::from_ref(&massage), &field("strangers"))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        record_field_text::linked_titles(&[massage], &field("hosts"))
            .await
            .unwrap(),
        BTreeMap::from([(ana.id, "Ana".to_owned())])
    );
}

#[laravel::test]
async fn record_breadcrumbs_lead_through_the_landing_page(_: Application) {
    let news = record_type("news", "news", "News", json!([])).await;
    let story = record(&news, "Launch day", json!({})).await;
    page("News").await;

    assert_eq!(
        breadcrumbs::trail(Crumbable::Record(&story), true, "").await.unwrap(),
        vec![
            Crumb {
                label: "Home".to_owned(),
                url: Some("/".to_owned()),
            },
            Crumb {
                label: "News".to_owned(),
                url: Some("/news".to_owned()),
            },
            Crumb {
                label: "Launch day".to_owned(),
                url: None,
            },
        ]
    );
    let items = breadcrumbs::schema_items(
        Crumbable::Record(&story),
        "https://example.com/news/launch-day",
        "https://example.com",
    )
    .await
    .unwrap();
    assert_eq!(items[0]["item"], "https://example.com");
    assert_eq!(items[1]["item"], "https://example.com/news");
    assert_eq!(items[2]["item"], "https://example.com/news/launch-day");
}

#[laravel::test]
async fn site_search_reads_sources_in_any_shape_and_skips_hidden_types(_app: Application) {
    let fields = json!([{ "key": "photo", "type": "photo", "label": { "en": "Photo" } }]);
    let events = record_type("event", "events", "Events", fields.clone()).await;
    let notes = RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .key("note")
                .slug_prefix("notes")
                .fields(Some(fields.clone()))
                .has_detail_page(false)
        })
        .create()
        .await
        .unwrap();
    let fair = record(&events, "Summer fair", json!({})).await;
    attach_image(&fair, "photo", "media/fair.jpg").await;
    record(&notes, "Fair notes", json!({})).await;
    let rules = page("Fair rules").await;
    rules
        .store_translations(&texts(&[("description", "<p>How the <b>fair</b> runs</p>")]))
        .await
        .unwrap();

    assert!(
        site_search_query::search("", &["pages".to_owned()], 4, true)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        site_search_query::search("fair", &[], 4, true)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        site_search_query::search("fair", &["pages".to_owned()], 4, true)
            .await
            .unwrap()[0]
            .total,
        1
    );
    let pages = site_search_query::search("fair", &["pages".to_owned(), "999".to_owned()], 4, true)
        .await
        .unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].results[0].excerpt, "How the fair runs");
    let records = site_search_query::search("fair", &[events.id.to_string(), notes.id.to_string()], 4, true)
        .await
        .unwrap();
    assert_eq!(records.len(), 1);
    assert!(records[0].results[0].image.as_deref().unwrap().contains("fair.jpg"));

    assert_eq!(
        site_search_query::sources_from(
            &json!({ "sources": { "a": "pages", "b": 4, "c": true, "d": false, "e": null } })
        ),
        vec!["pages", "4", "1", ""]
    );
    assert_eq!(
        site_search_query::sources_from(&json!({ "sources": "pages" })),
        vec!["pages"]
    );
    assert!(site_search_query::sources_from(&json!({ "sources": null })).is_empty());
}

#[laravel::test]
async fn drafts_and_scheduled_records_stay_off_the_site(app: Application) {
    let events = record_type("event", "events", "Events", json!([])).await;
    let live = record_at(&events, "Live fair", json!({}), 2).await;
    let draft = record_at(&events, "Draft fair", json!({}), 1).await;
    laravel::model::update!(Record::query().filter(Record::id.eq(draft.id)) { status: ContentStatus::Draft })
        .await
        .unwrap();
    let scheduled = record_at(&events, "Future fair", json!({}), 1).await;
    laravel::model::update!(Record::query().filter(Record::id.eq(scheduled.id)) {
        published_at: Some(laravel::now() + 24.hours()),
    })
    .await
    .unwrap();
    let hidden_page = Page::factory().create().await.unwrap();
    hidden_page
        .store_translations(&texts(&[("title", "Fair draft page")]))
        .await
        .unwrap();
    hidden_page.set_slugs().await.unwrap();
    let find = page("Find").await;
    find.update_blocks(&[
        input("search", json!({ "sources": ["pages", events.id.to_string()] })),
        input(
            "collection",
            json!({ "recordTypeId": events.id, "source": "latest", "limit": 10 }),
        ),
    ])
    .await
    .unwrap();

    app.get("/events/live-fair").await.assert_ok();
    app.get("/events/future-fair").await.assert_not_found();

    let index = html(&app, "/events").await;
    assert!(index.contains("Live fair"));
    assert!(!index.contains("Draft fair") && !index.contains("Future fair"));

    assert_eq!(
        ids(&record_collection_query::resolve(
            &json!({ "recordTypeId": events.id, "source": "latest", "limit": 10 }),
            None
        )
        .await
        .unwrap()),
        [live.id]
    );
    let neighbours = record_neighbour_query::for_record(&live, false).await.unwrap();
    assert!(neighbours.previous.is_none() && neighbours.next.is_none());

    let found = html(&app, "/find?search=fair").await;
    let collection = chunks(&found, "collection").concat();
    assert!(collection.contains("Live fair"));
    assert!(!collection.contains("Draft fair") && !collection.contains("Future fair"));
    let results = chunks(&found, "search").concat();
    assert!(results.contains("Live fair"));
    assert!(
        !results.contains("Draft fair") && !results.contains("Future fair") && !results.contains("Fair draft page")
    );
}

#[laravel::test]
async fn a_record_is_only_shown_in_the_languages_it_is_live_in(app: Application) {
    laravel::model::update!(app::models::Locale::query().filter(app::models::Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    let events = record_type("event", "events", "Events", json!([])).await;
    let mut english = record(&events, "Live", json!({})).await;
    laravel::model::update!(english {
        metadata: Some(json!({ "published_locales": ["en"] }))
    })
    .await
    .unwrap();
    let mut both = record(&events, "Both", json!({})).await;
    laravel::model::update!(both {
        metadata: Some(json!({ "published_locales": ["en", "fr"] }))
    })
    .await
    .unwrap();

    app.get("/events/live").await.assert_ok();
    app.get("/fr/events/live").await.assert_not_found();
    app.get("/fr/events/both").await.assert_ok();
}

#[laravel::test]
async fn hidden_records_and_private_files_stay_off_public_record_pages(app: Application) {
    let internal = RecordType::factory()
        .state(|record_type, _| record_type.key("supplier").slug_prefix("suppliers").admin_only(true))
        .create()
        .await
        .unwrap();
    let supplier = record(&internal, "Secret Supplier", json!({})).await;
    let fields = json!([
        { "key": "supplier", "type": "relationship", "record_type": "supplier", "placement": "main", "label": { "en": "Supplier" } },
        { "key": "files", "type": "document", "placement": "main", "label": { "en": "Files" } },
    ]);
    let products = record_type("product", "products", "Products", fields).await;
    let mug = record(&products, "Mug", json!({ "supplier": [supplier.id] })).await;
    let mut contract = media("document", "private/contract.pdf", None, None).await;
    laravel::model::update!(contract { is_private: true }).await.unwrap();
    attach_media(&mug, "files", &contract, None, 0).await;
    let price_list = media("document", "media/a1b2c3.pdf", None, None).await;
    laravel::model::update!(Media::query().filter(Media::id.eq(price_list.id)) {
        filename: Some("Price list \"2026\".pdf".to_owned()),
    })
    .await
    .unwrap();
    let price_list = Media::find(price_list.id).await.unwrap().unwrap();
    attach_media(&mug, "files", &price_list, None, 1).await;
    let field = products
        .field_list()
        .into_iter()
        .find(|field| app::models::field_key(field) == "supplier")
        .unwrap();

    assert!(mug.linked_records(&field, true).await.unwrap().is_empty());
    assert_eq!(ids(&mug.linked_records(&field, false).await.unwrap()), [supplier.id]);

    let body = html(&app, "/products/mug").await;
    assert!(body.contains("Mug"));
    assert!(!body.contains("Secret Supplier"));
    assert!(!body.contains("contract.pdf"));
    assert!(body.contains(r#"href="/storage/media/a1b2c3.pdf""#));
    assert!(body.contains(r#"download="Price list &quot;2026&quot;.pdf""#));
}

#[laravel::test]
async fn members_only_records_are_searchable_by_members_alone(app: Application) {
    let events = record_type("event", "events", "Events", json!([])).await;
    record(&events, "Open fair", json!({})).await;
    let mut lounge = record(&events, "Lounge fair", json!({})).await;
    laravel::model::update!(lounge {
        metadata: Some(json!({ "members_only": true }))
    })
    .await
    .unwrap();
    let find = page("Find").await;
    find.update_blocks(&[input("search", json!({ "sources": [events.id.to_string()] }))])
        .await
        .unwrap();
    let member = app::models::User::factory().create().await.unwrap();

    let guest = html(&app, "/find?search=fair").await;
    assert!(guest.contains("Open fair") && !guest.contains("Lounge fair"));

    let signed_in = app.get("/find?search=fair").acting_as(&member).await.text();
    assert!(signed_in.contains("Open fair") && signed_in.contains("Lounge fair"));
}

#[laravel::test]
async fn record_pages_show_a_breadcrumb_when_their_type_asks_for_one(app: Application) {
    let news = record_type("news", "news", "News", json!([])).await;
    let story = record(&news, "Launch day", json!({})).await;
    page("Home").await;
    page("News").await;

    let shown = html(&app, &format!("/news/{}", story.slug().await.unwrap())).await;
    let trail = &shown[shown.find(r#"<nav aria-label="Breadcrumb">"#).expect("breadcrumb nav")..];
    let trail = &trail[..trail.find("</nav>").unwrap()];

    let home = trail.find(r#"<a href="/""#).expect("home link");
    let landing = trail.find(r#"<a href="/news""#).expect("landing link");
    let current = trail.find(r#"aria-current="page">Launch day"#).expect("record title");
    assert!(home < landing && landing < current, "{trail}");

    laravel::model::update!(RecordType::query().filter(RecordType::id.eq(news.id)) { breadcrumbs: false })
        .await
        .unwrap();
    app::services::page_cache::flush().await.unwrap();
    let plain = html(&app, &format!("/news/{}", story.slug().await.unwrap())).await;
    assert!(!plain.contains(r#"aria-label="Breadcrumb""#));
}

#[laravel::test]
async fn record_pages_follow_their_own_layout_settings(app: Application) {
    page("Home").await;
    let news = record_type("news", "news", "News", json!([])).await;
    let plain = record(&news, "Plain story", json!({})).await;
    let styled = record(&news, "Styled story", json!({})).await;
    laravel::model::update!(Record::query().filter(Record::id.eq(styled.id)) {
        metadata: Some(json!({ "layout": {
            "hideHeader": true,
            "hideFooter": true,
            "backgroundColor": "#112233",
            "backgroundImage": { "source": "media/wall.jpg" },
            "backgroundFixed": true,
            "customCss": ".story { color: red; }</style><script>alert(1)</script>",
        } })),
    })
    .await
    .unwrap();

    let shown = html(&app, &format!("/news/{}", plain.slug().await.unwrap())).await;
    assert!(shown.contains("data-site-header") && shown.contains("data-site-footer"));

    let styled = html(&app, &format!("/news/{}", styled.slug().await.unwrap())).await;
    assert!(!styled.contains("<header data-site-header"));
    assert!(!styled.contains("<footer data-site-footer"));
    assert!(styled.contains("background-color:#112233"));
    assert!(styled.contains("background-attachment:fixed"));
    assert!(styled.contains("/img/w=1920"));
    assert!(styled.contains(".story { color: red; }"));
    assert!(!styled.contains("</style><script>"));
}

#[laravel::test]
async fn a_record_only_opens_under_its_own_types_prefix(app: Application) {
    let events = record_type("events", "events", "Events", json!([])).await;
    let people = record_type("people", "people", "People", json!([])).await;
    let gala = record(&events, "Gala", json!({})).await;
    record(&people, "Ada", json!({})).await;
    let slug = gala.slug().await.unwrap();

    app.get(format!("/events/{slug}")).await.assert_ok();
    app.get(format!("/people/{slug}")).await.assert_not_found();
}

#[laravel::test]
async fn products_show_a_sold_badge_when_sold_or_out_of_stock(app: Application) {
    let products = record_type(
        "products",
        "products",
        "Products",
        json!([
            { "key": "current_price", "type": "money", "placement": "main" },
            { "key": "sold", "type": "boolean", "placement": "hidden" },
        ]),
    )
    .await;
    let badge = r#"text-(--wire-accent)">Sold</span>"#;
    let sold = record(&products, "Sold lamp", json!({ "current_price": 20, "sold": true })).await;
    let available = record(&products, "Spare lamp", json!({ "current_price": 20, "sold": false })).await;
    let unpriced = record(&products, "Free lamp", json!({ "sold": true })).await;
    let empty = record(&products, "Empty lamp", json!({ "current_price": 20 })).await;
    laravel::model::update!(Record::query().filter(Record::id.eq(empty.id)) { stock: Some(0) })
        .await
        .unwrap();

    for (product, shown) in [(&sold, true), (&available, false), (&unpriced, true), (&empty, true)] {
        let page = html(&app, &format!("/products/{}", product.slug().await.unwrap())).await;
        assert_eq!(page.contains(badge), shown, "{}", product.id);
    }
}

#[laravel::test]
async fn collection_cards_carry_their_own_css_hook(app: Application) {
    let news = record_type("news", "news", "News", json!([])).await;
    record(&news, "Launch day", json!({})).await;
    let listing = page("Home").await;
    listing
        .update_blocks(&[input("collection", json!({ "recordTypeId": news.id }))])
        .await
        .unwrap();

    let shown = html(&app, "/").await;
    assert!(shown.contains("wire-card wire-card--collection"));
    assert!(shown.contains("Launch day"));
}

#[laravel::test]
async fn neighbours_break_ties_by_id_and_stay_inside_the_type(_: Application) {
    let events = record_type("event", "events", "Events", json!([])).await;
    let people = record_type("person", "people", "People", json!([])).await;
    let at = laravel::now() - 2.hours();
    let mut trio = Vec::new();
    for title in ["First", "Second", "Third"] {
        let mut item = record(&events, title, json!({})).await;
        laravel::model::update!(item {
            published_at: Some(at.clone())
        })
        .await
        .unwrap();
        trio.push(Record::find(item.id).await.unwrap().unwrap());
    }
    record_at(&people, "Newer elsewhere", json!({}), 0).await;

    let middle = record_neighbour_query::for_record(&trio[1], false).await.unwrap();
    assert_eq!(middle.previous.map(|item| item.id), Some(trio[0].id));
    assert_eq!(middle.next.map(|item| item.id), Some(trio[2].id));

    let last = record_neighbour_query::for_record(&trio[2], false).await.unwrap();
    assert!(last.next.is_none());
}

#[laravel::test]
async fn a_related_collection_can_point_at_another_type(_: Application) {
    let events = record_type("event", "events", "Events", json!([])).await;
    let people = record_type("person", "people", "People", json!([])).await;
    let category = Category::factory().create().await.unwrap();
    let current = record(&events, "Gala", json!({})).await;
    let sibling = record(&events, "Ball", json!({})).await;
    let host = record(&people, "Ada", json!({})).await;
    for item in [&current, &sibling, &host] {
        item.categories().attach(&category).await.unwrap();
    }

    let related = record_collection_query::resolve(
        &json!({ "source": "related", "recordTypeId": people.id }),
        Some(&current),
    )
    .await
    .unwrap();

    assert_eq!(related.iter().map(|item| item.id).collect::<Vec<_>>(), [host.id]);
}

#[laravel::test]
async fn site_search_matches_page_titles_and_descriptions(_: Application) {
    page("Hormone guide").await;
    let unrelated = page("Unrelated").await;
    unrelated
        .store_translations(&texts(&[
            ("title", "Unrelated"),
            ("description", "Notes on hormone balance"),
        ]))
        .await
        .unwrap();
    page("Opening hours").await;

    let found = site_search_query::search("hormone", &["pages".to_owned()], 4, true)
        .await
        .unwrap();

    assert_eq!(found[0].total, 2);
    let mut titles: Vec<&str> = found[0].results.iter().map(|result| result.title.as_str()).collect();
    titles.sort_unstable();
    assert_eq!(titles, ["Hormone guide", "Unrelated"]);
}

#[laravel::test]
async fn a_records_plain_text_joins_its_overview_and_blocks(_: Application) {
    let news = record_type(
        "news",
        "news",
        "News",
        json!([
            { "key": "overview", "type": "rich-text", "translatable": true },
        ]),
    )
    .await;
    let story = record(
        &news,
        "Story",
        json!({ "overview": { "en": "<p>Handmade &amp; local.</p>" } }),
    )
    .await;
    story
        .update_blocks(&[BlockInput {
            id: None,
            r#type: "rich-text".to_owned(),
            content: json!({ "body": { "en": "<p>Built to last.</p>" } })
                .as_object()
                .cloned()
                .unwrap(),
        }])
        .await
        .unwrap();

    assert_eq!(
        app::models::behaviours::HasSeo::plain_text(&story, Some("en"))
            .await
            .unwrap(),
        "Handmade & local. Built to last."
    );
}

async fn french_guide(data: Value, texts: Value) -> Record {
    laravel::model::update!(app::models::Locale::query().filter(app::models::Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    let guides = record_type(
        "guide",
        "guides",
        "Guides",
        json!([
            { "key": "heading", "type": "text", "translatable": true, "placement": "hidden" },
            { "key": "overview", "type": "rich-text", "translatable": true, "placement": "main" },
            { "key": "tagline", "type": "text", "translatable": true, "placement": "main", "searchable": true },
            { "key": "level", "type": "text", "translatable": true, "placement": "sidebar" },
            { "key": "photo", "type": "photo", "translatable": true, "placement": "main" },
        ]),
    )
    .await;
    let guide = record(&guides, "Guide", data).await;
    guide
        .store_translations(&serde_json::from_value(texts).unwrap())
        .await
        .unwrap();
    guide.set_slugs().await.unwrap();
    laravel::model::update!(Record::query().filter(Record::id.eq(guide.id)) {
        metadata: Some(json!({ "published_locales": ["en", "fr"] })),
    })
    .await
    .unwrap();

    guide.fresh().await.unwrap().unwrap()
}

async fn in_french<T>(work: impl Future<Output = laravel::Result<T>>) -> T {
    app::localization::with_locale("fr", work).await.unwrap()
}

#[laravel::test]
async fn record_texts_without_a_translation_show_the_main_language(app: Application) {
    let guide = french_guide(
        json!({
            "heading": { "en": "Care for oak", "fr": "" },
            "overview": { "en": "<p>Oil it twice a year.</p>" },
            "tagline": { "en": "Simple upkeep", "fr": null },
            "level": { "en": "Beginner", "fr": "Débutant" },
        }),
        json!({ "title": { "en": "Oak", "fr": "" }, "description": { "en": "", "fr": "" } }),
    )
    .await;

    let slug = in_french(guide.slug()).await;
    app.get(format!("/fr/guides/{slug}"))
        .await
        .assert_ok()
        .assert_see("Care for oak")
        .assert_see("Oil it twice a year.")
        .assert_see("Simple upkeep")
        .assert_see("Débutant")
        .assert_dont_see("Beginner");
    assert_eq!(in_french(guide.display_excerpt(100)).await, "Oil it twice a year.");
    assert_eq!(
        in_french(app::models::behaviours::HasSeo::plain_text(&guide, None)).await,
        "Oil it twice a year."
    );
    let found = in_french(site_search_query::search("upkeep", &["guide".to_owned()], 4, true)).await;
    assert_eq!(found[0].results[0].title, "Care for oak");
}

#[laravel::test]
async fn a_translated_title_and_description_come_before_texts_in_the_main_language(app: Application) {
    let guide = french_guide(
        json!({
            "heading": { "en": "Care for oak" },
            "overview": { "en": "<p>Oil it twice a year.</p>" },
        }),
        json!({
            "title": { "en": "Oak", "fr": "Chêne" },
            "description": { "en": "Oak care", "fr": "Entretien du chêne" },
        }),
    )
    .await;

    assert_eq!(in_french(guide.display_heading()).await, "Chêne");
    assert_eq!(in_french(guide.display_excerpt(100)).await, "Entretien du chêne");
    assert_eq!(guide.display_heading().await.unwrap(), "Care for oak");
    let slug = in_french(guide.slug()).await;
    app.get(format!("/fr/guides/{slug}"))
        .await
        .assert_ok()
        .assert_see("Entretien du chêne")
        .assert_dont_see("Oil it twice a year.");
}

async fn attach_in(locale: &str, record: &Record, role: &str, source: &str) {
    let media = media("image", source, None, None).await;
    let (locale, role) = (locale.to_owned(), role.to_owned());
    Mediable::factory()
        .for_(Mediable::mediable, record)
        .for_(Mediable::media, &media)
        .state(move |item, _| {
            item.role(role.clone()).locale(locale.clone()).crop(Some(
                json!({ "desktop": { "crop_w": 1200, "crop_h": 630, "crop_x": 0, "crop_y": 0 } }),
            ))
        })
        .create()
        .await
        .unwrap();
}

fn share_image(html: &str) -> &str {
    html.split(r#"property="og:image" content=""#)
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_default()
}

#[laravel::test]
async fn images_without_a_translation_come_from_the_main_language(app: Application) {
    let guide = french_guide(
        json!({}),
        json!({ "title": { "en": "Oak", "fr": "Chêne" }, "description": { "en": "", "fr": "" } }),
    )
    .await;
    attach_in("en", &guide, "photo", "media/oak.jpg").await;
    attach_in("en", &guide, "og_image", "media/oak-share.jpg").await;
    let slug = in_french(guide.slug()).await;
    let address = format!("/fr/guides/{slug}");

    let page = html(&app, &address).await;
    assert!(page.contains("media/oak.jpg"));
    assert!(share_image(&page).contains("media/oak-share.jpg"));

    attach_in("fr", &guide, "photo", "media/chene.jpg").await;
    attach_in("fr", &guide, "og_image", "media/chene-share.jpg").await;
    app::services::page_cache::flush().await.unwrap();

    let page = html(&app, &address).await;
    assert!(page.contains("media/chene.jpg"));
    assert!(!page.contains("media/oak.jpg"));
    assert!(share_image(&page).contains("media/chene-share.jpg"));

    let page = html(&app, "/guides/oak").await;
    assert!(page.contains("media/oak.jpg"));
    assert!(!page.contains("media/chene.jpg"));
}

#[laravel::test]
async fn the_primary_image_skips_videos_and_other_fields_and_keeps_its_crop(_: Application) {
    let kit = record_type(
        "kit",
        "kit",
        "Kit",
        json!([
            { "key": "label", "type": "text" },
            { "key": "odd", "type": "bogus" },
            { "key": "gallery", "type": "media-gallery" },
        ]),
    )
    .await;
    let item = record(&kit, "Tent", json!({})).await;
    let clip = media("video", "media/clip.mp4", Some("media/clip.jpg"), None).await;
    let tent = media("image", "media/tent.jpg", None, None).await;
    attach_media(&item, "gallery", &clip, None, 0).await;
    Mediable::factory()
        .for_(Mediable::mediable, &item)
        .for_(Mediable::media, &tent)
        .state(|row, _| {
            row.role("gallery").locale("en").position(1u16).crop(Some(
                json!({ "default": { "crop_w": 400, "crop_h": 300, "crop_x": 5, "crop_y": 10 } }),
            ))
        })
        .create()
        .await
        .unwrap();

    let primary = item.primary_image(&kit).await.unwrap().unwrap();

    assert_eq!(primary.media_id, tent.id);
    assert!(app::services::media_urls::media_image_url(&primary, 400).contains("crop=400-300-5-10"));
}

#[laravel::test]
async fn a_price_counts_as_content_when_priced_sold_or_out_of_stock(_: Application) {
    let shop = record_type(
        "shop",
        "shop",
        "Shop",
        json!([{ "key": "current_price", "type": "money" }]),
    )
    .await;
    let price = shop.field_by_key("current_price").unwrap();
    let priced = record(&shop, "Priced", json!({ "current_price": "5.00" })).await;
    let sold = record(&shop, "Sold", json!({ "sold": true })).await;
    let mut empty = record(&shop, "Empty", json!({})).await;
    laravel::model::update!(empty { stock: Some(0) }).await.unwrap();
    let nothing = record(&shop, "Nothing", json!({})).await;

    for (item, expected) in [(&priced, true), (&sold, true), (&empty, true), (&nothing, false)] {
        assert_eq!(item.has_field_content(&price).await.unwrap(), expected, "{}", item.id);
    }
}

#[laravel::test]
async fn exports_give_whole_values_and_draft_links(_: Application) {
    let people = record_type("people", "people", "People", json!([])).await;
    let mut hidden = record(&people, "Hidden host", json!({})).await;
    laravel::model::update!(hidden {
        status: ContentStatus::Draft,
        published_at: None
    })
    .await
    .unwrap();
    let services = record_type(
        "services",
        "services",
        "Services",
        json!([
            { "key": "summary", "type": "text" },
            { "key": "tagline", "type": "text", "translatable": true },
            { "key": "hosts", "type": "relationship", "record_type": "people" },
        ]),
    )
    .await;
    let long = "a".repeat(120);
    let item = record(
        &services,
        "Massage",
        json!({ "summary": long, "tagline": { "en": "Relax", "fr": "Détente" }, "hosts": [hidden.id] }),
    )
    .await;
    let export = async |key: &str| {
        record_field_text::export(&item, &services.field_by_key(key).unwrap())
            .await
            .unwrap()
    };

    assert_eq!(export("summary").await, long);
    assert_eq!(export("tagline").await, "Relax");
    assert_eq!(export("hosts").await, "Hidden host");
}

async fn found_titles(query: &str, source: &str) -> Vec<String> {
    site_search_query::search(query, &[source.to_owned()], 24, true)
        .await
        .unwrap()
        .into_iter()
        .flat_map(|group| group.results)
        .map(|result| result.title)
        .collect()
}

async fn write(page: &Page, body: &str) {
    page.update_blocks(&[input("rich-text", json!({ "body": { "en": body } }))])
        .await
        .unwrap();
}

#[laravel::test]
async fn site_search_finds_words_in_the_text_of_pages_and_records(_: Application) {
    let guides = record_type(
        "guide",
        "guides",
        "Guides",
        json!([{ "key": "overview", "type": "rich-text", "translatable": true }]),
    )
    .await;
    let moving = record(
        &guides,
        "Moving house",
        json!({ "overview": { "en": "<p>Before you pack.</p>" } }),
    )
    .await;
    moving
        .update_blocks(&[input(
            "accordion",
            json!({ "items": [{ "id": "a", "title": { "en": "Boxes" }, "body": { "en": "<p>Label the crates.</p>" } }] }),
        )])
        .await
        .unwrap();
    write(&page("Opening hours").await, "<p>Closed on bank holidays.</p>").await;
    let members = page("Member news").await;
    write(&members, "<p>Holidays for members.</p>").await;
    laravel::model::update!(Page::query().filter(Page::id.eq(members.id)) { metadata: Some(json!({ "members_only": true })) })
        .await
        .unwrap();
    let draft = page("Next year").await;
    write(&draft, "<p>Holidays next year.</p>").await;
    laravel::model::update!(Page::query().filter(Page::id.eq(draft.id)) { status: ContentStatus::Draft })
        .await
        .unwrap();

    assert_eq!(found_titles("holidays", "pages").await, ["Opening hours"]);
    assert_eq!(found_titles("crates", "guide").await, ["Moving house"]);
    assert_eq!(found_titles("pack", "guide").await, ["Moving house"]);
    assert_eq!(found_titles("crates", &guides.id.to_string()).await, ["Moving house"]);
    assert!(found_titles("accordion", "guide").await.is_empty());
    assert!(found_titles("crates", "unknown").await.is_empty());
}

#[laravel::test]
async fn site_search_needs_every_word_in_any_order_whatever_the_accents(_: Application) {
    write(&page("Heart of Spring").await, "<p>A café in Montréal, 50% off</p>").await;
    page("Spring Heart").await;
    page("Spring lamb").await;

    assert_eq!(found_titles("spring heart", "pages").await.len(), 2);
    assert_eq!(
        found_titles("montreal \u{201c}CAFE\u{301}\u{201d}", "pages").await,
        ["Heart of Spring"]
    );
    assert_eq!(found_titles("spring, café", "pages").await, ["Heart of Spring"]);
    assert_eq!(found_titles("50%", "pages").await, ["Heart of Spring"]);
    assert!(found_titles("spring zebra", "pages").await.is_empty());
    assert_eq!(found_titles("%", "pages").await, ["Heart of Spring"]);
    assert!(found_titles("?!", "pages").await.is_empty());
}

#[laravel::test]
async fn text_in_any_alphabet_can_be_read_and_searched(_: Application) {
    write(
        &page("Travel").await,
        "<p>İİİ é</p><p>İstanbul, Straße, Łódź</p><p>Привет, 北京</p>",
    )
    .await;

    for query in ["istanbul", "strasse", "lodz", "привет", "ПРИВЕТ", "北京"] {
        assert_eq!(found_titles(query, "pages").await, ["Travel"], "{query}");
    }
    assert!(found_titles("privet", "pages").await.is_empty());
}

#[laravel::test]
async fn site_search_puts_title_matches_first_and_newest_first_among_equals(_: Application) {
    let news = record_type("news", "news", "News", json!([])).await;
    let in_text = record_at(&news, "Opening night", json!({}), 1).await;
    in_text
        .update_blocks(&[input(
            "rich-text",
            json!({ "body": { "en": "<p>Fine art for all.</p>" } }),
        )])
        .await
        .unwrap();
    record_at(&news, "Gentle heart", json!({}), 2).await;
    record_at(&news, "Art fair", json!({}), 9).await;
    record_at(&news, "Art class", json!({}), 5).await;

    assert_eq!(
        found_titles("art", "news").await,
        ["Art class", "Art fair", "Gentle heart", "Opening night"]
    );
}

#[laravel::test]
async fn site_search_shows_the_sentence_that_matched(app: Application) {
    let long = "Nothing to see in this sentence. ".repeat(12);
    write(
        &page("Handbook").await,
        &format!("<p>{long}Ask for R&amp;D &lt;b&gt;résumés&lt;/b&gt; at the desk. {long}</p>"),
    )
    .await;
    let find = page("Find").await;
    find.update_blocks(&[input("search", json!({ "sources": ["pages"] }))])
        .await
        .unwrap();

    let found = site_search_query::search("resumes", &["pages".to_owned()], 4, true)
        .await
        .unwrap();
    let result = &found[0].results[0];
    assert!(result.excerpt.starts_with("Ask for R&D") && result.excerpt.ends_with("..."));
    assert!(result.excerpt.chars().count() <= 166);
    let matched: Vec<&str> = result
        .parts
        .iter()
        .filter(|part| part.matched)
        .map(|part| part.text.as_str())
        .collect();
    assert_eq!(matched, ["résumés"]);

    let shown = html(&app, "/find?search=resumes").await;
    assert!(shown.contains(">résumés</mark>"));
    assert!(shown.contains("&lt;b&gt;<mark") && !shown.contains("<b><mark"));

    write(
        &page("Ledger").await,
        &format!("<p>{}ledgers {}</p>", "word ".repeat(60), "word ".repeat(60)),
    )
    .await;
    let unbroken = site_search_query::search("ledgers", &["pages".to_owned()], 4, true)
        .await
        .unwrap();
    assert!(unbroken[0].results[0].excerpt.starts_with("...word"));

    let by_title = site_search_query::search("handbook", &["pages".to_owned()], 4, true)
        .await
        .unwrap();
    assert!(by_title[0].results[0].excerpt.starts_with("Nothing to see"));
}

#[laravel::test]
async fn search_blocks_link_to_all_results_a_page_at_a_time(app: Application) {
    let patterns = record_type("pattern", "patterns", "Patterns", json!([])).await;
    for number in 1..=30 {
        record_at(&patterns, &format!("Heart {number:02}"), json!({}), number).await;
    }
    page("Heart care").await;
    let find = page("Find").await;
    find.update_blocks(&[input(
        "search",
        json!({ "sources": ["pages", patterns.id.to_string()], "perType": 4 }),
    )])
    .await
    .unwrap();
    let cards = |html: &str| html.matches("wire-card--search").count();

    let first = html(&app, "/find?search=heart").await;
    assert!(first.contains("Show all 30") && !first.contains("Show all 1<"));
    assert!(first.contains(&format!("?search=heart&amp;in={0}#search-", patterns.id)));
    assert!(!first.contains("data-pagination"));
    assert_eq!(cards(&first), 5);

    let all = html(&app, &format!("/find?search=heart&in={}", patterns.id)).await;
    assert_eq!(cards(&all), 24);
    assert!(all.contains("Heart 24") && !all.contains("Heart 25") && !all.contains("Heart care"));
    assert!(all.contains("data-pagination") && all.contains("page=2") && all.contains("All results"));
    assert!(!all.contains("Show all"));

    let second = html(&app, &format!("/find?search=heart&in={}&page=2", patterns.id)).await;
    assert_eq!(cards(&second), 6);
    assert!(second.contains("Heart 30"));

    let beyond = html(&app, &format!("/find?search=heart&in={}&page=99", patterns.id)).await;
    assert!(beyond.contains("Heart 30"));

    let unknown = html(&app, "/find?search=heart&in=secret").await;
    assert_eq!(cards(&unknown), 5);
}

#[laravel::test]
async fn site_search_reads_the_language_the_visitor_is_in(app: Application) {
    laravel::model::update!(app::models::Locale::query().filter(app::models::Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    let both = json!({ "published_locales": ["en", "fr"] });
    let menu = page("Menu").await;
    menu.update_blocks(&[input(
        "rich-text",
        json!({ "body": { "en": "<p>Cheese</p>", "fr": "<p>Fromage</p>" } }),
    )])
    .await
    .unwrap();
    let find = page("Find").await;
    find.update_blocks(&[input("search", json!({ "sources": ["pages"] }))])
        .await
        .unwrap();
    laravel::model::update!(Page::query().filter(Page::id.is_in([menu.id, find.id])) { metadata: Some(both) })
        .await
        .unwrap();

    assert!(html(&app, "/find?search=cheese").await.contains("wire-card--search"));
    assert!(!html(&app, "/find?search=fromage").await.contains("wire-card--search"));
    assert!(
        html(&app, "/fr/find?search=fromage")
            .await
            .contains("wire-card--search")
    );
    assert!(!html(&app, "/fr/find?search=cheese").await.contains("wire-card--search"));
}

#[laravel::test]
async fn record_dates_follow_the_language_of_the_page(app: Application) {
    laravel::model::update!(app::models::Locale::query().filter(app::models::Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::services::settings::set([("ui_translations".to_owned(), json!({ "fr": { "July": "Juil" } }))])
        .await
        .unwrap();
    let fields = json!([
        { "key": "starts_at", "type": "datetime", "label": { "en": "Starts" } },
        { "key": "day", "type": "date", "label": { "en": "Day" }, "placement": "main" },
    ]);
    let events = record_type("event", "events", "Events", fields).await;
    let mut fair = record(
        &events,
        "Fair",
        json!({ "starts_at": "2026-07-04T16:05", "day": "2026-07-01" }),
    )
    .await;
    laravel::model::update!(fair {
        metadata: Some(json!({ "published_locales": ["en", "fr"] }))
    })
    .await
    .unwrap();

    app.get("/events/fair")
        .await
        .assert_see("July 4, 2026 · 4:05 PM")
        .assert_see("July 1, 2026");
    app.get("/fr/events/fair")
        .await
        .assert_see("4 Juil 2026 · 16:05")
        .assert_see("1er Juil 2026");

    let date = parse_date(&json!("2026-07-04T16:05")).unwrap();
    assert_eq!(date.long_date("en-GB").await, "4 July 2026");
    let dates = app::services::ui_strings::catalog()
        .iter()
        .find(|group| group.group == "Dates")
        .unwrap();
    assert_eq!(dates.strings.len(), 26);
    assert!(dates.strings.contains(&"July".to_owned()) && dates.strings.contains(&"Saturday".to_owned()));
}
