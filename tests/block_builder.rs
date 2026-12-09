use std::collections::BTreeMap;

use app::models::behaviours::BlockInput;
use app::models::{Block, HasBlocks, HasTranslations, Page, Record, RecordType, Role, User};
use app::services::block_editor::replace_recursive;
use app::services::{content_editor, settings};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn block(r#type: &str, content: Value) -> BlockInput {
    BlockInput {
        id: None,
        r#type: r#type.to_owned(),
        content: content.as_object().cloned().unwrap_or_else(Map::new),
    }
}

async fn page_with(title: &str, blocks: &[BlockInput]) -> Page {
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )]))
    .await
    .unwrap();
    page.update_blocks(blocks).await.unwrap();

    page
}

async fn form(page: &Page, blocks: Value) -> Value {
    json!({
        "version": content_editor::version(page).await.unwrap(),
        "title": { "en": page.translation("title").await.unwrap() },
        "slugs": { "en": "" },
        "status": "draft",
        "published_locales": [],
        "blocks": blocks,
    })
}

#[test]
fn defaults_merge_like_php_array_replace_recursive() {
    let merged = replace_recursive(
        &json!({ "heading": [], "items": [{ "id": "a", "value": [] }, { "id": "b" }], "size": "medium" }),
        &json!({ "heading": { "en": "Hi" }, "items": [{ "value": { "en": "10" } }], "size": null }),
    );

    assert_eq!(
        merged,
        json!({
            "heading": { "en": "Hi" },
            "items": [{ "id": "a", "value": { "en": "10" } }, { "id": "b" }],
            "size": null,
        })
    );
}

#[laravel::test]
async fn the_editor_loads_blocks_with_their_defaults(app: Application) {
    let editor = user_with("editor").await;
    let page = page_with(
        "About",
        &[block(
            "stats",
            json!({ "heading": { "en": "Numbers" }, "items": [{ "value": { "en": "10" } }] }),
        )],
    )
    .await;

    let response = app
        .get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await;
    let inertia = response.assert_inertia();
    inertia
        .has_count("blocks", 1)
        .has_count("block_types", 27)
        .equals("blocks.0.type", "stats")
        .equals("blocks.0.content.heading.en", "Numbers")
        .equals("blocks.0.content.columns", 4)
        .equals("blocks.0.content.items.0.value.en", "10")
        .equals("blocks.0.content.items.0.label", json!([]));

    let id = inertia.prop("blocks.0.content.items.0.id").and_then(Value::as_str);
    assert!(id.is_some_and(|id| !id.is_empty()));
}

#[laravel::test]
async fn saving_orders_creates_and_removes_blocks_with_unique_anchors(app: Application) {
    let editor = user_with("editor").await;
    let page = page_with("About", &[block("hero", json!({})), block("rich-text", json!({}))]).await;
    let other = page_with("Contact", &[block("spacer", json!({ "size": "large" }))]).await;
    let ids: Vec<i64> = page
        .block_entries()
        .await
        .unwrap()
        .iter()
        .map(|block| block.id)
        .collect();
    let foreign = other.block_entries().await.unwrap()[0].id;

    app.put(format!("/admin/pages/{}", page.id))
        .json(
            form(
                &page,
                json!([
                    { "id": ids[1], "type": "rich-text", "content": { "anchor": "Our Intro" } },
                    { "id": null, "type": "rich-text", "content": { "anchor": "our intro" } },
                    { "id": foreign, "type": "spacer", "content": { "size": "small" } },
                ]),
            )
            .await,
        )
        .from(&format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    let saved = page.block_entries().await.unwrap();
    assert_eq!(saved.len(), 3);
    assert_eq!(saved[0].id, ids[1]);
    assert_eq!(saved[0].content["anchor"], "our-intro");
    assert_eq!(saved[1].content["anchor"], "our-intro-2");
    assert_eq!(
        (saved[2].r#type.as_str(), saved[2].content["size"].as_str()),
        ("spacer", Some("small"))
    );
    assert_ne!(saved[2].id, foreign);
    assert!(Block::find(ids[0]).await.unwrap().is_none());
    assert_eq!(other.block_entries().await.unwrap()[0].content["size"], "large");
}

#[laravel::test]
async fn saving_rejects_unknown_block_types(app: Application) {
    let editor = user_with("editor").await;
    let page = page_with("About", &[block("hero", json!({}))]).await;

    app.put(format!("/admin/pages/{}", page.id))
        .json(form(&page, json!([{ "id": null, "type": "marquee", "content": {} }])).await)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("blocks.0.type", "Choose a block type from the list.")]);

    assert_eq!(page.block_entries().await.unwrap().len(), 1);
}

#[laravel::test]
async fn blocks_can_be_copied_from_pages_and_records_staff_can_view(app: Application) {
    let editor = user_with("editor").await;
    let current = page_with("About", &[block("hero", json!({}))]).await;
    let source = page_with(
        "Welcome",
        &[block(
            "rich-text",
            json!({ "heading": { "en": "<p>Hello <b>there</b></p>" }, "body": { "en": "<p>Body</p>" } }),
        )],
    )
    .await;
    page_with("Empty", &[]).await;
    let internal = RecordType::factory()
        .state(|record_type, _| record_type.key("notes".to_owned()).admin_only(true))
        .create()
        .await
        .unwrap();
    let note = create!(Record::factory() { record_type_id: internal.id })
        .await
        .unwrap();
    note.update_blocks(&[block("rich-text", json!({}))]).await.unwrap();

    app.get(format!(
        "/admin/block-sources?exclude_type=page&exclude_id={}",
        current.id
    ))
    .acting_as(&editor)
    .await
    .assert_ok()
    .assert_json_path(
        "groups",
        json!([{
            "heading": "Pages",
            "items": [{ "type": "page", "id": source.id, "title": "Welcome", "blocks": 1 }],
        }]),
    );

    app.get(format!("/admin/block-sources/page/{}", source.id))
        .acting_as(&editor)
        .await
        .assert_json_path("blocks.0.label", "Rich Text")
        .assert_json_path("blocks.0.summary", "Hello there");

    let block_id = source.block_entries().await.unwrap()[0].id;
    app.get(format!("/admin/blocks/{block_id}"))
        .acting_as(&editor)
        .await
        .assert_json_path("type", "rich-text")
        .assert_json_path("content.body.en", "<p>Body</p>")
        .assert_json_path("content.width", "normal");

    let note_block = note.block_entries().await.unwrap()[0].id;
    app.get(format!("/admin/block-sources/record/{}", note.id))
        .acting_as(&editor)
        .await
        .assert_status(404);
    app.get(format!("/admin/blocks/{note_block}"))
        .acting_as(&editor)
        .await
        .assert_status(404);
}

#[laravel::test]
async fn the_editor_sends_the_options_block_forms_choose_from(app: Application) {
    let editor = user_with("editor").await;
    let page = page_with("About", &[]).await;
    let contact = page_with("Contact", &[]).await;
    let events = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("events".to_owned())
                .name("Events".to_owned())
                .fields(Some(json!([
                    { "key": "heading", "type": "text", "label": { "en": "Heading" } },
                    { "key": "overview", "type": "rich-text", "label": { "en": "Overview" } },
                    { "key": "location", "type": "text", "label": { "en": "Location" } },
                    { "key": "photo", "type": "photo", "label": { "en": "Photo" } },
                ])))
        })
        .create()
        .await
        .unwrap();
    let services = RecordType::factory()
        .state(|record_type, _| record_type.key("services".to_owned()).bookable(true))
        .create()
        .await
        .unwrap();
    let massage = create!(Record::factory() { record_type_id: services.id })
        .await
        .unwrap();
    massage
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), "Massage".to_owned())]),
        )]))
        .await
        .unwrap();
    create!(Record::factory() { record_type_id: events.id }).await.unwrap();

    let response = app
        .get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await;
    let inertia = response.assert_inertia();
    inertia
        .equals(
            "block_options.pages",
            json!([
                { "value": page.id.to_string(), "label": "About" },
                { "value": contact.id.to_string(), "label": "Contact" },
                { "value": "auth:login", "label": "Login" },
            ]),
        )
        .equals(
            "block_options.services",
            json!([{ "id": massage.id, "title": "Massage" }]),
        )
        .equals("block_options.newsletter_connected", false)
        .equals("block_options.bookings_ready", false);

    let types = inertia.prop("block_options.record_types").cloned().unwrap_or_default();
    let listed = types
        .as_array()
        .into_iter()
        .flatten()
        .find(|record_type| record_type["id"] == events.id)
        .cloned();
    assert_eq!(
        listed.map(|record_type| record_type["fields"].clone()),
        Some(json!([{ "key": "location", "label": "Location" }]))
    );

    settings::set(vec![
        ("newsletter_provider".to_owned(), json!("kit")),
        ("newsletter_api_key".to_owned(), json!("key")),
        ("booking_timezone".to_owned(), json!("America/Toronto")),
        ("allow_registration".to_owned(), json!(true)),
    ])
    .await
    .unwrap();

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("block_options.newsletter_connected", true)
        .equals("block_options.bookings_ready", true)
        .equals(
            "block_options.pages.3",
            json!({ "value": "auth:register", "label": "Register" }),
        );
}
