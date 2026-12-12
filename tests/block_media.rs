use std::collections::BTreeMap;

use app::models::behaviours::BlockInput;
use app::models::{HasBlocks, HasTranslations, Media, Page, Role, User};
use app::services::content_editor;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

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
                .alt_text(name.clone())
                .width(Some(1600))
                .height(Some(900))
        })
        .create()
        .await
        .unwrap()
}

async fn page_with(blocks: &[(&str, Value)]) -> Page {
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "About".to_owned())]),
    )]))
    .await
    .unwrap();
    let blocks: Vec<BlockInput> = blocks
        .iter()
        .map(|(kind, content)| BlockInput {
            id: None,
            r#type: (*kind).to_owned(),
            content: content.as_object().cloned().unwrap_or_else(Map::new),
        })
        .collect();
    page.update_blocks(&blocks).await.unwrap();

    page
}

async fn form(page: &Page, blocks: Value) -> Value {
    json!({
        "version": content_editor::version(page).await.unwrap(),
        "title": { "en": "About" },
        "slugs": { "en": "" },
        "status": "draft",
        "published_locales": [],
        "blocks": blocks,
    })
}

async fn stored(page: &Page) -> Vec<Value> {
    page.block_entries()
        .await
        .unwrap()
        .into_iter()
        .map(|block| block.content)
        .collect()
}

#[laravel::test]
async fn saving_blocks_stores_media_from_the_library(app: Application) {
    let editor = editor().await;
    let page = page_with(&[]).await;
    let beach = media("image", "beach.jpg").await;
    let clip = media("video", "clip.mp4").await;
    let menu = media("document", "menu.pdf").await;
    let ada = media("image", "ada.jpg").await;

    let blocks = json!([
        {
            "type": "photo",
            "content": {
                "image": {
                    "id": beach.id,
                    "source": "../../.env",
                    "url": "https://evil.test/x.jpg",
                    "crop": { "desktop": { "crop_w": 800, "crop_h": 600, "crop_x": 5, "crop_y": 6, "fm": "gif" } },
                },
            },
        },
        {
            "type": "gallery",
            "content": {
                "media": [
                    { "id": clip.id, "metadata": { "caption": " Waves " } },
                    { "id": menu.id },
                    { "id": beach.id },
                    { "id": 999_999 },
                ],
            },
        },
        {
            "type": "team",
            "content": { "items": [{ "id": "a", "photo": { "id": ada.id } }, { "id": "b", "photo": { "id": clip.id } }] },
        },
        {
            "type": "hero",
            "content": { "background": { "type": "image", "image": [{ "id": beach.id }], "video": { "id": beach.id } } },
        },
    ]);
    app.put(format!("/admin/pages/{}", page.id))
        .json(form(&page, blocks).await)
        .acting_as(&editor)
        .await
        .assert_redirect();

    let contents = stored(&page).await;
    assert_eq!(
        contents[0]["image"],
        json!({
            "id": beach.id,
            "type": "image",
            "source": "media/beach.jpg",
            "filename": "beach.jpg",
            "alt_text": "beach.jpg",
            "mime_type": beach.mime_type,
            "size": beach.size,
            "width": 1600,
            "height": 900,
            "duration": beach.duration,
            "crop": { "desktop": { "crop_w": 800, "crop_h": 600, "crop_x": 5, "crop_y": 6 } },
            "metadata": {},
        })
    );

    let gallery: Vec<(i64, Value)> = contents[1]["media"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["id"].as_i64().unwrap(), item["metadata"].clone()))
        .collect();
    assert_eq!(
        gallery,
        vec![(clip.id, json!({ "caption": "Waves" })), (beach.id, json!({}))]
    );

    assert_eq!(contents[2]["items"][0]["photo"]["source"], json!("media/ada.jpg"));
    assert_eq!(contents[2]["items"][1]["photo"], Value::Null);

    assert_eq!(contents[3]["background"]["image"]["id"], json!(beach.id));
    assert_eq!(contents[3]["background"]["video"], Value::Null);
}

#[laravel::test]
async fn the_editor_resolves_stored_block_media(app: Application) {
    let editor = editor().await;
    let beach = media("image", "beach.jpg").await;
    let page = page_with(&[
        (
            "photo",
            json!({ "image": { "source": "media/beach.jpg", "crop": { "desktop": { "crop_w": 400, "crop_h": 300, "crop_x": 0, "crop_y": 0 } } } }),
        ),
        ("audio", json!({ "audio": { "id": 999_999, "source": "media/gone.mp3" } })),
    ])
    .await;

    let response = app
        .get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await;
    response
        .assert_inertia()
        .equals("blocks.0.content.image.id", beach.id)
        .equals("blocks.0.content.image.source", "media/beach.jpg")
        .equals("blocks.0.content.image.crop.desktop.crop_w", 400)
        .equals("blocks.0.content.image.icon", "photo")
        .equals("blocks.1.content.audio", Value::Null);
}

#[laravel::test]
async fn preview_drafts_store_block_media_like_a_save(_app: Application) {
    let beach = media("image", "beach.jpg").await;

    let rows = app::services::previews::draft_blocks(&[json!({
        "type": "photo",
        "content": { "image": { "id": beach.id, "source": "../../.env" } },
    })])
    .await
    .unwrap();

    let image = &rows[0].content.as_ref().unwrap()["image"];
    assert_eq!(image["source"], json!("media/beach.jpg"));
    assert_eq!(image["id"], json!(beach.id));
}

#[laravel::test]
async fn every_media_slot_keeps_only_library_items_of_its_kind(_app: Application) {
    let beach = media("image", "beach.jpg").await;
    let clip = media("video", "clip.mp4").await;
    let menu = media("document", "menu.pdf").await;
    let ada = media("image", "ada.jpg").await;

    let rows = app::services::previews::draft_blocks(&[
        json!({ "type": "video", "content": { "video": { "id": clip.id }, "poster": { "id": beach.id } } }),
        json!({ "type": "downloads", "content": { "files": [{ "id": menu.id }, { "source": "" }, { "note": "x" }] } }),
        json!({ "type": "testimonials", "content": { "items": [{ "avatar": { "id": ada.id } }] } }),
        json!({ "type": "sponsors", "content": { "items": [{ "logo": { "source": "media/beach.jpg" } }] } }),
        json!({ "type": "feature-cards", "content": { "items": [{ "image": "media/beach.jpg" }] } }),
        json!({ "type": "hero", "content": {} }),
        json!({ "type": "text", "content": "not an object" }),
        json!({ "content": {} }),
    ])
    .await
    .unwrap();
    let content = |index: usize| rows[index].content.clone().unwrap();

    assert_eq!(content(0)["video"]["id"], json!(clip.id));
    assert_eq!(content(0)["poster"]["id"], json!(beach.id));
    let files: Vec<i64> = content(1)["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|file| file["id"].as_i64())
        .collect();
    assert_eq!(files, vec![menu.id]);
    assert_eq!(content(2)["items"][0]["avatar"]["source"], json!("media/ada.jpg"));
    assert_eq!(content(3)["items"][0]["logo"]["id"], json!(beach.id));
    assert_eq!(content(4)["items"][0]["image"], Value::Null);
    assert!(content(5).get("background").is_none());
    assert_eq!(content(6), json!({}));
    assert_eq!(rows.len(), 7);
}
