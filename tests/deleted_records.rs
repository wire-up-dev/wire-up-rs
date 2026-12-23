use app::models::behaviours::{BlockInput, Content};
use app::models::{
    Activity, Block, Category, ContentStatus, HasBlocks, HasCategories, HasRevisions, HasSlugs, Media, Mediable,
    Record, RecordType, Revision, Role, User,
};
use app::services::{deleted_records, media_usage, site_bundle, site_exporter};
use laravel::db::Json;
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::drafts::{form, image, live, product, product_type, put, text_block, user_with};

fn text(body: &str) -> BlockInput {
    BlockInput {
        id: None,
        r#type: "rich-text".to_owned(),
        content: json!({ "body": { "en": format!("<p>{body}</p>") } })
            .as_object()
            .cloned()
            .unwrap(),
    }
}

fn link(id: i64) -> BlockInput {
    BlockInput {
        id: None,
        r#type: "linked".to_owned(),
        content: json!({ "block": id }).as_object().cloned().unwrap(),
    }
}

async fn attach(record: &Record, media: &Media) {
    create!(Mediable {
        media_id: media.id,
        mediable_type: Record::media_owner(),
        mediable_id: record.id,
        role: "photo",
        locale: "en",
        metadata: json!({ "caption": "Side view" }),
    })
    .await
    .unwrap();
}

async fn delete(app: &Application, user: &User, record: &Record) -> TestResponse {
    app.delete(format!("/admin/records/products/{}", record.id))
        .from("/admin/records/products")
        .acting_as(user)
        .await
}

async fn restore(app: &Application, user: &User, id: i64) -> TestResponse {
    app.post(format!("/admin/records/products/{id}/restore"))
        .from("/admin/records/products?status=deleted")
        .acting_as(user)
        .await
}

async fn purge(app: &Application, user: &User, id: i64) -> TestResponse {
    app.delete(format!("/admin/records/products/{id}/deleted"))
        .from("/admin/records/products?status=deleted")
        .acting_as(user)
        .await
}

fn toast(response: &TestResponse) -> String {
    response.assert_redirect();
    response.session("toast").unwrap()["text"].as_str().unwrap().to_owned()
}

async fn bundle(items: Value, multiple: bool) -> Record {
    let bundles = RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .key("bundles".to_owned())
                .slug_prefix("bundles".to_owned())
                .fields(Some(json!([
                    { "key": "items", "type": "relationship", "record_type": "products", "multiple": multiple },
                ])))
        })
        .create()
        .await
        .unwrap();
    create!(Record::factory() { record_type_id: bundles.id, data: json!({ "items": items }) })
        .await
        .unwrap()
}

#[laravel::test]
async fn a_restored_record_is_the_one_that_was_deleted(app: Application) {
    let products = product_type(false).await;
    let editor = user_with("editor").await;
    let chair = product(&products, "Chair").await;
    let category = Category::factory().create().await.unwrap();
    chair.attach_categories(&[category.id]).await.unwrap();
    attach(&chair, &image("side.jpg").await).await;
    let page = format!("/admin/records/products/{}", chair.id);
    let photo = image("front.jpg").await;
    let media = json!({ "photo": { "en": [{ "id": photo.id }] } });
    let edited = json!({
        "data": { "material": "Ash" },
        "stock": 5,
        "media": media,
        "categories": [category.id],
        "blocks": text_block("Solid ash"),
    });
    put(&app, &editor, &page, form(&chair, edited.clone()).await)
        .await
        .assert_valid(&[]);
    let chair = Record::find(chair.id).await.unwrap().unwrap();
    let mut drafted = edited;
    drafted["blocks"] = text_block("Draft words");
    put(&app, &editor, &format!("{page}/draft"), form(&chair, drafted).await)
        .await
        .assert_valid(&[]);
    let bundle = bundle(json!([999_999, chair.id]), true).await;
    let before = chair.revision_snapshot().await.unwrap();
    let history = chair.revision_rows().await.unwrap().len();
    let draft = chair.draft_row().await.unwrap().unwrap();
    app.get("/products/chair").await.assert_ok().assert_see("Solid ash");

    app.travel(2.days());
    assert_eq!(
        toast(&delete(&app, &editor, &chair).await),
        "Products deleted successfully."
    );
    assert!(Record::find(chair.id).await.unwrap().is_none());
    assert_eq!(Block::query().count().await.unwrap(), 0);
    app.get("/products/chair").await.assert_not_found();

    assert_eq!(toast(&restore(&app, &editor, chair.id).await), "Item restored.");
    let restored = Record::find(chair.id).await.unwrap().unwrap();
    assert_eq!(restored.revision_snapshot().await.unwrap(), before);
    assert_eq!(restored.status, ContentStatus::Published);
    assert_eq!(restored.stock, Some(5));
    assert_eq!(restored.metadata, chair.metadata);
    assert_eq!(restored.published_at, chair.published_at);
    assert_eq!(restored.created_at, chair.created_at);
    assert_eq!(restored.updated_at, chair.updated_at);
    assert_eq!(restored.updated_by, Some(editor.id));
    assert_eq!(restored.revision_rows().await.unwrap().len(), history);
    assert_eq!(
        restored.draft_row().await.unwrap().map(|row| row.content),
        Some(draft.content)
    );
    assert_eq!(
        Record::find(bundle.id).await.unwrap().unwrap().data,
        Some(json!({ "items": [999_999, chair.id] }))
    );
    app.get("/products/chair").await.assert_ok().assert_see("Solid ash");
    assert!(!deleted_records::is_kept(chair.id).await.unwrap());
    let events: Vec<String> = Activity::query()
        .latest(Activity::id)
        .limit(2)
        .pluck(Activity::event)
        .await
        .unwrap();
    assert_eq!(events, ["record.restored", "record.deleted"]);

    restore(&app, &editor, chair.id).await.assert_not_found();
}

#[laravel::test]
async fn a_restored_record_works_around_what_changed_since(app: Application) {
    let products = product_type(false).await;
    let editor = user_with("editor").await;
    let chair = product(&products, "Chair").await;
    let category = Category::factory().create().await.unwrap();
    chair.attach_categories(&[category.id]).await.unwrap();
    let home = live("Home").await;
    home.update_blocks(&[text("Shared words")]).await.unwrap();
    chair
        .update_blocks(&[link(home.block_rows().await.unwrap()[0].id)])
        .await
        .unwrap();
    let stool = product(&products, "Stool").await;
    let bundle = bundle(json!([chair.id]), false).await;

    delete(&app, &editor, &chair).await;
    category.delete().await.unwrap();
    home.update_blocks(&[]).await.unwrap();
    let replacement = product(&products, "Chair").await;
    update!(Record::query().filter(Record::id.eq(bundle.id)) {
        data: Some(json!({ "items": [stool.id] })),
    })
    .await
    .unwrap();
    restore(&app, &editor, chair.id).await.assert_redirect();

    let restored = Record::find(chair.id).await.unwrap().unwrap();
    assert_eq!(replacement.slug().await.unwrap(), "chair");
    assert_ne!(restored.slug().await.unwrap(), "chair");
    assert!(restored.category_ids().await.unwrap().is_empty());
    app.get(format!("/products/{}", restored.slug().await.unwrap()))
        .await
        .assert_ok()
        .assert_see("Shared words");
    assert_eq!(
        Record::find(bundle.id).await.unwrap().unwrap().data,
        Some(json!({ "items": [stool.id] }))
    );
}

#[laravel::test]
async fn photos_of_a_deleted_record_are_kept_until_it_is_gone_for_good(app: Application) {
    let products = product_type(false).await;
    let editor = user_with("editor").await;
    let chair = product(&products, "Chair").await;
    let photo = image("front.jpg").await;
    attach(&chair, &photo).await;
    delete(&app, &editor, &chair).await;

    assert!(media_usage::is_in_use(&photo).await.unwrap());
    assert!(!media_usage::unused_ids().await.unwrap().contains(&photo.id));
    assert_eq!(media_usage::labels(&photo).await.unwrap(), ["Record: Chair — Deleted"]);

    assert_eq!(toast(&purge(&app, &editor, chair.id).await), "Item deleted for good.");
    assert!(!media_usage::is_in_use(&photo).await.unwrap());
    assert_eq!(Revision::query().count().await.unwrap(), 0);
    restore(&app, &editor, chair.id).await.assert_not_found();
    purge(&app, &editor, chair.id).await.assert_not_found();
}

#[laravel::test]
async fn the_deleted_list_is_for_staff_who_may_delete(app: Application) {
    let products = product_type(true).await;
    let editor = user_with("editor").await;
    let chair = product(&products, "Chair").await;
    app.get("/admin/records/products")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("has_deleted", false)
        .equals("deleted", Value::Null);

    delete(&app, &editor, &chair).await;
    app.travel(3.days());
    app.get("/admin/records/products?status=deleted")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("has_deleted", true)
        .equals("filters.status", "deleted")
        .has_count("deleted.data", 1)
        .equals("deleted.data.0.id", chair.id)
        .equals("deleted.data.0.title", "Chair")
        .equals("deleted.data.0.days_left", 27);

    let role = create!(Role::factory() {
        key: "viewer",
        name: "Viewer",
        abilities: Json(vec![
            "records.products.view".to_owned(),
            "records.products.edit".to_owned(),
        ]),
    })
    .await
    .unwrap();
    let viewer = create!(User::factory().role(&role) {}).await.unwrap();
    app.get("/admin/records/products?status=deleted")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("has_deleted", false)
        .equals("deleted", Value::Null)
        .equals("filters.status", "");
    restore(&app, &viewer, chair.id).await.assert_forbidden();
    purge(&app, &viewer, chair.id).await.assert_forbidden();

    RecordType::factory()
        .state(|record_type, _| record_type.key("notes".to_owned()).slug_prefix("notes".to_owned()))
        .create()
        .await
        .unwrap();
    app.post(format!("/admin/records/notes/{}/restore", chair.id))
        .acting_as(&user_with("developer").await)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn a_content_type_waits_for_its_deleted_items(app: Application) {
    let products = product_type(false).await;
    let developer = user_with("developer").await;
    let chair = product(&products, "Chair").await;
    delete(&app, &developer, &chair).await;
    let remove = async || {
        app.delete(format!("/admin/settings/content-types/{}", products.id))
            .from("/admin/settings/content-types")
            .acting_as(&developer)
            .await
    };

    assert_eq!(
        toast(&remove().await),
        "Its deleted items can still be restored. Delete them for good first."
    );
    purge(&app, &developer, chair.id).await;
    assert_eq!(toast(&remove().await), "Content type deleted.");
}

#[laravel::test]
async fn deleted_records_leave_after_thirty_days(app: Application) {
    let products = product_type(false).await;
    let editor = user_with("editor").await;
    let chair = product(&products, "Chair").await;
    chair.record_revision().await.unwrap();
    let stool = product(&products, "Stool").await;
    delete(&app, &editor, &chair).await;
    app.travel(29.days());
    delete(&app, &editor, &stool).await;
    assert_eq!(deleted_records::prune().await.unwrap(), 0);

    app.travel(25.hours());
    assert_eq!(deleted_records::prune().await.unwrap(), 1);
    assert!(!deleted_records::is_kept(chair.id).await.unwrap());
    assert!(deleted_records::is_kept(stool.id).await.unwrap());
    let left: Vec<i64> = Revision::query().pluck(Revision::revisionable_id).await.unwrap();
    assert_eq!(left, [stool.id]);
}

#[laravel::test]
async fn exports_leave_deleted_records_out(app: Application) {
    let products = product_type(false).await;
    let editor = user_with("editor").await;
    let chair = product(&products, "Chair").await;
    chair.record_revision().await.unwrap();
    let stool = product(&products, "Stool").await;
    stool.record_revision().await.unwrap();
    delete(&app, &editor, &chair).await;
    let path = laravel::config()
        .app
        .storage_path("framework/testing/bundles")
        .join(format!("{}.zip", laravel::str::random(12)));

    site_exporter::export(&path, true).await.unwrap();

    let mut bundle = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
    let site: Value = serde_json::from_reader(bundle.by_name(site_bundle::SITE_ENTRY).unwrap()).unwrap();
    let owners: Vec<i64> = site["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["revisionable_id"].as_i64().unwrap())
        .collect();
    assert_eq!(owners, [stool.id]);
}
