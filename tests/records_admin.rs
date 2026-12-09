use std::collections::BTreeMap;

use app::models::{
    Activity, Category, ContentStatus, HasCategories, HasSlugs, HasTranslations, Record, RecordType, Role, Translation,
    User,
};
use app::services::csv_export;
use laravel::model::{MorphType, create};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn record_type(key: &str, admin_only: bool, fields: Value) -> RecordType {
    let key = key.to_owned();

    RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .key(key.clone())
                .slug_prefix(key.clone())
                .name("Products".to_owned())
                .fields(Some(fields.clone()))
                .has_detail_page(true)
                .admin_only(admin_only)
        })
        .create()
        .await
        .unwrap()
}

async fn record(record_type: &RecordType, title: &str, data: Value) -> Record {
    let record = Record::factory()
        .for_(Record::record_type, record_type)
        .state(move |record, _| {
            record
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .data(Some(data.clone()))
        })
        .create()
        .await
        .unwrap();
    record
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), title.to_owned())]),
        )]))
        .await
        .unwrap();
    record.set_slugs().await.unwrap();

    record
}

fn product_fields() -> Value {
    json!([
        { "key": "sku", "type": "text", "label": { "en": "SKU" }, "column": true, "searchable": true, "sortable": true },
        { "key": "featured", "type": "boolean", "label": { "en": "Featured" }, "column": true, "filterable": true },
        { "key": "size", "type": "select", "label": { "en": "Size" }, "filterable": true, "options": ["S", "M", "L"] },
        { "key": "colors", "type": "multi-select", "label": { "en": "Colors" }, "filterable": true, "options": ["red", "blue"] },
        { "key": "notes", "type": "rich-text", "label": { "en": "Notes" } },
    ])
}

async fn events() -> Vec<String> {
    Activity::query()
        .order_by(Activity::id)
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect()
}

fn toast(response: &TestResponse) -> String {
    response.session("toast").unwrap()["text"].as_str().unwrap().to_owned()
}

#[laravel::test]
async fn the_records_list_has_columns_filters_search_and_sorting_from_field_flags(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let editor = user_with("editor").await;
    record(
        &products,
        "Mug",
        json!({ "sku": "B-200", "featured": true, "size": "M", "colors": ["red"] }),
    )
    .await;
    record(
        &products,
        "Cap",
        json!({ "sku": "A-100", "featured": false, "size": "S", "colors": ["blue", "red"] }),
    )
    .await;
    record(
        &products,
        "Tee",
        json!({ "sku": "C-300", "featured": true, "size": "L", "colors": ["blue"] }),
    )
    .await;

    let page = app.get("/admin/records/products").acting_as(&editor).await;
    page.assert_ok()
        .assert_inertia()
        .component("Records/Index")
        .has_count("records.data", 3)
        .has_count("columns", 2)
        .equals("columns.0.label", "SKU")
        .equals("columns.0.sortable", true)
        .equals("columns.1.sortable", false)
        .has_count("field_filters", 3)
        .equals("record_type.singular", "Product")
        .equals("records.data.0.url", "/products/tee");

    let list = |query: &'static str| {
        let app = app.clone();
        let editor = editor.clone();
        async move {
            app.get(format!("/admin/records/products{query}"))
                .acting_as(&editor)
                .await
        }
    };

    list("?f[featured]=1")
        .await
        .assert_inertia()
        .has_count("records.data", 2)
        .equals("filters.f.featured", "1");
    list("?f[featured]=0")
        .await
        .assert_inertia()
        .has_count("records.data", 1)
        .equals("records.data.0.title", "Cap");
    list("?f[size]=L")
        .await
        .assert_inertia()
        .has_count("records.data", 1)
        .equals("records.data.0.title", "Tee");
    list("?f[colors]=red")
        .await
        .assert_inertia()
        .has_count("records.data", 2);
    list("?f[sku]=A-100")
        .await
        .assert_inertia()
        .has_count("records.data", 3);
    list("?q=a-1")
        .await
        .assert_inertia()
        .has_count("records.data", 1)
        .equals("records.data.0.title", "Cap");
    list("?sort=sku&direction=asc")
        .await
        .assert_inertia()
        .equals("records.data.0.title", "Cap")
        .equals("records.data.2.title", "Tee")
        .equals("records.data.0.columns.0", "A-100")
        .equals("records.data.0.columns.1", "No");
    list("?sort=notes&direction=asc")
        .await
        .assert_inertia()
        .equals("filters.sort", "created_at");
}

#[laravel::test]
async fn admin_only_types_hide_publishing_and_refuse_publish_actions(app: Application) {
    let leads = record_type("leads", true, json!([])).await;
    let editor = user_with("editor").await;
    let lead = record(&leads, "Ada", json!({})).await;

    app.get("/admin/records/leads?status=draft")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("records.data", 1)
        .has_count("statuses", 0)
        .equals("records.data.0.url", Value::Null);

    app.post("/admin/records/leads/bulk")
        .json(json!({ "action": "publish", "ids": [lead.id] }))
        .acting_as(&editor)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn staff_create_and_duplicate_records(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let editor = user_with("editor").await;
    let source = record(&products, "Mug", json!({ "sku": "B-200" })).await;

    let created = app
        .post("/admin/records/products")
        .json(json!({ "title": "Bottle" }))
        .acting_as(&editor)
        .await;
    let bottle = Record::query().latest(Record::id).first().await.unwrap().unwrap();
    created.assert_redirect_to(format!("/admin/records/products/{}/edit", bottle.id));
    assert_eq!(bottle.record_type_id, products.id);
    assert_eq!(bottle.status, ContentStatus::Draft);
    assert_eq!(bottle.slug().await.unwrap(), "bottle");

    app.post(format!("/admin/records/products/{}/duplicate", source.id))
        .json(json!({ "title": "Mug 2" }))
        .acting_as(&editor)
        .await;
    let copy = Record::query().latest(Record::id).first().await.unwrap().unwrap();
    assert_eq!(copy.data, Some(json!({ "sku": "B-200" })));
    assert_eq!(copy.status, ContentStatus::Draft);
    assert_eq!(copy.translation("title").await.unwrap(), "Mug 2");
    assert_eq!(events().await, vec!["record.created", "record.duplicated"]);
}

#[laravel::test]
async fn deleting_a_record_unlinks_it_and_stays_within_its_type(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let bundles = record_type(
        "bundles",
        false,
        json!([{ "key": "items", "type": "relationship", "record_type": "products" }]),
    )
    .await;
    let editor = user_with("editor").await;
    let mug = record(&products, "Mug", json!({})).await;
    let cap = record(&products, "Cap", json!({})).await;
    let bundle = record(&bundles, "Starter", json!({ "items": [mug.id, cap.id] })).await;

    app.delete(format!("/admin/records/bundles/{}", mug.id))
        .acting_as(&editor)
        .await
        .assert_not_found();

    let deleted = app
        .delete(format!("/admin/records/products/{}", mug.id))
        .from("/admin/records/products")
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&deleted), "Products deleted successfully.");
    assert!(Record::find(mug.id).await.unwrap().is_none());
    assert_eq!(
        Record::find(bundle.id).await.unwrap().unwrap().data,
        Some(json!({ "items": [cap.id] }))
    );
    assert_eq!(events().await, vec!["record.deleted"]);
}

#[laravel::test]
async fn bulk_actions_count_items_and_skip_other_types(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let posts = record_type("posts", false, json!([])).await;
    let editor = user_with("editor").await;
    let mug = record(&products, "Mug", json!({})).await;
    let cap = record(&products, "Cap", json!({})).await;
    let post = record(&posts, "Hello", json!({})).await;
    let category = Category::factory().create().await.unwrap();
    create!(Translation {
        translatable_type: MorphType::of::<Category>(),
        translatable_id: category.id,
        locale: "en",
        key: "name",
        body: "Sale",
    })
    .await
    .unwrap();
    let ids = json!([mug.id, cap.id, post.id]);

    let unpublished = app
        .post("/admin/records/products/bulk")
        .json(json!({ "action": "unpublish", "ids": ids }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&unpublished), "2 items unpublished.");
    assert_eq!(
        Record::find(post.id).await.unwrap().unwrap().status,
        ContentStatus::Published
    );

    let added = app
        .post("/admin/records/products/bulk")
        .json(json!({ "action": "category", "ids": ids, "category_id": category.id }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&added), "2 items added to Sale.");
    assert!(post.category_ids().await.unwrap().is_empty());

    let deleted = app
        .post("/admin/records/products/bulk")
        .json(json!({ "action": "delete", "ids": ids }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&deleted), "2 items deleted.");
    assert!(Record::find(post.id).await.unwrap().is_some());
}

#[laravel::test]
async fn the_csv_export_follows_the_filters_and_selection(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let editor = user_with("editor").await;
    let mug = record(
        &products,
        "Mug, large",
        json!({ "sku": "=SUM(A1)", "featured": true, "colors": ["red", "blue"], "notes": "<p>Hot&amp;cold</p><p>drinks</p>" }),
    )
    .await;
    record(&products, "Cap", json!({ "sku": "-5", "featured": false })).await;

    let response = app
        .get("/admin/records/products/export?f[featured]=1")
        .acting_as(&editor)
        .await;
    response.assert_ok();
    assert_eq!(response.header("content-type"), Some("text/csv; charset=UTF-8"));
    assert!(response.header("content-disposition").unwrap().contains("products-"));

    let csv = response.text();
    let lines: Vec<&str> = csv.trim_end().split('\n').collect();
    assert_eq!(
        lines[0],
        "\u{feff}Title,Slug,Status,\"Published on\",SKU,Featured,Size,Colors,Notes,Categories,\"Last updated\""
    );
    assert_eq!(lines.len(), 2);
    assert!(lines[1].starts_with("\"Mug, large\",mug-large,Published,"));
    assert!(
        lines[1].contains(",'=SUM(A1),Yes,,\"red; blue\",\"Hot&cold drinks\",,"),
        "{}",
        lines[1]
    );

    let selected = app
        .get(format!("/admin/records/products/export?ids[]={}", mug.id))
        .acting_as(&editor)
        .await
        .text();
    assert_eq!(selected.trim_end().split('\n').count(), 2);

    assert_eq!(csv_export::cell("-5"), "-5");
    assert_eq!(csv_export::cell("-inf"), "'-inf");
    assert_eq!(csv_export::cell("@cmd"), "'@cmd");
}
