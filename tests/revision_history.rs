use std::collections::BTreeMap;

use app::models::behaviours::{BlockInput, HasBlocks, HasRevisions};
use app::models::{
    Category, ContentStatus, HasSlugs, HasTranslations, Locale, Media, Page, Record, RecordType, Revision, Role, User,
};
use app::services::content_editor;
use laravel::db::Json;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Map, Value, json};

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn titled(title: &str) -> Page {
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

async fn revision_of(page: &Page, source: &str, user: Option<&User>, hours_ago: i64, content: Value) -> Revision {
    let (source, user_id) = (source.to_owned(), user.map(|user| user.id));

    Revision::factory()
        .for_(Revision::revisionable, page)
        .state(move |revision, _| {
            revision
                .source(source.clone())
                .user_id(user_id)
                .content(content.clone())
                .created_at(Some(laravel::now() - hours_ago.hours()))
        })
        .create()
        .await
        .unwrap()
}

async fn media(name: &str) -> Media {
    let name = name.to_owned();

    Media::factory()
        .state(move |media, _| {
            media
                .r#type("image".to_owned())
                .source(format!("media/{name}"))
                .filename(name.clone())
                .width(Some(1600))
                .height(Some(900))
        })
        .create()
        .await
        .unwrap()
}

#[laravel::test]
async fn the_history_lists_saved_versions_with_who_made_them(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("First draft").await;

    app.get(format!("/admin/pages/{}/revisions", page.id))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json(json!([]));

    revision_of(&page, "assistant", None, 2, json!({})).await;
    let newest = revision_of(&page, "editor", Some(&editor), 1, json!({})).await;

    let response = app
        .get(format!("/admin/pages/{}/revisions", page.id))
        .acting_as(&editor)
        .await;
    response.assert_ok();
    let history: Value = response.json();

    assert_eq!(history[0]["id"], newest.id);
    assert_eq!(history[0]["author"], editor.name.as_str());
    assert_eq!(history[0]["current"], true);
    assert_eq!(history[1]["author"], "AI assistant");
    assert_eq!(history[1]["current"], false);
}

#[laravel::test]
async fn the_history_names_agents_the_system_and_removed_people(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("First draft").await;
    let gone = user_with("author").await;
    revision_of(&page, "agent", None, 6, json!({})).await;
    revision_of(&page, "system", None, 5, json!({})).await;
    revision_of(&page, "editor", Some(&editor), 4, json!({})).await;
    revision_of(&page, "editor", Some(&editor), 3, json!({})).await;
    revision_of(&page, "editor", Some(&gone), 2, json!({})).await;
    revision_of(&page, "editor", None, 1, json!({})).await;
    User::query().filter(User::id.eq(gone.id)).delete().await.unwrap();

    let history: Value = app
        .get(format!("/admin/pages/{}/revisions", page.id))
        .acting_as(&editor)
        .await
        .json();
    let authors: Vec<&str> = history
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["author"].as_str().unwrap())
        .collect();

    assert_eq!(
        authors,
        [
            "Someone",
            "Someone",
            editor.name.as_str(),
            editor.name.as_str(),
            "System",
            "AI agent"
        ]
    );
}

#[laravel::test]
async fn the_history_needs_the_edit_ability(app: Application) {
    let page = titled("First draft").await;
    let role = Role::factory()
        .state(|role, _| role.abilities(Json(vec!["pages.view".to_owned()])))
        .create()
        .await
        .unwrap();
    let viewer = create!(User::factory().role(&role) {}).await.unwrap();

    app.get(format!("/admin/pages/{}/revisions", page.id))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn an_older_version_loads_into_the_page_editor_without_saving_it(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("Rewritten").await;
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "divider".to_owned(),
        content: Map::from_iter([("size".to_owned(), json!("small"))]),
    }])
    .await
    .unwrap();
    let kept = page.block_entries().await.unwrap()[0].id;
    let cover = media("cover.jpg").await;
    let gone = media("gone.jpg").await;
    let category = Category::factory().create().await.unwrap();
    let deleted = Category::factory().create().await.unwrap();

    let older = revision_of(
        &page,
        "editor",
        Some(&editor),
        3,
        json!({
            "title": { "en": "First draft" },
            "description": { "en": "Old summary" },
            "slugs": { "en": "first-draft" },
            "blocks": [
                { "id": kept, "type": "divider", "content": { "size": "large" } },
                { "id": 999_999, "type": "spacer", "content": {} },
            ],
            "media": [
                { "role": "og_image", "locale": "en", "position": 1, "media_id": gone.id, "crop": null, "metadata": null },
                { "role": "og_image", "locale": "en", "position": 0, "media_id": cover.id, "crop": null, "metadata": null },
            ],
            "categories": [category.id, deleted.id],
            "metadata": { "noindex": true, "layout": { "backgroundImage": { "id": gone.id, "source": "media/gone.jpg" } } },
        }),
    )
    .await;
    Media::query().filter(Media::id.eq(gone.id)).delete().await.unwrap();
    Category::query()
        .filter(Category::id.eq(deleted.id))
        .delete()
        .await
        .unwrap();

    let response = app
        .get(format!("/admin/pages/{}/edit?restore={}", page.id, older.id))
        .acting_as(&editor)
        .await;
    let inertia = response.assert_inertia();
    inertia
        .equals("form.title.en", "First draft")
        .equals("form.description.en", "Old summary")
        .equals("form.slugs.en", "first-draft")
        .equals("form.noindex", true)
        .equals("form.layout.backgroundImage", Value::Null)
        .equals("form.categories", json!([category.id]))
        .has_count("form.media.og_image.en", 1)
        .equals("form.media.og_image.en.0.id", cover.id)
        .has_count("blocks", 2)
        .equals("blocks.0.id", kept)
        .equals("blocks.0.content.size", "large")
        .equals("form.version", content_editor::version(&page).await.unwrap());
    assert!(
        inertia
            .prop("blocks.1.id")
            .unwrap()
            .as_str()
            .unwrap()
            .starts_with("new-")
    );
    assert!(inertia.prop("restored_from").unwrap().is_string());

    let page = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(page.translation("title").await.unwrap(), "Rewritten");
}

#[laravel::test]
async fn a_restore_link_for_another_pages_version_is_ignored(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("First draft").await;
    let other = titled("Other").await;
    let foreign = revision_of(&other, "editor", None, 1, json!({ "title": { "en": "Other" } })).await;

    for restore in [foreign.id, 999_999] {
        app.get(format!("/admin/pages/{}/edit?restore={restore}", page.id))
            .acting_as(&editor)
            .await
            .assert_inertia()
            .equals("form.title.en", "First draft")
            .equals("restored_from", Value::Null);
    }
}

#[laravel::test]
async fn saving_a_restored_version_leaves_restore_mode(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    let editor = user_with("editor").await;
    let page = titled("Second draft").await;
    let older = revision_of(&page, "editor", None, 1, json!({ "title": { "en": "First draft" } })).await;

    let response = app
        .get(format!("/admin/pages/{}/edit?restore={}&locale=fr", page.id, older.id))
        .acting_as(&editor)
        .await;
    let mut form = response.assert_inertia().prop("form").unwrap().clone();
    form["locale"] = json!("fr");
    form["new_categories"] = json!([]);
    form["title"]["fr"] = json!("");

    app.put(format!("/admin/pages/{}", page.id))
        .json(form)
        .from(&format!("/admin/pages/{}/edit?restore={}&locale=fr", page.id, older.id))
        .acting_as(&editor)
        .await
        .assert_redirect_to(format!("/admin/pages/{}/edit?locale=fr", page.id))
        .assert_valid(&[]);

    let page = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(page.translation("title").await.unwrap(), "First draft");
    let rows = page.revision_rows().await.unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].user_id, Some(editor.id));
    assert_eq!(page.updated_by, Some(editor.id));
}

#[laravel::test]
async fn a_record_version_restores_without_removed_fields_or_its_stock(app: Application) {
    let record_type = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("products".to_owned())
                .slug_prefix("products".to_owned())
                .admin_only(false)
                .sellable(true)
                .fields(Some(json!([
                    { "key": "sku", "type": "text", "label": { "en": "SKU" } },
                    { "key": "photo", "type": "photo", "label": { "en": "Photo" } },
                ])))
        })
        .create()
        .await
        .unwrap();
    let editor = user_with("editor").await;
    let mut record = Record::factory()
        .for_(Record::record_type, &record_type)
        .state(|record, _| {
            record
                .status(ContentStatus::Draft)
                .data(Some(json!({ "sku": "NEW-2" })))
        })
        .create()
        .await
        .unwrap();
    update!(record { stock: Some(7) }).await.unwrap();
    let photo = media("photo.jpg").await;
    let older = Revision::factory()
        .for_(Revision::revisionable, &record)
        .state(move |revision, _| {
            revision.content(json!({
                "data": { "sku": "OLD-1", "retired": "gone" },
                "media": [{ "role": "photo", "locale": "en", "position": 0, "media_id": photo.id, "crop": null, "metadata": null }],
            }))
        })
        .create()
        .await
        .unwrap();

    let response = app
        .get(format!(
            "/admin/records/products/{}/edit?restore={}",
            record.id, older.id
        ))
        .acting_as(&editor)
        .await;
    response.assert_ok();
    response
        .assert_inertia()
        .equals("form.values", json!({ "sku": "OLD-1" }))
        .equals("form.stock", "7")
        .equals("form.media.photo.en.0.id", photo.id);

    app.get(format!("/admin/records/products/{}/revisions", record.id))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_count(1);
}

#[laravel::test]
async fn restored_values_of_another_shape_become_text_and_defaults(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("Current").await;
    let older = revision_of(
        &page,
        "editor",
        None,
        1,
        json!({
            "title": { "en": 42 },
            "description": { "en": null },
            "blocks": [{ "type": "divider", "content": "not an object" }],
        }),
    )
    .await;

    let response = app
        .get(format!("/admin/pages/{}/edit?restore={}", page.id, older.id))
        .acting_as(&editor)
        .await;
    let inertia = response.assert_inertia();
    inertia
        .equals("form.title.en", "42")
        .equals("form.description.en", "")
        .equals("blocks.0.type", "divider");
    assert!(inertia.prop("blocks.0.content").unwrap().is_object());
}
