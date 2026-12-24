use std::collections::BTreeMap;

use app::models::behaviours::Content;
use app::models::{
    Category, HasCategories, HasSlugs, HasTranslations, Locale, Mediable, Record, RecordType, Slug, Translation,
};
use app::services::settings;
use laravel::model::{MorphType, create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::drafts::{image, live, product, product_type};

async fn feed(app: &Application) -> String {
    let response = app.get("/products/feed.xml").await;
    response
        .assert_ok()
        .assert_header("content-type", "application/rss+xml; charset=UTF-8");

    response.text()
}

async fn set_metadata(record: &Record, key: &str, value: Value) {
    let mut metadata = record.metadata.clone().unwrap();
    metadata[key] = value;
    update!(Record::query().filter(Record::id.eq(record.id)) { metadata: Some(metadata) })
        .await
        .unwrap();
}

#[laravel::test]
async fn a_feed_lists_the_newest_items_with_their_details(app: Application) {
    let products = product_type(false).await;
    let chair = product(&products, "Tables & <chairs>").await;
    create!(Mediable {
        media_id: image("front.jpg").await.id,
        mediable_type: Record::media_owner(),
        mediable_id: chair.id,
        role: "photo",
        locale: "en",
    })
    .await
    .unwrap();
    let category = Category::factory().create().await.unwrap();
    create!(Translation {
        translatable_type: MorphType::of::<Category>(),
        translatable_id: category.id,
        locale: "en",
        key: "name",
        body: "Oak & ash",
    })
    .await
    .unwrap();
    chair.attach_categories(&[category.id]).await.unwrap();
    update!(Translation::query().filter(chair.translation_owner() & Translation::key.eq("description")) {
        body: Some("Solid\u{8} wood".to_owned()),
    })
    .await
    .unwrap();
    let stool = product(&products, "Stool").await;
    update!(Record::query().filter(Record::id.eq(stool.id)) { published_at: Some(laravel::now() - 1.minutes()) })
        .await
        .unwrap();

    let xml = feed(&app).await;

    assert!(xml.starts_with(r#"<?xml version="1.0" encoding="UTF-8"?>"#));
    assert!(xml.contains(r#"<atom:link href="http://localhost/products/feed.xml" rel="self""#));
    assert!(!xml.contains("<description></description>"));
    assert!(
        xml.find("<title>Stool</title>").unwrap() < xml.find("<title>Tables &amp; &lt;chairs&gt;</title>").unwrap()
    );
    assert!(xml.contains(&format!(
        "<link>http://localhost/products/{}</link>",
        chair.slug().await.unwrap()
    )));
    assert!(xml.contains("<category>Oak &amp; ash</category>"));
    assert!(xml.contains("<description>Solid wood</description>"));
    assert!(xml.contains(r#"<media:content url="http://localhost/img/"#));
    let published = chair.published_at.unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000");
    assert!(xml.contains(&format!("<pubDate>{published}</pubDate>")));
}

#[laravel::test]
async fn a_feed_leaves_out_what_visitors_should_not_find(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    let products = product_type(false).await;
    product(&products, "Shown").await;
    for (title, key, value) in [
        ("Hidden", "noindex", json!(true)),
        ("Members", "members_only", json!(true)),
        ("Ended", "unpublish_at", json!("2020-01-01T00:00:00Z")),
        ("French", "published_locales", json!(["fr"])),
    ] {
        set_metadata(&product(&products, title).await, key, value).await;
    }
    let later = product(&products, "Scheduled").await;
    update!(Record::query().filter(Record::id.eq(later.id)) { published_at: Some(laravel::now() + 10.minutes()) })
        .await
        .unwrap();

    let xml = feed(&app).await;
    assert_eq!(xml.matches("<item>").count(), 1);
    assert!(xml.contains("<title>Shown</title>"));

    app.travel(11.minutes());
    assert!(feed(&app).await.contains("<title>Scheduled</title>"));
}

#[laravel::test]
async fn a_feed_stops_at_twenty_items(app: Application) {
    let products = product_type(false).await;
    for number in 0..21 {
        product(&products, &format!("Item {number}")).await;
    }

    assert_eq!(feed(&app).await.matches("<item>").count(), 20);
}

#[laravel::test]
async fn an_item_keeps_its_id_when_its_address_changes(app: Application) {
    let products = product_type(false).await;
    let chair = product(&products, "Chair").await;
    let id = format!(
        r#"<guid isPermaLink="false">http://localhost#record-{}</guid>"#,
        chair.id
    );
    assert!(feed(&app).await.contains(&id));

    update!(Slug::query() { slug: "armchair" }).await.unwrap();
    laravel::cache::flush().await.unwrap();
    let xml = feed(&app).await;
    assert!(xml.contains("/products/armchair</link>"));
    assert!(xml.contains(&id));
}

#[laravel::test]
async fn an_unchanged_feed_is_not_sent_again(app: Application) {
    let products = product_type(false).await;
    product(&products, "Chair").await;
    let first = app.get("/products/feed.xml").await;
    let etag = first.header("etag").unwrap().to_owned();

    for known in [etag.clone(), format!("W/{etag}")] {
        app.get("/products/feed.xml")
            .header("if-none-match", known)
            .await
            .assert_status(304);
    }

    product(&products, "Stool").await;
    app.get("/products/feed.xml")
        .header("if-none-match", etag)
        .await
        .assert_ok();
}

#[laravel::test]
async fn only_types_with_public_pages_have_a_feed(app: Application) {
    product_type(false).await;
    app.get("/missing/feed.xml").await.assert_not_found();
    feed(&app).await;

    settings::set(vec![("noindex".to_owned(), json!(true))]).await.unwrap();
    app.get("/products/feed.xml").await.assert_not_found();
    settings::set(vec![("noindex".to_owned(), json!(false))]).await.unwrap();

    update!(RecordType::query() { has_detail_page: false }).await.unwrap();
    app.get("/products/feed.xml").await.assert_not_found();
    update!(RecordType::query() { has_detail_page: true, admin_only: true })
        .await
        .unwrap();
    app.get("/products/feed.xml").await.assert_not_found();
}

#[laravel::test]
async fn pages_of_the_type_point_readers_to_the_feed(app: Application) {
    let link = r#"type="application/rss+xml" title="Products – "#;
    let products = product_type(false).await;
    update!(RecordType::query() { has_index_page: true }).await.unwrap();
    product(&products, "Chair").await;
    live("About").await;

    app.get("/products").await.assert_see_html(link);
    app.get("/products/chair").await.assert_see_html(link);
    assert!(!app.get("/about").await.text().contains("application/rss+xml"));

    live("Products").await;
    app.get("/products").await.assert_see_html(link);
}

#[laravel::test]
async fn every_language_has_its_own_feed(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    let products = product_type(false).await;
    let chair = product(&products, "Chair").await;
    set_metadata(&chair, "published_locales", json!(["en", "fr"])).await;
    chair
        .update_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("fr".to_owned(), "Chaise".to_owned())]),
        )]))
        .await
        .unwrap();
    chair
        .update_slugs(&BTreeMap::from([("fr".to_owned(), "chaise".to_owned())]))
        .await
        .unwrap();

    app.get("/fr/products/feed.xml")
        .await
        .assert_ok()
        .assert_see_html("<title>Chaise</title><link>http://localhost/fr/products/chaise</link>")
        .assert_see_html("<language>fr</language>");
}
