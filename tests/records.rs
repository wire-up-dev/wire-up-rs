use std::collections::BTreeMap;

use app::models::behaviours::BlockInput;
use app::models::{
    Category, ContentStatus, Field, FieldPlacement, FieldType, HasBlocks, HasSlugs, HasTranslations, Media, Mediable,
    Page, Record, RecordType,
};
use app::services::record_field_text;
use app::services::record_view::{is_email, is_hex_color, parse_date, url_host};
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
        .state(move |media, _| media.source(source.clone()).width(2000u32))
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
fn dates_and_values_format_like_the_php_views() {
    let date = parse_date(&json!("2026-07-04T16:05")).unwrap();
    assert_eq!(date.long_date(), "July 4, 2026");
    assert_eq!(date.time(), "4:05 PM");
    assert_eq!(parse_date(&json!("2026-01-09")).unwrap().time(), "12:00 AM");
    assert_eq!(parse_date(&json!("2026-02-30")), None);
    assert_eq!(parse_date(&json!("soon")), None);
    assert_eq!(parse_date(&json!(20260704)), None);

    assert_eq!(url_host("https://www.example.com/fair?x=1"), "www.example.com");
    assert_eq!(url_host("https://user@example.com:8080"), "example.com");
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

    assert_eq!(column("starts_at").await, "2026-07-04 10:00");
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
