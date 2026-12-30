use std::collections::BTreeMap;

use app::models::behaviours::BlockInput;
use app::models::{
    Activity, Block, HasBlocks, HasSlugs, HasTranslations, Media, Mediable, Page, Record, Role, Setting, User,
};
use app::services::{image_service, media_store, media_usage};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn staff() -> User {
    let role = Role::preset("editor").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn media(kind: &str, name: &str) -> Media {
    let (kind, name) = (kind.to_owned(), name.to_owned());

    Media::factory()
        .state(move |media, _| {
            media
                .r#type(kind.clone())
                .source(format!("media/{name}"))
                .filename(name.clone())
                .alt_text(name.clone())
        })
        .create()
        .await
        .unwrap()
}

fn ids(response: &Value) -> Vec<i64> {
    response["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_i64().unwrap())
        .collect()
}

#[laravel::test]
async fn the_library_lists_filters_and_pages_media(app: Application) {
    let editor = staff().await;
    let photo = media("image", "beach.jpg").await;
    let clip = media("video", "beach-tour.mp4").await;
    let menu = media("document", "menu.pdf").await;

    let all = app.get("/admin/media").acting_as(&editor).await;
    all.assert_ok();
    assert_eq!(ids(&all.json()), vec![menu.id, clip.id, photo.id]);
    assert_eq!(all.json()["has_more"], json!(false));
    assert_eq!(all.json()["limits"], json!({ "image": 10240, "video": 307200 }));
    assert_eq!(all.json()["items"][0]["icon"], json!("document"));

    let search = app.get("/admin/media?search=beach").acting_as(&editor).await;
    assert_eq!(ids(&search.json()), vec![clip.id, photo.id]);

    let videos = app.get("/admin/media?type=video").acting_as(&editor).await;
    assert_eq!(ids(&videos.json()), vec![clip.id]);

    let accepted = app.get("/admin/media?types=image,document").acting_as(&editor).await;
    assert_eq!(ids(&accepted.json()), vec![menu.id, photo.id]);

    for index in 0..20 {
        media("image", &format!("extra-{index}.jpg")).await;
    }
    let first = app.get("/admin/media").acting_as(&editor).await;
    assert_eq!(ids(&first.json()).len(), 20);
    assert_eq!(first.json()["has_more"], json!(true));
    let rest = app.get("/admin/media?offset=20").acting_as(&editor).await;
    assert_eq!(ids(&rest.json()), vec![menu.id, clip.id, photo.id]);
    assert_eq!(rest.json()["has_more"], json!(false));
}

#[laravel::test]
async fn a_file_can_be_found_by_its_hash(app: Application) {
    let editor = staff().await;
    let mut photo = media("image", "logo.png").await;
    laravel::model::update!(photo {
        etag: Some("abc123".to_owned())
    })
    .await
    .unwrap();

    app.get("/admin/media/lookup?etag=abc123")
        .acting_as(&editor)
        .await
        .assert_json_path("media.id", photo.id);
    app.get("/admin/media/lookup?etag=missing")
        .acting_as(&editor)
        .await
        .assert_json_path("media", Value::Null);
}

#[laravel::test]
async fn names_and_access_can_be_changed(app: Application) {
    let public = storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    let editor = staff().await;
    let menu = media("document", "menu.pdf").await;
    public.put(&menu.source, "pdf").await.unwrap();

    let response = app
        .put(format!("/admin/media/{}", menu.id))
        .json(json!({ "alt_text": "  Dinner menu ", "private": true }))
        .acting_as(&editor)
        .await;

    response.assert_ok();
    assert_eq!(response.json()["media"]["alt_text"], json!("Dinner menu"));
    assert_eq!(response.json()["media"]["is_private"], json!(true));
    private.assert_exists(&menu.source).await;
    public.assert_missing(&menu.source).await;

    app.put(format!("/admin/media/{}", menu.id))
        .json(json!({ "alt_text": "x".repeat(256), "private": true }))
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("alt_text", "Use 255 characters or fewer.")]);
}

#[laravel::test]
async fn files_in_use_are_labelled_and_kept(app: Application) {
    let disk = storage::fake("public").unwrap();
    let editor = staff().await;
    let attached = media("image", "cover.jpg").await;
    let in_block = media("image", "block-photo.jpg").await;
    let in_settings = media("image", "site-logo.png").await;
    let unused = media("image", "spare.jpg").await;
    disk.put(&unused.source, "jpg").await.unwrap();

    let page = Page::factory().create().await.unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &page)
        .for_(Mediable::media, &attached)
        .create()
        .await
        .unwrap();
    Block::factory()
        .for_(Block::blockable, &page)
        .state(|block, _| {
            block
                .r#type("photo")
                .content(json!({ "image": { "source": "media/block-photo.jpg" } }))
        })
        .create()
        .await
        .unwrap();
    create!(Setting {
        key: "logo",
        value: json!("media/site-logo.png")
    })
    .await
    .unwrap();

    assert_eq!(media_usage::unused_ids().await.unwrap(), vec![unused.id]);
    let used = app.get("/admin/media?usage=used").acting_as(&editor).await;
    assert_eq!(ids(&used.json()), vec![in_settings.id, in_block.id, attached.id]);

    let usages = app
        .post("/admin/media/usages")
        .json(json!({ "ids": [attached.id, in_block.id, in_settings.id, unused.id] }))
        .acting_as(&editor)
        .await;
    let blocked = usages.json()["blocked"].clone();
    assert_eq!(blocked.as_array().unwrap().len(), 3);
    assert_eq!(blocked[0]["labels"], json!([format!("Page #{}", page.id)]));
    assert_eq!(blocked[1]["labels"], json!([format!("Page #{} — Photo", page.id)]));
    assert_eq!(blocked[2]["labels"], json!(["Site settings"]));

    let deleted = app
        .post("/admin/media/delete")
        .json(json!({ "ids": [attached.id, unused.id] }))
        .acting_as(&editor)
        .await;
    assert_eq!(deleted.json()["deleted"], json!([unused.id]));
    assert_eq!(deleted.json()["blocked"][0]["id"], json!(attached.id));
    assert!(Media::find(unused.id).await.unwrap().is_none());
    assert!(Media::find(attached.id).await.unwrap().is_some());
    disk.assert_missing(&unused.source).await;
    assert_eq!(
        Activity::query()
            .filter(Activity::event.eq("media.deleted"))
            .count()
            .await
            .unwrap(),
        1
    );
}

#[test]
fn file_names_are_found_like_the_php_pattern() {
    assert_eq!(
        media_usage::file_names_in(r#"{"src":"media\/a1_b-2.jpg","alt":"x.y","v":"one.jpg-1 two.tar.gz"}"#),
        vec!["a1_b-2.jpg", "one.jpg", "two.tar.gz"]
    );
}

#[laravel::test]
async fn files_download_alone_or_zipped(app: Application) {
    let disk = storage::fake("public").unwrap();
    let editor = staff().await;
    let first = media("document", "notes.txt").await;
    let second = Media::factory()
        .state(|media, _| {
            media
                .r#type("document")
                .source("media/other_notes.txt")
                .filename("notes.txt")
        })
        .create()
        .await
        .unwrap();
    disk.put(&first.source, "first").await.unwrap();
    disk.put(&second.source, "second").await.unwrap();

    app.get(format!("/admin/media/download?ids={}", first.id))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_download("notes.txt");

    let zip = app
        .get(format!("/admin/media/download?ids={},{}", first.id, second.id))
        .acting_as(&editor)
        .await;
    zip.assert_ok()
        .assert_header_contains("content-disposition", "media-")
        .assert_header_contains("content-type", "zip");
    assert!(zip.text().contains("notes.txt") && zip.text().contains("notes (2).txt"));

    app.get("/admin/media/download?ids=")
        .acting_as(&editor)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn galleries_backgrounds_and_titles_count_as_usage(_: Application) {
    let fresh = media("image", "fresh.jpg").await;
    let gallery_item = media("image", "gallery-item.jpg").await;
    let backdrop = media("image", "backdrop-photo.jpg").await;
    let record_backdrop = media("image", "record-backdrop.jpg").await;
    let cover = media("image", "cover.jpg").await;
    assert!(!media_usage::is_in_use(&fresh).await.unwrap());
    assert!(media_usage::labels(&fresh).await.unwrap().is_empty());

    let page = Page::factory()
        .state(|page, _| {
            page.metadata(Some(
                json!({ "layout": { "backgroundImage": { "source": "media/backdrop-photo.jpg" } } }),
            ))
        })
        .create()
        .await
        .unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Landing".to_owned())]),
    )]))
    .await
    .unwrap();
    Record::factory()
        .state(|record, _| {
            record.metadata(Some(
                json!({ "layout": { "backgroundImage": { "source": "media/record-backdrop.jpg" } } }),
            ))
        })
        .create()
        .await
        .unwrap();
    Block::factory()
        .for_(Block::blockable, &page)
        .state(move |block, _| {
            block
                .r#type("gallery")
                .content(json!({ "media": [{ "id": 1, "source": "media/gallery-item.jpg" }] }))
        })
        .create()
        .await
        .unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &page)
        .for_(Mediable::media, &cover)
        .create()
        .await
        .unwrap();

    assert!(media_usage::is_in_use(&gallery_item).await.unwrap());
    assert!(!media_usage::is_in_use(&fresh).await.unwrap());
    assert!(media_usage::is_in_use(&record_backdrop).await.unwrap());
    assert_eq!(
        media_usage::labels(&backdrop).await.unwrap(),
        vec!["Page: Landing — Background"]
    );
    assert_eq!(media_usage::labels(&cover).await.unwrap(), vec!["Page: Landing"]);
    assert_eq!(
        media_usage::labels(&gallery_item).await.unwrap(),
        vec!["Page: Landing — Gallery"]
    );
    assert_eq!(media_usage::unused_ids().await.unwrap(), vec![fresh.id]);
}

#[laravel::test]
async fn usage_labels_name_records_and_skip_removed_owners(_: Application) {
    let photo = media("image", "shared.jpg").await;
    let record = Record::factory()
        .state(|record, _| {
            record.metadata(Some(
                json!({ "layout": { "backgroundImage": { "source": "media/shared.jpg" } } }),
            ))
        })
        .create()
        .await
        .unwrap();
    let removed = Page::factory().create().await.unwrap();
    let gone = Record::factory().create().await.unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &gone)
        .for_(Mediable::media, &photo)
        .create()
        .await
        .unwrap();
    Record::query().filter(Record::id.eq(gone.id)).delete().await.unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &record)
        .for_(Mediable::media, &photo)
        .create()
        .await
        .unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &removed)
        .for_(Mediable::media, &photo)
        .create()
        .await
        .unwrap();
    let block = Block::factory()
        .for_(Block::blockable, &removed)
        .state(|block, _| {
            block
                .r#type("gallery")
                .content(json!({ "media": [{ "source": "media/shared.jpg" }] }))
        })
        .create()
        .await
        .unwrap();
    Page::query().filter(Page::id.eq(removed.id)).delete().await.unwrap();

    assert_eq!(
        media_usage::labels(&photo).await.unwrap(),
        vec![
            format!("Record #{}", record.id),
            format!("Block #{} — Gallery", block.id),
            format!("Record #{} — Background", record.id),
        ]
    );
    assert!(media_usage::unused_ids().await.unwrap().is_empty());
}

#[laravel::test]
async fn deleting_a_file_clears_its_cached_variants(app: Application) {
    let disk = storage::fake("public").unwrap();
    let source = format!("media/{}.svg", laravel::str::uuid());
    disk.put(&source, r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#)
        .await
        .unwrap();
    let file = Media::factory()
        .state({
            let source = source.clone();
            move |media, _| media.r#type("image").source(source.clone())
        })
        .create()
        .await
        .unwrap();
    let cache = image_service::source_cache_dir(&source);
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("variant.webp"), b"cached").unwrap();

    app.post("/admin/media/delete")
        .json(json!({ "ids": [file.id] }))
        .acting_as(&staff().await)
        .await
        .assert_ok();

    assert!(!cache.exists());
    disk.assert_missing(&source).await;
}

#[laravel::test]
async fn unused_files_can_be_listed_on_their_own(app: Application) {
    let editor = staff().await;
    let used = media("image", "used.jpg").await;
    let spare = media("image", "spare.jpg").await;
    let page = Page::factory().create().await.unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &page)
        .for_(Mediable::media, &used)
        .state(|item, _| item.role("cover").locale("en"))
        .create()
        .await
        .unwrap();

    let unused = app.get("/admin/media?usage=unused").acting_as(&editor).await;
    assert_eq!(ids(&unused.json()), vec![spare.id]);
    app.get("/admin/media/lookup?etag=")
        .acting_as(&editor)
        .await
        .assert_json_path("media", Value::Null);
}

#[laravel::test]
async fn missing_files_are_not_found_and_zips_skip_them(app: Application) {
    let disk = storage::fake("public").unwrap();
    let editor = staff().await;
    let gone = media("document", "gone.txt").await;
    let unnamed = Media::factory()
        .state(|media, _| media.r#type("document").source("media/README").filename(None::<String>))
        .create()
        .await
        .unwrap();
    let dotted = Media::factory()
        .state(|media, _| media.r#type("document").source("media/dotted").filename(".env"))
        .create()
        .await
        .unwrap();
    disk.put(&unnamed.source, "readme").await.unwrap();
    disk.put(&dotted.source, "example").await.unwrap();

    app.get(format!("/admin/media/download?ids={}", gone.id))
        .acting_as(&editor)
        .await
        .assert_not_found();
    app.get(format!("/admin/media/{}/file", gone.id))
        .acting_as(&editor)
        .await
        .assert_not_found();

    let zip = app
        .get(format!(
            "/admin/media/download?ids={},{},{}",
            gone.id, unnamed.id, dotted.id
        ))
        .acting_as(&editor)
        .await;
    zip.assert_ok();
    let text = zip.text();
    assert!(text.contains("README") && text.contains(".env"), "zip entries");
    assert!(!text.contains("gone.txt"));

    let inline = app
        .get(format!("/admin/media/{}/file", unnamed.id))
        .acting_as(&editor)
        .await;
    inline.assert_ok().assert_header("x-robots-tag", "noindex");
    assert!(
        !inline
            .header("content-disposition")
            .unwrap_or_default()
            .contains("attachment")
    );
}

#[laravel::test]
async fn a_changed_image_description_shows_on_the_site_right_away(app: Application) {
    let editor = staff().await;
    let photo = media("image", "beach.jpg").await;
    let page = Page::factory().published().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Beach".to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "gallery".to_owned(),
        content: json!({ "media": [{ "source": photo.source }], "lightbox": true })
            .as_object()
            .cloned()
            .unwrap(),
    }])
    .await
    .unwrap();
    assert!(app.get("/beach").await.text().contains(r#"alt="beach.jpg""#));
    app.get("/beach").await.assert_header("x-page-cache", "hit");

    let describe = async |text: &str| {
        app.put(format!("/admin/media/{}", photo.id))
            .json(json!({ "alt_text": text, "private": false }))
            .acting_as(&editor)
            .await
    };
    describe("Two chairs on a beach").await.assert_ok();
    let html = app.get("/beach").await.text();
    assert!(html.contains(r#"alt="Two chairs on a beach""#));
    assert!(!html.contains(r#"aria-label="Open image""#));

    describe("").await.assert_ok();
    let html = app.get("/beach").await.text();
    assert!(html.contains(r#"alt="""#) && !html.contains("Two chairs on a beach"));
    assert!(html.contains(r#"aria-label="Open image""#));

    describe(&"x".repeat(256))
        .await
        .assert_invalid_messages(&[("alt_text", "Use 255 characters or fewer.")]);
}

#[laravel::test]
async fn a_media_change_keeps_what_it_is_not_given(_app: Application) {
    let media = Media::factory()
        .state(|media, _| media.alt_text(Some("A red door".to_owned())))
        .create()
        .await
        .unwrap();

    let media = media_store::change(media, None, Some(false)).await.unwrap();
    assert_eq!(media.alt_text.as_deref(), Some("A red door"));

    let media = media_store::change(media, Some(" A blue door "), None).await.unwrap();
    assert_eq!(media.alt_text.as_deref(), Some("A blue door"));
    assert!(!media.is_private);

    let id = media.id;
    assert!(media_store::change(media, Some(&"a".repeat(256)), None).await.is_err());
    let media = Media::find(id).await.unwrap().unwrap();
    assert_eq!(media.alt_text.as_deref(), Some("A blue door"));
}
