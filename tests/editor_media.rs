use std::collections::BTreeMap;

use app::models::behaviours::{HasMedia, HasSlugs, HasTranslations};
use app::models::{ContentStatus, Media, Page, Record, RecordType, Role, User};
use app::services::content_editor;
use app::services::editor_media::{self, MediaRole};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

async fn editor() -> User {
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
                .width(Some(1600))
                .height(Some(900))
        })
        .create()
        .await
        .unwrap()
}

async fn titled_page(title: &str) -> Page {
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();

    page
}

async fn record_type(admin_only: bool) -> RecordType {
    RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .key("people".to_owned())
                .slug_prefix("people".to_owned())
                .name("People".to_owned())
                .admin_only(admin_only)
                .has_detail_page(!admin_only)
                .fields(Some(json!([
                    { "key": "portrait", "type": "photo", "required": true, "label": { "en": "Portrait" } },
                    { "key": "album", "type": "media-gallery", "label": { "en": "Album" } },
                    { "key": "resume", "type": "document", "label": { "en": "Resume" } },
                ])))
        })
        .create()
        .await
        .unwrap()
}

async fn record(record_type: &RecordType) -> Record {
    let record = Record::factory()
        .for_(Record::record_type, record_type)
        .state(|record, _| {
            record
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .data(Some(json!({})))
        })
        .create()
        .await
        .unwrap();
    record
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), "Ada".to_owned())]),
        )]))
        .await
        .unwrap();
    record.set_slugs().await.unwrap();

    record
}

async fn page_form(page: &Page, media: Value, background: Value) -> Value {
    json!({
        "version": content_editor::version(page).await.unwrap(),
        "title": { "en": page.translation("title").await.unwrap() },
        "description": { "en": "" },
        "slugs": { "en": page.slug().await.unwrap() },
        "status": "draft",
        "published_locales": ["en"],
        "categories": [],
        "layout": {
            "hideHeader": false,
            "hideFooter": false,
            "backgroundColor": null,
            "backgroundImage": background,
            "backgroundFixed": false,
            "customCss": "",
            "structuredData": "",
            "sidebar": { "menus": [] },
        },
        "media": media,
    })
}

async fn record_form(record: &Record, media: Value) -> Value {
    json!({
        "version": content_editor::version(record).await.unwrap(),
        "title": { "en": "Ada" },
        "description": { "en": "" },
        "slugs": { "en": record.slug().await.unwrap() },
        "status": "published",
        "published_locales": ["en"],
        "categories": [],
        "data": {},
        "stock": "",
        "loaded_stock": null,
        "media": media,
    })
}

fn attached(rows: &[app::models::Mediable], role: &str) -> Vec<(i64, Option<Value>, Option<Value>)> {
    rows.iter()
        .filter(|row| row.role.as_deref() == Some(role))
        .map(|row| (row.media_id, row.crop.clone(), row.metadata.clone()))
        .collect()
}

#[laravel::test]
async fn pages_save_their_open_graph_image_and_background(app: Application) {
    let editor = editor().await;
    let page = titled_page("About").await;
    let cover = media("image", "cover.jpg").await;
    let wall = media("image", "wall.jpg").await;
    let crop = json!({ "desktop": { "crop_w": 1200, "crop_h": 700, "crop_x": 10, "crop_y": 20, "w": 1200, "h": 700, "q": 80, "fm": "jpg", "junk": 1 } });

    let form = page_form(
        &page,
        json!({ "og_image": { "en": [{ "id": cover.id, "crop": crop }] } }),
        json!({ "id": wall.id, "crop": { "default": { "crop_w": 800, "crop_h": 600, "crop_x": 0, "crop_y": 0 } } }),
    )
    .await;
    app.put(format!("/admin/pages/{}", page.id))
        .json(form)
        .acting_as(&editor)
        .await
        .assert_redirect();

    let rows = page.mediable_rows().await.unwrap();
    assert_eq!(
        attached(&rows, "og_image"),
        vec![(
            cover.id,
            Some(
                json!({ "desktop": { "crop_w": 1200, "crop_h": 700, "crop_x": 10, "crop_y": 20, "w": 1200, "h": 700, "q": 80, "fm": "jpg" } })
            ),
            None,
        )]
    );

    let page = Page::find(page.id).await.unwrap().unwrap();
    let background = &page.metadata.as_ref().unwrap()["layout"]["backgroundImage"];
    assert_eq!(background["id"], json!(wall.id));
    assert_eq!(background["source"], json!("media/wall.jpg"));
    assert_eq!(background["crop"]["default"]["crop_w"], json!(800));

    let response = app
        .get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await;
    response
        .assert_inertia()
        .equals("form.media.og_image.en.0.id", cover.id)
        .equals("form.media.og_image.en.0.crop.desktop.crop_x", 10)
        .equals("form.layout.backgroundImage.id", wall.id)
        .equals("form.layout.backgroundImage.crop.default.crop_h", 600);

    let cleared = page_form(&page, json!({ "og_image": { "en": [] } }), Value::Null).await;
    app.put(format!("/admin/pages/{}", page.id))
        .json(cleared)
        .acting_as(&editor)
        .await
        .assert_redirect();

    assert!(page.mediable_rows().await.unwrap().is_empty());
    let page = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(
        page.metadata.as_ref().unwrap()["layout"]["backgroundImage"],
        Value::Null
    );
}

#[laravel::test]
async fn attaching_media_changes_the_editor_version(_app: Application) {
    let page = titled_page("About").await;
    let cover = media("image", "cover.jpg").await;
    let before = content_editor::version(&page).await.unwrap();

    page.sync_media_for_role(
        "og_image",
        "en",
        &[serde_json::from_value(json!({ "id": cover.id })).unwrap()],
    )
    .await
    .unwrap();

    assert_ne!(content_editor::version(&page).await.unwrap(), before);
}

#[laravel::test]
async fn pages_reject_media_of_the_wrong_kind_or_missing(app: Application) {
    let editor = editor().await;
    let page = titled_page("About").await;
    let clip = media("video", "clip.mp4").await;

    let wrong = page_form(&page, json!({ "og_image": { "en": [{ "id": clip.id }] } }), Value::Null).await;
    app.put(format!("/admin/pages/{}", page.id))
        .json(wrong)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("media.og_image.en", "Choose a file of the right type.")]);

    let missing = page_form(&page, json!({ "og_image": { "en": [{ "id": 999_999 }] } }), Value::Null).await;
    app.put(format!("/admin/pages/{}", page.id))
        .json(missing)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[(
            "media.og_image.en",
            "One of these files no longer exists. Choose it again.",
        )]);

    assert!(page.mediable_rows().await.unwrap().is_empty());
}

#[laravel::test]
async fn records_save_media_fields_in_order_with_captions(app: Application) {
    let people = record_type(false).await;
    let editor = editor().await;
    let ada = record(&people).await;
    let portrait = media("image", "ada.jpg").await;
    let first = media("image", "one.jpg").await;
    let second = media("video", "two.mp4").await;
    let third = media("image", "three.jpg").await;
    let long_caption = "x".repeat(501);

    let too_long = record_form(
        &ada,
        json!({
            "portrait": { "en": [{ "id": portrait.id }] },
            "album": { "en": [{ "id": first.id, "metadata": { "caption": long_caption } }] },
        }),
    )
    .await;
    app.put(format!("/admin/records/people/{}", ada.id))
        .json(too_long)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("media.album.en", "Captions must be 500 characters or fewer.")]);

    let form = record_form(
        &ada,
        json!({
            "portrait": { "en": [{ "id": portrait.id }, { "id": first.id }] },
            "album": { "en": [
                { "id": third.id, "metadata": { "caption": "  Sunset  ", "other": "x" } },
                { "metadata": { "caption": "Upload still in progress" } },
                { "id": null },
                { "id": second.id },
                { "id": first.id, "metadata": { "caption": "" } },
            ] },
        }),
    )
    .await;
    app.put(format!("/admin/records/people/{}", ada.id))
        .json(form)
        .acting_as(&editor)
        .await
        .assert_redirect();

    let rows = ada.mediable_rows().await.unwrap();
    assert_eq!(attached(&rows, "portrait"), vec![(portrait.id, None, None)]);
    assert_eq!(
        attached(&rows, "album"),
        vec![
            (third.id, None, Some(json!({ "caption": "Sunset" }))),
            (second.id, None, None),
            (first.id, None, None),
        ]
    );

    let response = app
        .get(format!("/admin/records/people/{}/edit", ada.id))
        .acting_as(&editor)
        .await;
    response
        .assert_inertia()
        .equals("form.media.album.en.0.metadata.caption", "Sunset")
        .equals("form.media.portrait.en.0.id", portrait.id);
}

#[laravel::test]
async fn required_media_fields_need_an_item(app: Application) {
    let people = record_type(false).await;
    let editor = editor().await;
    let ada = record(&people).await;

    let form = record_form(&ada, json!({ "portrait": { "en": [] } })).await;
    app.put(format!("/admin/records/people/{}", ada.id))
        .json(form)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("media.portrait.en", "Add at least one item.")]);
}

#[laravel::test]
async fn admin_only_types_keep_attached_documents_private(app: Application) {
    let staff_files = record_type(true).await;
    let editor = editor().await;
    let ada = record(&staff_files).await;
    let portrait = media("image", "ada.jpg").await;
    let resume = media("document", "resume.pdf").await;

    let form = record_form(
        &ada,
        json!({
            "portrait": { "en": [{ "id": portrait.id }] },
            "resume": { "en": [{ "id": resume.id }] },
            "og_image": { "en": [{ "id": portrait.id }] },
        }),
    )
    .await;
    app.put(format!("/admin/records/people/{}", ada.id))
        .json(form)
        .acting_as(&editor)
        .await
        .assert_redirect();

    let rows = ada.mediable_rows().await.unwrap();
    assert!(attached(&rows, "og_image").is_empty());
    assert!(Media::find(resume.id).await.unwrap().unwrap().is_private);
    assert!(!Media::find(portrait.id).await.unwrap().unwrap().is_private);
}

#[laravel::test]
async fn only_public_images_get_a_medium_crop_source(_app: Application) {
    let photo = media("image", "photo.jpg").await;
    let clip = media("video", "clip.mp4").await;
    let private = Media {
        is_private: true,
        ..photo.clone()
    };

    let crop_url = app::services::media_store::media_json(&photo)["crop_url"].clone();
    assert_eq!(
        crop_url,
        json!(app::services::image_service::url("w=1200", &photo.source))
    );
    assert_eq!(app::services::media_store::media_json(&clip)["crop_url"], Value::Null);
    assert_eq!(
        app::services::media_store::media_json(&private)["crop_url"],
        Value::Null
    );
}

fn role(name: &str, multiple: bool, required: &[&str]) -> MediaRole {
    MediaRole {
        role: name.to_owned(),
        kinds: &["image"],
        multiple,
        locales: vec!["en".to_owned(), "fr".to_owned(), "de".to_owned()],
        required_locales: required.iter().map(|locale| (*locale).to_owned()).collect(),
    }
}

#[laravel::test]
async fn media_input_in_other_shapes_is_read_or_refused(_app: Application) {
    let photo = media("image", "photo.jpg").await;
    let mut errors = InvalidInput::new();

    let checked = editor_media::check_media(
        &mut errors,
        Some(&json!({
            "gallery": {
                "en": "not a list",
                "fr": { "id": photo.id, "crop": "square", "metadata": ["caption"] },
            },
            "cover": { "en": null },
            "hero": { "en": [{ "id": photo.id, "metadata": { "alt": "a".repeat(256) } }] },
        })),
        &[
            role("gallery", true, &["en", "fr"]),
            role("cover", false, &["en"]),
            role("hero", false, &[]),
        ],
    )
    .await;

    assert_eq!(
        errors,
        InvalidInput::new()
            .with("media.gallery.en", "Choose the files again.")
            .with("media.cover.en", "Add at least one item.")
            .with("media.hero.en", "Alt text must be 255 characters or fewer.")
    );
    let gallery = &checked["gallery"];
    assert_eq!(gallery.keys().collect::<Vec<_>>(), ["fr"]);
    assert_eq!(
        (
            gallery["fr"][0].id,
            gallery["fr"][0].crop.clone(),
            gallery["fr"][0].metadata.clone()
        ),
        (photo.id, None, None)
    );
    assert!(checked["cover"]["en"].is_empty());
}

#[laravel::test]
async fn backgrounds_are_found_by_id_or_source(_app: Application) {
    let photo = media("image", "wall.jpg").await;

    assert_eq!(
        editor_media::stored_background(&json!({ "source": "media/wall.jpg" }))
            .await
            .unwrap(),
        Value::Null
    );
    assert_eq!(
        editor_media::editor_background(Some(&json!({ "source": "media/wall.jpg" })))
            .await
            .unwrap()["id"],
        photo.id
    );
    assert_eq!(
        editor_media::editor_background(Some(&json!({ "crop": {} })))
            .await
            .unwrap(),
        Value::Null
    );
    let clip = media("video", "clip.mp4").await;
    assert_eq!(
        editor_media::stored_background(&json!({ "id": clip.id }))
            .await
            .unwrap(),
        Value::Null
    );
}

#[laravel::test]
async fn a_page_save_without_a_media_section_keeps_the_share_image(app: Application) {
    let editor = editor().await;
    let page = titled_page("About").await;
    let cover = media("image", "cover.jpg").await;
    app.put(format!("/admin/pages/{}", page.id))
        .json(
            page_form(
                &page,
                json!({ "og_image": { "en": [{ "id": cover.id }] } }),
                Value::Null,
            )
            .await,
        )
        .acting_as(&editor)
        .await
        .assert_redirect();

    let page = Page::find(page.id).await.unwrap().unwrap();
    let mut form = page_form(&page, Value::Null, Value::Null).await;
    form.as_object_mut().unwrap().remove("media");
    form["status"] = json!("published");
    app.put(format!("/admin/pages/{}", page.id))
        .json(form)
        .acting_as(&editor)
        .await
        .assert_redirect();

    let rows = page.mediable_rows().await.unwrap();
    assert_eq!(attached(&rows, "og_image").len(), 1);
    assert_eq!(attached(&rows, "og_image")[0].0, cover.id);
}
