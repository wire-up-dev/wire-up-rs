use std::collections::BTreeMap;

use app::jobs::GenerateShareImage;
use app::models::behaviours::HasTranslations;
use app::models::{ContentStatus, Page, Record, RecordType};
use app::services::breadcrumbs::Crumbable;
use app::services::share_images::{self, Card};
use app::services::site_settings::SiteSettings;
use app::services::{self, settings};
use laravel::model::update;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::support::ipv6_neighbour;

fn unique_id() -> i64 {
    1_000_000_000
        + i64::from(
            laravel::str::uuid().as_bytes()[..4]
                .iter()
                .fold(0u32, |sum, byte| sum * 31 + u32::from(*byte))
                % 1_000_000_000,
        )
}

fn sample_card(title: &str) -> Card {
    Card {
        title: title.to_owned(),
        title_size: if title.chars().count() > 60 { 64 } else { 84 },
        brand: "Wire Up".to_owned(),
        background: "#0f172a".to_owned(),
        foreground: "#f8fafc".to_owned(),
        accent: "#f59e0b".to_owned(),
        font: "system-ui, sans-serif".to_owned(),
    }
}

async fn page(title: &str, metadata: Value) -> Page {
    let id = unique_id();
    let page = Page::factory()
        .state(move |page, _| {
            page.id(id)
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .metadata(Some(metadata.clone()))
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

    page
}

fn published() -> Value {
    json!({ "published_locales": ["en"] })
}

#[test]
fn cards_render_as_1200_by_630_pngs() {
    let png = share_images::render(&sample_card("Signed image transforms and a disk cache for every site"))
        .expect("the test machine has fonts");
    if let Ok(path) = std::env::var("SHARE_CARD_OUT") {
        std::fs::write(path, &png).unwrap();
    }

    let image = image::load_from_memory(&png).unwrap().to_rgb8();
    assert_eq!(image.dimensions(), (1200, 630));
    assert_eq!(image.get_pixel(5, 5).0, [0x0f, 0x17, 0x2a]);
    assert_eq!(image.get_pixel(100, 76).0, [0xf5, 0x9e, 0x0b]);
    let lit = image
        .pixels()
        .filter(|pixel| pixel.0[0] > 200 && pixel.0[2] > 200)
        .count();
    assert!(lit > 5_000, "{lit}");
}

#[test]
fn long_titles_wrap_and_long_words_break() {
    let lines = share_images::wrap(
        "Wire Up builds and edits small business websites from one admin",
        64.0,
        "sans-serif",
        1056.0,
    );
    assert!(lines.len() >= 2, "{lines:?}");
    assert_eq!(
        lines.join(" "),
        "Wire Up builds and edits small business websites from one admin"
    );

    let word = "Supercalifragilisticexpialidocious".repeat(3);
    let broken = share_images::wrap(&word, 84.0, "sans-serif", 1056.0);
    assert!(broken.len() >= 2, "{broken:?}");
    assert_eq!(broken.concat(), word);

    assert!(share_images::wrap("", 84.0, "sans-serif", 1056.0).is_empty());
}

#[laravel::test]
async fn cards_follow_the_site_settings(_: Application) {
    settings::set(vec![
        ("theme".to_owned(), json!("custom")),
        (
            "colors".to_owned(),
            json!({ "body_bg": "#fafaf9", "body_text": "not a colour", "accent": "#b45309" }),
        ),
    ])
    .await
    .unwrap();
    let settings = SiteSettings::current().await.unwrap();

    let short = share_images::card("Fresh bread daily", &settings);
    assert_eq!(short.title_size, 84);
    assert_eq!(short.background, "#fafaf9");
    assert_eq!(short.foreground, "#18181b");
    assert_eq!(short.accent, "#b45309");
    assert_eq!(short.brand, settings.brand_name());

    let long = share_images::card(&"word ".repeat(40), &settings);
    assert_eq!(long.title_size, 64);
    assert_eq!(long.title.chars().count(), 112);
    assert!(long.title.ends_with("word..."));

    settings::set(vec![("heading_font".to_owned(), json!("custom"))])
        .await
        .unwrap();
    let plain = share_images::card("Fresh bread daily", &SiteSettings::current().await.unwrap());
    assert_eq!(plain.font, "system-ui, sans-serif");
}

#[laravel::test]
async fn missing_content_generates_no_images(_: Application) {
    assert_eq!(share_images::generate_all("page", unique_id()).await.unwrap(), 0);
    assert_eq!(share_images::generate_all("record", unique_id()).await.unwrap(), 0);
}

#[laravel::test]
async fn published_pages_get_a_share_image_served_without_cookies(app: Application) {
    let page = page("Opening hours", published()).await;
    let path = format!("/og/page/{}/en.png", page.id);
    assert!(share_images::generate(Crumbable::Page(&page), "en").await.unwrap());

    let url = share_images::url(Crumbable::Page(&page), "en").await.unwrap().unwrap();
    assert!(url.starts_with(&format!("{path}?v=")), "{url}");

    let response = app.get(&url).await;
    response
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("cache-control", "public, max-age=604800, s-maxage=604800")
        .assert_header_missing("set-cookie");

    app.get(format!("/og/page/{}/en.jpg", page.id)).await.assert_not_found();
    app.get(format!("/og/page/{}/e%20n.png", page.id))
        .await
        .assert_not_found();
    app.get(format!("/og/post/{}/en.png", page.id)).await.assert_not_found();
    app.get("/og/page/abc/en.png").await.assert_not_found();

    share_images::forget("page", page.id);
}

#[laravel::test]
async fn hidden_content_has_no_share_image(app: Application) {
    let mut draft = page("Draft", published()).await;
    update!(draft {
        status: ContentStatus::Draft
    })
    .await
    .unwrap();
    assert!(share_images::generate(Crumbable::Page(&draft), "en").await.unwrap());
    app.get(format!("/og/page/{}/en.png", draft.id))
        .await
        .assert_not_found();

    let members = page("Members", json!({ "published_locales": ["en"], "members_only": true })).await;
    app.get(format!("/og/page/{}/en.png", members.id))
        .await
        .assert_not_found();

    let record_type = RecordType::factory()
        .state(|record_type, _| record_type.has_detail_page(false))
        .create()
        .await
        .unwrap();
    let id = unique_id();
    let record = Record::factory()
        .for_(Record::record_type, &record_type)
        .state(move |record, _| {
            record
                .id(id)
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .metadata(Some(published()))
        })
        .create()
        .await
        .unwrap();
    record
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), "Sourdough".to_owned())]),
        )]))
        .await
        .unwrap();
    assert!(share_images::generate(Crumbable::Record(&record), "en").await.unwrap());
    app.get(format!("/og/record/{}/en.png", record.id))
        .await
        .assert_not_found();

    for (kind, id) in [("page", draft.id), ("page", members.id), ("record", record.id)] {
        share_images::forget(kind, id);
    }
}

#[laravel::test]
async fn a_new_title_replaces_the_old_image(_: Application) {
    let page = page("First title", published()).await;
    assert!(share_images::generate(Crumbable::Page(&page), "en").await.unwrap());
    let first = share_images::file(Crumbable::Page(&page), "en").await.unwrap().unwrap();

    page.update_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Second title".to_owned())]),
    )]))
    .await
    .unwrap();
    assert_eq!(
        share_images::file(Crumbable::Page(&page), "en").await.unwrap(),
        Some(first.clone())
    );

    assert!(share_images::generate(Crumbable::Page(&page), "en").await.unwrap());
    let second = share_images::file(Crumbable::Page(&page), "en").await.unwrap().unwrap();
    assert_ne!(first, second);
    assert!(!first.exists());

    let untitled = page_without_title().await;
    assert!(!share_images::generate(Crumbable::Page(&untitled), "en").await.unwrap());
    assert!(
        share_images::url(Crumbable::Page(&untitled), "en")
            .await
            .unwrap()
            .is_none()
    );

    share_images::forget("page", page.id);
}

async fn page_without_title() -> Page {
    let id = unique_id();

    Page::factory()
        .state(move |page, _| page.id(id).metadata(Some(published())))
        .create()
        .await
        .unwrap()
}

#[laravel::test]
async fn saving_published_content_queues_an_image_and_deleting_forgets_it(_: Application) {
    let queue = queue::fake();

    let page = page("Queued", published()).await;
    queue.assert_pushed_where::<GenerateShareImage>(|job| job.job().id == page.id && job.job().kind == "page");

    let unpublished = page_without_title_or_locales().await;
    queue.assert_not_pushed_where::<GenerateShareImage>(|job| job.job().id == unpublished.id);

    assert!(share_images::generate(Crumbable::Page(&page), "en").await.unwrap());
    let directory = share_images::directory("page", page.id);
    assert!(directory.exists());

    services::content_actions::delete(page).await.unwrap();
    assert!(!directory.exists());
}

async fn page_without_title_or_locales() -> Page {
    let id = unique_id();

    Page::factory()
        .state(move |page, _| page.id(id))
        .create()
        .await
        .unwrap()
}

#[laravel::test]
async fn the_generate_command_builds_images_for_published_content(app: Application) {
    let page = page("Command built", published()).await;
    share_images::forget("page", page.id);

    app.command("wireup:og:generate").await.assert_successful();
    let file = share_images::file(Crumbable::Page(&page), "en").await.unwrap().unwrap();
    std::fs::write(&file, b"stale").unwrap();

    app.command("wireup:og:generate").await.assert_successful();
    assert_eq!(std::fs::read(&file).unwrap(), b"stale");

    app.command("wireup:og:generate --force").await.assert_successful();
    assert_ne!(std::fs::read(&file).unwrap(), b"stale");

    share_images::forget("page", page.id);
}

#[laravel::test]
async fn pages_without_an_uploaded_image_share_the_generated_card(_: Application) {
    let page = page("About the bakery", published()).await;
    assert!(share_images::generate(Crumbable::Page(&page), "en").await.unwrap());

    let seo = app::services::seo::Seo::new("https://bakery.test").await.unwrap();
    let image = seo.og_image_url(Some(Crumbable::Page(&page))).await.unwrap().unwrap();
    assert!(image.contains(&format!("/og/page/{}/en.png?v=", page.id)), "{image}");
    assert!(image.starts_with("https://bakery.test/og/"), "{image}");

    share_images::forget("page", page.id);
}

#[laravel::test]
async fn one_address_gets_sixty_share_images_a_minute(app: Application) {
    app.freeze_time();
    let limit = laravel::rate_limit::Limit::per_minute(60);
    for _ in 0..60 {
        laravel::rate_limit::hit("og:10.0.9.1", limit).await.unwrap();
        laravel::rate_limit::hit("og:2001:db8:1:2::/64", limit).await.unwrap();
    }

    for ip in [[10, 0, 9, 1].into(), ipv6_neighbour(1)] {
        app.get("/og/page/1/en.png").with_ip(ip).await.assert_status(429);
    }
    app.get("/og/page/abc/en.png")
        .with_ip([10, 0, 9, 2])
        .await
        .assert_not_found();
}

#[laravel::test]
async fn the_generate_command_covers_records_and_counts_what_it_skips(app: Application) {
    let untitled_id = unique_id();
    Page::factory()
        .state(move |page, _| {
            page.id(untitled_id)
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .metadata(Some(published()))
        })
        .create()
        .await
        .unwrap();
    let record_type = RecordType::factory().create().await.unwrap();
    let untitled_record_id = unique_id();
    Record::factory()
        .for_(Record::record_type, &record_type)
        .state(move |record, _| {
            record
                .id(untitled_record_id)
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .metadata(Some(published()))
        })
        .create()
        .await
        .unwrap();
    let id = unique_id();
    let record = Record::factory()
        .for_(Record::record_type, &record_type)
        .state(move |record, _| {
            record
                .id(id)
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .metadata(Some(published()))
        })
        .create()
        .await
        .unwrap();
    record
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), "Command record".to_owned())]),
        )]))
        .await
        .unwrap();

    app.command("wireup:og:generate --force")
        .await
        .assert_successful()
        .assert_error_output_contains("Skipped 2 without a usable title");

    assert!(
        share_images::file(Crumbable::Record(&record), "en")
            .await
            .unwrap()
            .is_some()
    );
    share_images::forget("record", record.id);
}

#[laravel::test]
async fn the_job_makes_an_image_for_each_live_language_of_a_page_or_record(app: Application) {
    update!(app::models::Locale::query().filter(app::models::Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    let page = page("Opening hours", json!({ "published_locales": ["en", "fr"] })).await;
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("fr".to_owned(), "Horaires".to_owned())]),
    )]))
    .await
    .unwrap();
    let record_type = RecordType::factory()
        .state(|record_type, _| record_type.has_detail_page(true))
        .create()
        .await
        .unwrap();
    let id = unique_id();
    let record = Record::factory()
        .for_(Record::record_type, &record_type)
        .state(move |record, _| {
            record
                .id(id)
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .metadata(Some(published()))
        })
        .create()
        .await
        .unwrap();
    record
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), "Sourdough".to_owned())]),
        )]))
        .await
        .unwrap();
    let before = services::page_cache::version().await.unwrap();

    app.job(GenerateShareImage {
        kind: "page".to_owned(),
        id: page.id,
    })
    .await
    .assert_succeeded();
    app.job(GenerateShareImage {
        kind: "record".to_owned(),
        id: record.id,
    })
    .await
    .assert_succeeded();

    for locale in ["en", "fr"] {
        let file = share_images::file(Crumbable::Page(&page), locale).await.unwrap();
        assert!(file.is_some_and(|file| file.exists()), "{locale}");
    }
    let file = share_images::file(Crumbable::Record(&record), "en").await.unwrap();
    assert!(file.is_some_and(|file| file.exists()));
    assert!(services::page_cache::version().await.unwrap() > before);

    share_images::forget("page", page.id);
    share_images::forget("record", record.id);
}
