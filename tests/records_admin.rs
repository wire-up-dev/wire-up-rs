use std::collections::BTreeMap;

use app::models::behaviours::Content;
use app::models::{
    Activity, Block, Category, ContentStatus, HasBlocks, HasCategories, HasMedia, HasPublishing, HasSlugs,
    HasTranslations, Media, Mediable, PublishingStatus, Record, RecordType, Role, Translation, User,
};
use app::services::content_actions;
use app::services::csv_export;
use app::services::settings;
use laravel::model::{MorphType, create, update};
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
        .equals("record_type.item_name", "product")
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
    list("?q=300%20tee")
        .await
        .assert_inertia()
        .has_count("records.data", 1)
        .equals("records.data.0.title", "Tee");
    list("?q=cap%20c-300")
        .await
        .assert_inertia()
        .has_count("records.data", 0);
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
        .equals("filters.sort", "updated_at")
        .equals("filters.direction", "asc");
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
    assert_eq!(toast(&deleted), "“Mug” deleted.");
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
        "\u{feff}Title,Slug,Status,\"Published on\",\"Take down on\",SKU,Featured,Size,Colors,Notes,Categories,\"Last updated\""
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

async fn shop_type() -> RecordType {
    RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("shop".to_owned())
                .slug_prefix("shop".to_owned())
                .name("Shop".to_owned())
                .sellable(true)
                .has_detail_page(true)
                .fields(Some(json!([
                    { "key": "subtitle", "type": "text", "translatable": true, "required": true, "label": { "en": "Subtitle" }, "prefills": "title", "placement": "main" },
                    { "key": "price", "type": "money", "label": { "en": "Price" } },
                    { "key": "weight", "type": "number", "label": { "en": "Weight" } },
                    { "key": "website", "type": "url", "label": { "en": "Website" } },
                    { "key": "contact", "type": "email", "label": { "en": "Contact" } },
                    { "key": "accent", "type": "color", "label": { "en": "Accent" } },
                    { "key": "featured", "type": "boolean", "label": { "en": "Featured" } },
                    { "key": "size", "type": "select", "label": { "en": "Size" }, "options": ["S", "M"] },
                    { "key": "colors", "type": "multi-select", "label": { "en": "Colors" }, "options": ["red", "blue"] },
                    { "key": "tags", "type": "tags", "label": { "en": "Tags" } },
                    { "key": "related", "type": "relationship", "label": { "en": "Related" }, "record_type": "shop", "multiple": true },
                    { "key": "launch", "type": "date", "label": { "en": "Launch" } },
                    { "key": "photo", "type": "photo", "label": { "en": "Photo" } },
                ])))
        })
        .create()
        .await
        .unwrap()
}

async fn editor_form(record: &Record, values: Value) -> Value {
    json!({
        "version": app::services::content_editor::version(record).await.unwrap(),
        "title": { "en": record.translation("title").await.unwrap() },
        "description": { "en": "" },
        "slugs": { "en": record.slug().await.unwrap() },
        "status": "draft",
        "published_locales": [],
        "categories": [],
        "data": values,
        "stock": "",
        "loaded_stock": null,
    })
}

#[laravel::test]
async fn the_record_editor_loads_fields_and_values(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let lamp = record(&shop, "Lamp", json!({})).await;
    let chair = record(
        &shop,
        "Chair",
        json!({ "subtitle": { "en": "Oak" }, "price": 120, "related": [lamp.id], "featured": 1 }),
    )
    .await;

    let response = app
        .get(format!("/admin/records/shop/{}/edit", chair.id))
        .acting_as(&editor)
        .await;
    let inertia = response.assert_inertia();
    inertia
        .equals("record_type.sellable", true)
        .has_count("fields", 13)
        .equals("fields.12.type", "photo")
        .equals("form.media.photo.en", json!([]))
        .equals("form.media.og_image.en", json!([]))
        .equals("fields.0.translatable", true)
        .equals("fields.0.compact", true)
        .equals("fields.10.record_type_id", shop.id)
        .equals("form.values.subtitle", json!({ "en": "Oak" }))
        .equals("form.values.price", 120)
        .equals("form.values.featured", true)
        .equals("form.values.related", json!([lamp.id.to_string()]))
        .equals("form.values.tags", json!([]))
        .equals("form.stock", "");
}

#[laravel::test]
async fn saving_a_record_cleans_its_field_values(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let lamp = record(&shop, "Lamp", json!({})).await;
    let chair = record(&shop, "", json!({})).await;

    app.put(format!("/admin/records/shop/{}", chair.id))
        .json(with_stock(
            editor_form(
                &chair,
                json!({
                    "subtitle": { "en": "Oak chair", "fr": null },
                    "price": "$1,234.50",
                    "weight": "7",
                    "website": "https://example.com/chair",
                    "contact": "shop@example.com",
                    "accent": "#aabbcc",
                    "featured": true,
                    "size": "M",
                    "colors": ["blue", "blue", "red"],
                    "tags": [" new ", "new", "sale"],
                    "related": [lamp.id.to_string()],
                    "launch": "",
                }),
            )
            .await,
            "4",
        ))
        .from(&format!("/admin/records/shop/{}/edit", chair.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    let chair = Record::find(chair.id).await.unwrap().unwrap();
    assert_eq!(
        chair.data,
        Some(json!({
            "subtitle": { "en": "Oak chair" },
            "price": 1234.5,
            "weight": 7,
            "website": "https://example.com/chair",
            "contact": "shop@example.com",
            "accent": "#aabbcc",
            "featured": true,
            "size": "M",
            "colors": ["blue", "red"],
            "tags": ["new", "sale"],
            "related": [lamp.id],
            "launch": null,
        }))
    );
    assert_eq!(chair.stock, Some(4));
    assert_eq!(chair.translation("title").await.unwrap(), "Oak chair");
    assert_eq!(events().await, vec!["record.unpublished"]);
}

fn with_stock(mut form: Value, stock: &str) -> Value {
    form["stock"] = json!(stock);
    form
}

#[laravel::test]
async fn an_empty_field_says_what_its_kind_needs(app: Application) {
    let fields = json!([
        { "key": "starts", "type": "date", "required": true, "label": { "en": "Start day" } },
        { "key": "accent", "type": "color", "required": true, "label": { "en": "Accent" } },
        { "key": "size", "type": "select", "required": true, "options": ["S"], "label": { "en": "Size" } },
    ]);
    let events = record_type("events", false, fields).await;
    let editor = user_with("editor").await;
    let fair = record(&events, "Fair", json!({})).await;

    let mut form = editor_form(&fair, json!({ "starts": "", "accent": "", "size": "" })).await;
    form["status"] = json!("published");
    form["published_locales"] = json!(["en"]);
    app.put(format!("/admin/records/events/{}", fair.id))
        .json(form)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[
            ("data.starts", "Pick a date for Start day."),
            ("data.accent", "Pick a color for Accent."),
            ("data.size", "Choose an option for Size."),
        ]);
}

#[laravel::test]
async fn an_unfinished_item_can_be_kept_as_a_draft_but_not_published(app: Application) {
    let fields = json!([
        { "key": "material", "type": "text", "required": true, "label": { "en": "Material" } },
        { "key": "photo", "type": "photo", "required": true, "label": { "en": "Photo" } },
        { "key": "width", "type": "number", "label": { "en": "Width" } },
    ]);
    let furniture = record_type("furniture", false, fields.clone()).await;
    let suppliers = record_type("suppliers", true, fields).await;
    let editor = user_with("editor").await;
    let mut bench = record(&furniture, "Bench", json!({})).await;
    content_actions::set_status(&mut bench, PublishingStatus::Draft)
        .await
        .unwrap();
    let supplier = record(&suppliers, "Oak & Co", json!({})).await;
    let url = format!("/admin/records/furniture/{}", bench.id);
    let empty = json!({ "material": "", "width": "120" });
    let save = async |url: String, record: &Record, data: Value, status: &str| {
        let mut form = editor_form(record, data).await;
        form["status"] = json!(status);
        form["published_locales"] = json!(["en"]);
        form["published_at"] = json!((status == "scheduled").then(|| (laravel::now() + 48.hours()).to_string()));
        form["media"] = json!({ "photo": { "en": [] } });

        app.put(url).json(form).acting_as(&editor).await
    };

    save(url.clone(), &bench, json!({ "width": "wide" }), "draft")
        .await
        .assert_invalid(&["data.width"]);
    save(url.clone(), &bench, empty.clone(), "draft")
        .await
        .assert_valid(&[]);
    let bench = Record::find(bench.id).await.unwrap().unwrap();
    assert_eq!(bench.status, ContentStatus::Draft);
    assert_eq!(bench.data.as_ref().unwrap()["width"], json!(120));

    for status in ["published", "scheduled", "private"] {
        save(url.clone(), &bench, empty.clone(), status)
            .await
            .assert_invalid(&["data.material", "media.photo.en"]);
    }
    save(
        format!("/admin/records/suppliers/{}", supplier.id),
        &supplier,
        empty,
        "draft",
    )
    .await
    .assert_invalid(&["data.material", "media.photo.en"]);
}

#[laravel::test]
async fn bulk_publishing_leaves_unfinished_items_as_drafts(app: Application) {
    let fields = json!([{ "key": "material", "type": "text", "required": true, "label": { "en": "Material" } }]);
    let furniture = record_type("furniture", false, fields).await;
    let editor = user_with("editor").await;
    let mut ids = Vec::new();
    for (title, data) in [
        ("Bench", json!({ "material": "Oak" })),
        ("Stool", json!({ "material": "" })),
        ("Shelf", json!({})),
    ] {
        let mut item = record(&furniture, title, data).await;
        content_actions::set_status(&mut item, PublishingStatus::Draft)
            .await
            .unwrap();
        ids.push(item.id);
    }
    let publish = async |ids: &[i64]| {
        let response = app
            .post("/admin/records/furniture/bulk")
            .json(json!({ "action": "publish", "ids": ids }))
            .acting_as(&editor)
            .await;

        toast(&response)
    };

    assert_eq!(
        publish(&ids).await,
        "1 item published. 2 unfinished items were skipped. Open each one and click Publish to see what’s missing."
    );
    assert_eq!(
        publish(&ids[..2]).await,
        "1 unfinished item was skipped. Open it and click Publish to see what’s missing."
    );
    let mut statuses = Vec::new();
    for id in ids {
        statuses.push(Record::find(id).await.unwrap().unwrap().status);
    }
    assert_eq!(
        statuses,
        [ContentStatus::Published, ContentStatus::Draft, ContentStatus::Draft]
    );
}

#[laravel::test]
async fn saving_reports_invalid_field_values_by_name(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let other_type = record_type("notes", false, json!([])).await;
    let note = record(&other_type, "Note", json!({})).await;
    let chair = record(&shop, "Chair", json!({})).await;
    let mut form = editor_form(
        &chair,
        json!({
            "subtitle": { "en": "" },
            "price": "1.2.3",
            "website": "example.com",
            "contact": "shop",
            "accent": "blue",
            "size": "XL",
            "colors": ["green"],
            "related": [note.id],
            "launch": "soon",
        }),
    )
    .await;
    form["status"] = json!("published");
    form["published_locales"] = json!(["en"]);
    form["stock"] = json!("-1");

    app.put(format!("/admin/records/shop/{}", chair.id))
        .json(form)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[
            ("data.subtitle.en", "Enter a value for Subtitle."),
            ("data.price", "Enter a number."),
            ("data.website", "Enter a full web address, such as https://example.com."),
            ("data.contact", "Enter a valid email address, such as name@example.com."),
            ("data.accent", "Enter a color code, such as #1d4ed8."),
            ("data.size", "Choose an option from the list."),
            ("data.colors", "Choose an option from the list."),
            ("data.related", "Choose an option from the list."),
            ("data.launch", "Enter a valid date."),
            ("stock", "Enter 0 or more."),
        ]);
}

#[laravel::test]
async fn saving_leaves_stock_alone_unless_the_editor_changed_it(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let mut chair = record(&shop, "Chair", json!({ "subtitle": { "en": "Oak" } })).await;
    laravel::model::update!(chair { stock: Some(5) }).await.unwrap();
    let mut form = editor_form(&chair, json!({ "subtitle": { "en": "Oak" } })).await;
    form["stock"] = json!("5");
    form["loaded_stock"] = json!(5);
    laravel::model::update!(chair { stock: Some(3) }).await.unwrap();

    app.put(format!("/admin/records/shop/{}", chair.id))
        .json(form)
        .from(&format!("/admin/records/shop/{}/edit", chair.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(Record::find(chair.id).await.unwrap().unwrap().stock, Some(3));
}

#[laravel::test]
async fn publishing_a_live_record_says_whether_anything_changed(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let chair = record(&shop, "Chair", json!({})).await;

    for (stock, message, modified) in [
        ("", "Changes published.", true),
        ("", "There are no changes to publish.", false),
        ("4", "Changes published.", true),
    ] {
        app.travel(1.hour());
        let chair = Record::find(chair.id).await.unwrap().unwrap();
        let mut form = with_stock(editor_form(&chair, json!({ "subtitle": { "en": "Oak" } })).await, stock);
        form["status"] = json!("published");
        form["published_locales"] = json!(["en"]);
        let response = app
            .put(format!("/admin/records/shop/{}", chair.id))
            .json(form)
            .acting_as(&editor)
            .await;

        assert_eq!(toast(&response), message);
        let saved = Record::find(chair.id).await.unwrap().unwrap();
        assert_eq!(saved.updated_at > chair.updated_at, modified);
    }
}

async fn open_record_preview(app: &Application, editor: &User, record: &Record, changes: Value) -> String {
    let mut form = editor_form(record, json!({})).await;
    for (key, value) in changes.as_object().unwrap() {
        form[key] = value.clone();
    }
    let response = app
        .post(format!("/admin/records/shop/{}/preview", record.id))
        .json(form)
        .acting_as(editor)
        .await;
    response.assert_ok();

    response.json()["url"].as_str().unwrap().to_owned()
}

#[laravel::test]
async fn record_previews_render_unsaved_fields_and_blocks(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let chair = record(&shop, "Chair", json!({ "subtitle": { "en": "Oak" } })).await;
    let url = open_record_preview(
        &app,
        &editor,
        &chair,
        json!({
            "title": { "en": "Draft chair" },
            "data": { "subtitle": { "en": "Walnut finish" }, "price": "$99", "size": "M" },
            "blocks": [{
                "id": null,
                "type": "rich-text",
                "content": { "heading": { "en": "Made to order" }, "body": { "en": "<p>Brouillon</p>" } },
            }],
        }),
    )
    .await;

    assert!(url.starts_with(&format!("/admin/records/shop/{}/preview/", chair.id)));
    app.get(&url)
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_see("<title>Draft chair")
        .assert_see("Walnut finish")
        .assert_see("Made to order")
        .assert_dont_see("Oak");

    let chair = Record::find(chair.id).await.unwrap().unwrap();
    assert_eq!(chair.translation("title").await.unwrap(), "Chair");
    assert_eq!(chair.data, Some(json!({ "subtitle": { "en": "Oak" } })));
}

#[laravel::test]
async fn a_preview_of_a_record_without_saved_texts_shows_the_draft_title(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let untitled = Record::factory()
        .for_(Record::record_type, &shop)
        .state(|record, _| record.status(ContentStatus::Draft))
        .create()
        .await
        .unwrap();
    let url = open_record_preview(&app, &editor, &untitled, json!({ "title": { "en": "Fresh stool" } })).await;

    app.get(&url)
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_see("<title>Fresh stool");
    assert!(
        Translation::query()
            .filter(Translation::translatable_id.eq(untitled.id))
            .get()
            .await
            .unwrap()
            .is_empty()
    );
}

#[laravel::test]
async fn record_previews_belong_to_the_editor_who_opened_them(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let other = user_with("editor").await;
    let chair = record(&shop, "Chair", json!({})).await;
    let url = open_record_preview(&app, &editor, &chair, json!({})).await;

    app.get(&url).acting_as(&other).await.assert_status(404);
    app.get(format!("/admin/records/shop/{}/preview/missing", chair.id))
        .acting_as(&editor)
        .await
        .assert_status(404);
}

#[laravel::test]
async fn only_developers_change_a_records_structured_data(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let lamp = record(&products, "Lamp", json!({})).await;
    let save = async |user: &User, structured_data: &str| {
        let record = Record::find(lamp.id).await.unwrap().unwrap();
        let mut form = editor_form(&record, json!({})).await;
        form["layout"] = json!({ "structuredData": structured_data, "sidebar": { "menus": [] } });

        app.put(format!("/admin/records/products/{}", lamp.id))
            .json(form)
            .from(&format!("/admin/records/products/{}/edit", lamp.id))
            .acting_as(user)
            .await
            .assert_redirect_back_without_errors();

        Record::find(lamp.id)
            .await
            .unwrap()
            .unwrap()
            .resolved_layout()
            .structured_data
    };

    let editor = user_with("editor").await;
    assert_eq!(save(&editor, "{\"@type\": \"Thing\"}").await, "");

    let developer = user_with("developer").await;
    assert_eq!(
        save(&developer, "{\"@type\": \"SoftwareApplication\"}").await,
        "{\"@type\": \"SoftwareApplication\"}"
    );

    assert_eq!(save(&editor, "").await, "{\"@type\": \"SoftwareApplication\"}");
}

#[laravel::test]
async fn relationship_columns_list_linked_titles_in_the_stored_order(app: Application) {
    let shop = record_type("shop", false, json!([])).await;
    let lamp = record(&shop, "Lamp", json!({})).await;
    let rug = record(&shop, "Rug", json!({})).await;
    let bundles = record_type(
        "bundles",
        false,
        json!([{ "key": "items", "type": "relationship", "label": { "en": "Items" }, "record_type": "shop", "multiple": true, "column": true }]),
    )
    .await;
    record(&bundles, "Living room", json!({ "items": [rug.id, lamp.id, 999_999] })).await;
    record(&bundles, "Empty", json!({ "items": [] })).await;
    let editor = user_with("editor").await;

    app.get("/admin/records/bundles?sort=title&direction=asc")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("records.data.0.title", "Empty")
        .equals("records.data.0.columns.0", "—")
        .equals("records.data.1.columns.0", "Rug, Lamp");
}

fn kit_fields() -> Value {
    json!([
        { "key": "mystery", "type": "hologram" },
        { "key": "lead", "type": "relationship", "record_type": "kit", "required": true, "label": { "fr": "Chef" } },
        { "key": "links", "type": "relationship", "record_type": "kit" },
        { "key": "badges", "type": "tags", "required": true },
        { "key": "keywords", "type": "tags" },
        { "key": "price", "type": "money", "translatable": true },
        { "key": "note", "type": "text" },
        { "key": "active", "type": "boolean" },
        { "key": "on", "type": "boolean" },
        { "key": "flags", "type": "boolean" },
        { "key": "code", "type": "text", "required": true },
        { "key": "count", "type": "number" },
        { "key": "cover", "type": "photo", "translatable": true, "required": true },
    ])
}

#[laravel::test]
async fn saving_a_record_reports_list_relationship_and_value_errors(app: Application) {
    let kit = record_type("kit", false, kit_fields()).await;
    let editor = user_with("editor").await;
    let first = record(&kit, "First", json!({})).await;
    let second = record(&kit, "Second", json!({})).await;
    let item = record(&kit, "Item", json!({})).await;
    let mut form = editor_form(
        &item,
        json!({
            "mystery": "ignored",
            "lead": [],
            "links": [first.id, second.id],
            "badges": [],
            "keywords": ["x".repeat(101)],
            "price": { "en": "1.2.3" },
            "note": 5,
            "active": "yes",
            "on": 2,
            "flags": ["x"],
            "code": "",
            "count": true,
        }),
    )
    .await;
    form["status"] = json!("published");
    form["published_locales"] = json!(["en"]);
    form["stock"] = json!("1.5");
    form["media"] = json!({ "cover": { "en": [] } });

    app.put(format!("/admin/records/kit/{}", item.id))
        .json(form)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[
            ("data.lead", "Choose an option for Chef."),
            ("data.links", "Choose no more than 1."),
            ("data.badges", "Add at least one tag to badges."),
            ("data.keywords", "Use 100 characters or fewer."),
            ("data.price.en", "Enter a number."),
            ("data.note", "Enter text."),
            ("data.active", "Choose yes or no."),
            ("data.on", "Choose yes or no."),
            ("data.flags", "Choose yes or no."),
            ("data.code", "Enter a value for code."),
            ("data.count", "Enter a number."),
            ("stock", "Enter a whole number."),
            ("media.cover.en", "Add at least one item."),
        ]);

    for (stock, message) in [("2000000", "Enter 1000000 or less."), ("abc", "Enter a whole number.")] {
        let mut form = editor_form(&item, json!({ "lead": [first.id], "badges": ["new"], "code": "K-1" })).await;
        form["stock"] = json!(stock);
        app.put(format!("/admin/records/kit/{}", item.id))
            .json(form)
            .acting_as(&editor)
            .await
            .assert_invalid_messages(&[("stock", message)]);
    }

    app.get(format!("/admin/records/kit/{}/edit", item.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("fields", 12)
        .equals("fields.0.key", "lead")
        .missing("form.values.mystery")
        .equals("form.media.cover.en", json!([]));
}

#[laravel::test]
async fn saving_a_record_normalizes_loose_values_and_prefills_the_description(app: Application) {
    let notes = record_type(
        "notes",
        false,
        json!([
            { "key": "summary", "type": "textarea", "prefills": "description" },
            { "key": "tags", "type": "tags" },
            { "key": "codes", "type": "tags" },
            { "key": "flags", "type": "tags" },
            { "key": "count", "type": "number" },
            { "key": "extra", "type": "text" },
            { "key": "other", "type": "text" },
            { "key": "price", "type": "money", "translatable": true },
        ]),
    )
    .await;
    let editor = user_with("editor").await;
    let note = record(&notes, "Note", json!({})).await;

    app.put(format!("/admin/records/notes/{}", note.id))
        .json(
            editor_form(
                &note,
                json!({
                    "summary": "<p>Short summary</p>",
                    "tags": "a, b",
                    "codes": 5,
                    "flags": [1, true, false, null],
                    "count": 7,
                    "extra": {},
                    "other": [],
                    "price": { "en": "25,00 $" },
                }),
            )
            .await,
        )
        .from(&format!("/admin/records/notes/{}/edit", note.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    let note = Record::find(note.id).await.unwrap().unwrap();
    assert_eq!(
        note.data,
        Some(json!({
            "summary": "<p>Short summary</p>",
            "tags": ["a", "b"],
            "codes": ["5"],
            "flags": ["1"],
            "count": 7,
            "extra": null,
            "other": null,
            "price": { "en": "25.00" },
        }))
    );
    assert_eq!(note.translation("description").await.unwrap(), "Short summary");
}

#[laravel::test]
async fn prices_are_read_as_typed_and_words_are_refused(app: Application) {
    let mugs = record_type(
        "mugs",
        false,
        json!([{ "key": "price", "type": "money", "translatable": false }]),
    )
    .await;
    let editor = user_with("editor").await;
    let mug = record(&mugs, "Mug", json!({ "price": 12 })).await;

    for (typed, stored) in [
        ("25,00", json!(25)),
        ("1,200", json!(1200)),
        ("1,200.50", json!(1200.5)),
        ("1.200,50 €", json!(1200.5)),
        ("", Value::Null),
        ("CA$ 18.5", json!(18.5)),
    ] {
        let mug = Record::find(mug.id).await.unwrap().unwrap();
        app.put(format!("/admin/records/mugs/{}", mug.id))
            .json(editor_form(&mug, json!({ "price": typed })).await)
            .from(&format!("/admin/records/mugs/{}/edit", mug.id))
            .acting_as(&editor)
            .await
            .assert_redirect_back_without_errors();

        assert_eq!(
            Record::find(mug.id).await.unwrap().unwrap().data,
            Some(json!({ "price": stored })),
            "{typed}"
        );
    }

    let mug = Record::find(mug.id).await.unwrap().unwrap();
    app.put(format!("/admin/records/mugs/{}", mug.id))
        .json(editor_form(&mug, json!({ "price": "abc" })).await)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("data.price", "Enter a number.")]);
    assert_eq!(
        Record::find(mug.id).await.unwrap().unwrap().data,
        Some(json!({ "price": 18.5 }))
    );
}

#[laravel::test]
async fn scheduling_drafting_and_publishing_a_record_logs_each_change(app: Application) {
    let notes = record_type("notes", false, json!([])).await;
    let editor = user_with("editor").await;
    let note = record(&notes, "Note", json!({})).await;
    let save = async |changes: Value| {
        let note = Record::find(note.id).await.unwrap().unwrap();
        let mut form = editor_form(&note, json!({})).await;
        for (key, value) in changes.as_object().unwrap() {
            form[key] = value.clone();
        }
        app.put(format!("/admin/records/notes/{}", note.id))
            .json(form)
            .from(&format!("/admin/records/notes/{}/edit", note.id))
            .acting_as(&editor)
            .await
            .assert_redirect_back_without_errors();
    };

    save(json!({ "status": "scheduled", "published_at": "2099-01-01", "published_locales": ["en"] })).await;
    save(json!({ "status": "draft" })).await;
    save(json!({ "status": "published", "published_locales": ["en"] })).await;

    assert_eq!(
        events().await,
        vec!["record.scheduled", "record.unpublished", "record.published"]
    );
}

#[laravel::test]
async fn deleting_a_record_unlinks_single_and_loose_references(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let bundles = record_type(
        "bundles",
        false,
        json!([{ "key": "items", "type": "relationship", "record_type": "products" }]),
    )
    .await;
    let editor = user_with("editor").await;
    let mug = record(&products, "Mug", json!({})).await;
    let cap = record(&products, "Cap", json!({})).await;
    let single = record(&bundles, "Single", json!({ "items": mug.id, "note": "kept" })).await;
    let loose = record(
        &bundles,
        "Loose",
        json!({ "items": [mug.id, cap.id.to_string(), null] }),
    )
    .await;

    app.delete(format!("/admin/records/products/{}", mug.id))
        .from("/admin/records/products")
        .acting_as(&editor)
        .await;

    assert_eq!(
        Record::find(single.id).await.unwrap().unwrap().data,
        Some(json!({ "items": null, "note": "kept" }))
    );
    assert_eq!(
        Record::find(loose.id).await.unwrap().unwrap().data,
        Some(json!({ "items": [cap.id.to_string(), null] }))
    );
}

#[laravel::test]
async fn duplicating_an_untitled_record_copies_its_media(app: Application) {
    let products = record_type("products", false, json!([{ "key": "photo", "type": "photo" }])).await;
    let editor = user_with("editor").await;
    let source = record(&products, "", json!({})).await;
    let photo = Media::factory().create().await.unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &source)
        .for_(Mediable::media, &photo)
        .state(|item, _| item.role("photo").locale("en").position(3u16))
        .create()
        .await
        .unwrap();

    app.post(format!("/admin/records/products/{}/duplicate", source.id))
        .json(json!({ "title": "Copy" }))
        .acting_as(&editor)
        .await;

    let copy = Record::query().latest(Record::id).first().await.unwrap().unwrap();
    assert_ne!(copy.id, source.id);
    assert_eq!(copy.translation("title").await.unwrap(), "Copy");
    let copied = Mediable::query()
        .filter(Mediable::mediable_id.eq(copy.id) & Mediable::media_id.eq(photo.id))
        .get()
        .await
        .unwrap();
    assert_eq!(copied.len(), 1);
    assert_eq!((copied[0].role.as_deref(), copied[0].position), (Some("photo"), 3));
}

#[laravel::test]
async fn the_records_list_filters_translated_values_status_and_shows_thumbnails(app: Application) {
    let posters = record_type(
        "posters",
        false,
        json!([
            { "key": "mood", "type": "select", "label": { "en": "Mood" }, "translatable": true, "filterable": true, "options": ["calm", "loud"] },
            { "key": "photo", "type": "photo", "label": { "en": "Photo" } },
        ]),
    )
    .await;
    let editor = user_with("editor").await;
    let calm = record(&posters, "Calm", json!({ "mood": { "en": "calm" } })).await;
    let loud = record(&posters, "Loud", json!({ "mood": { "en": "loud" } })).await;
    content_actions::set_status(
        &mut Record::find(loud.id).await.unwrap().unwrap(),
        PublishingStatus::Draft,
    )
    .await
    .unwrap();
    let photo = Media::factory().create().await.unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &calm)
        .for_(Mediable::media, &photo)
        .state(|item, _| item.role("photo").locale("en"))
        .create()
        .await
        .unwrap();

    let filtered = app.get("/admin/records/posters?f[mood]=calm").acting_as(&editor).await;
    let page = filtered.assert_inertia();
    page.has_count("records.data", 1).equals("records.data.0.title", "Calm");
    let thumbnail = page
        .prop("records.data.0.thumbnail")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();
    assert!(thumbnail.contains("w=200"), "{thumbnail}");

    app.get("/admin/records/posters?status=draft")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("records.data", 1)
        .equals("records.data.0.title", "Loud")
        .equals("records.data.0.thumbnail", Value::Null);
}

#[laravel::test]
async fn the_records_list_sorts_by_last_update_both_ways(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let editor = user_with("editor").await;
    let mut older = record(&products, "Older", json!({})).await;
    record(&products, "Newer", json!({})).await;
    update!(older {
        updated_at: laravel::now() - 2.days()
    })
    .await
    .unwrap();

    app.get("/admin/records/products?sort=updated_at&direction=desc")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("records.data.0.title", "Newer")
        .equals("records.data.1.title", "Older");
    app.get("/admin/records/products?sort=updated_at&direction=asc")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("records.data.0.title", "Older");
}

#[laravel::test]
async fn the_record_editor_offers_custom_menus_and_draft_links(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let editor = user_with("editor").await;
    let mut lamp = record(&products, "Lamp", json!({})).await;
    content_actions::set_status(&mut lamp, PublishingStatus::Draft)
        .await
        .unwrap();
    settings::set(vec![(
        "menus".to_owned(),
        json!([{ "key": "header" }, { "key": "docs", "name": "Docs" }]),
    )])
    .await
    .unwrap();

    let response = app
        .get(format!("/admin/records/products/{}/edit", lamp.id))
        .acting_as(&editor)
        .await;
    let page = response.assert_inertia();
    page.equals("menus", json!([{ "key": "docs", "label": "Docs" }]));
    let link = page.prop("draft_links.en").unwrap().as_str().unwrap().to_owned();
    assert!(link.contains("/products/lamp?expires="), "{link}");
}

#[laravel::test]
async fn saving_a_record_refuses_a_stale_version_and_stores_blocks(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let editor = user_with("editor").await;
    let lamp = record(&products, "Lamp", json!({})).await;
    let mut stale = editor_form(&lamp, json!({})).await;
    stale["version"] = json!("outdated");

    app.put(format!("/admin/records/products/{}", lamp.id))
        .json(stale)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[(
            "version",
            "This was changed after you opened it. Reload to see the latest version.",
        )]);

    let mut form = editor_form(&lamp, json!({})).await;
    form["blocks"] = json!([{
        "id": null,
        "type": "rich-text",
        "content": { "heading": { "en": "Made to order" }, "body": { "en": "<p>Body</p>" } },
    }]);
    app.put(format!("/admin/records/products/{}", lamp.id))
        .json(form)
        .from(&format!("/admin/records/products/{}/edit", lamp.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    let blocks = Block::query()
        .filter(Block::blockable_id.eq(lamp.id) & Block::blockable_type.eq(MorphType::of::<Record>()))
        .get()
        .await
        .unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].r#type, "rich-text");
}

#[laravel::test]
async fn bulk_publishing_skips_live_items_and_categories_are_checked(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let editor = user_with("editor").await;
    let live = record(&products, "Live", json!({})).await;
    let mut draft = record(&products, "Draft", json!({})).await;
    content_actions::set_status(&mut draft, PublishingStatus::Draft)
        .await
        .unwrap();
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
    let ids = json!([live.id, draft.id]);

    let published = app
        .post("/admin/records/products/bulk")
        .json(json!({ "action": "publish", "ids": ids }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&published), "1 item published.");
    assert_eq!(
        Record::find(draft.id).await.unwrap().unwrap().status,
        ContentStatus::Published
    );

    let unpublish_one = app
        .post("/admin/records/products/bulk")
        .json(json!({ "action": "unpublish", "ids": [draft.id] }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&unpublish_one), "1 item unpublished.");
    let unpublished = app
        .post("/admin/records/products/bulk")
        .json(json!({ "action": "unpublish", "ids": ids }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&unpublished), "1 item unpublished.");

    app.post("/admin/records/products/bulk")
        .json(json!({ "action": "category", "ids": ids, "category_id": category.id + 99 }))
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("category_id", "Choose a category.")]);
    app.post("/admin/records/products/bulk")
        .json(json!({ "action": "category", "ids": [live.id], "category_id": category.id }))
        .acting_as(&editor)
        .await;
    let again = app
        .post("/admin/records/products/bulk")
        .json(json!({ "action": "category", "ids": ids, "category_id": category.id }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&again), "1 item added to Sale.");

    app.post("/admin/records/products/bulk")
        .json(json!({ "action": "archive", "ids": ids }))
        .acting_as(&editor)
        .await
        .assert_status(422);
}

#[laravel::test]
async fn admin_only_exports_skip_publishing_columns_and_list_categories(app: Application) {
    let leads = record_type("leads", true, json!([])).await;
    let editor = user_with("editor").await;
    let lead = record(&leads, "Ada", json!({})).await;
    let category = Category::factory().create().await.unwrap();
    create!(Translation {
        translatable_type: MorphType::of::<Category>(),
        translatable_id: category.id,
        locale: "en",
        key: "name",
        body: "Warm",
    })
    .await
    .unwrap();
    content_actions::add_to_category(&mut Record::find(lead.id).await.unwrap().unwrap(), category.id)
        .await
        .unwrap();

    let csv = app.get("/admin/records/leads/export").acting_as(&editor).await.text();
    let lines: Vec<&str> = csv.trim_end().split('\n').collect();

    assert_eq!(lines[0], "\u{feff}Title,Categories,\"Last updated\"");
    assert!(lines[1].starts_with("Ada,Warm,"), "{}", lines[1]);
}

#[laravel::test]
async fn a_preview_in_another_language_borrows_the_existing_title_row(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let chair = record(&shop, "Chair", json!({ "subtitle": { "en": "Oak" } })).await;
    update!(app::models::Locale::query().filter(app::models::Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;

    let url = open_record_preview(
        &app,
        &editor,
        &chair,
        json!({ "locale": "fr", "title": { "fr": "Chaise" } }),
    )
    .await;

    app.get(&url)
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_see("<title>Chaise");
    assert_eq!(chair.translation("title").await.unwrap(), "Chair");
}

#[laravel::test]
async fn adding_records_to_a_category_keeps_a_scheduled_one_scheduled(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let editor = user_with("editor").await;
    let mut soon = record(&products, "Soon", json!({})).await;
    let launch = laravel::now() + 7.days();
    update!(soon {
        published_at: launch.clone()
    })
    .await
    .unwrap();
    let category = Category::factory().create().await.unwrap();

    app.post("/admin/records/products/bulk")
        .json(json!({ "action": "category", "ids": [soon.id], "category_id": category.id }))
        .acting_as(&editor)
        .await
        .assert_redirect();

    let soon = Record::find(soon.id).await.unwrap().unwrap();
    assert_eq!(soon.computed_status(), PublishingStatus::Scheduled);
    assert_eq!(
        soon.published_at.map(|at| at.as_second()),
        Some(launch.timestamp().as_second())
    );
    assert_eq!(soon.category_ids().await.unwrap(), vec![category.id]);
}

#[laravel::test]
async fn the_records_list_shows_only_its_own_type(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let posts = record_type("posts", false, json!([])).await;
    let editor = user_with("editor").await;
    record(&products, "Mine", json!({})).await;
    record(&posts, "Theirs", json!({})).await;

    app.get("/admin/records/products")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("records.data", 1)
        .equals("records.data.0.title", "Mine");
    app.get("/admin/records/products?q=Theirs")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("records.data", 0);
}

#[laravel::test]
async fn saving_a_record_keeps_a_typed_seo_title_its_slug_prefix_and_its_layout(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let mut shoe = record(&shop, "Shoe", json!({ "subtitle": { "en": "Old" } })).await;
    update!(shoe {
        metadata: Some(json!({ "members_only": true, "custom": "keep" }))
    })
    .await
    .unwrap();
    let shoe = Record::find(shoe.id).await.unwrap().unwrap();
    let mut form = editor_form(&shoe, json!({ "subtitle": { "en": "Fall Sneakers" } })).await;
    form["title"] = json!({ "en": "Custom SEO Title" });
    form["slugs"] = json!({ "en": "slugged" });
    form["status"] = json!("published");
    form["published_locales"] = json!(["en"]);
    form["members_only"] = json!(true);
    form["layout"] = json!({ "hideHeader": false, "hideFooter": true });

    app.put(format!("/admin/records/shop/{}", shoe.id))
        .json(form)
        .from(&format!("/admin/records/shop/{}/edit", shoe.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    let shoe = Record::find(shoe.id).await.unwrap().unwrap();
    assert_eq!(shoe.translation("title").await.unwrap(), "Custom SEO Title");
    assert_eq!(shoe.slug().await.unwrap(), "slugged");
    let metadata = shoe.metadata.clone().unwrap();
    assert_eq!(metadata["members_only"], true);
    assert_eq!(metadata["layout"]["hideFooter"], true);
    assert_eq!(metadata["custom"], "keep");
    app.get("/admin/records/shop")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("records.data.0.url", "/shop/slugged");
}

#[laravel::test]
async fn emptying_the_stock_field_stops_tracking_stock(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let mut chair = record(&shop, "Chair", json!({ "subtitle": { "en": "Oak" } })).await;
    update!(chair { stock: Some(4) }).await.unwrap();
    let mut form = editor_form(&chair, json!({ "subtitle": { "en": "Oak" } })).await;
    form["loaded_stock"] = json!(4);

    app.put(format!("/admin/records/shop/{}", chair.id))
        .json(form)
        .from(&format!("/admin/records/shop/{}/edit", chair.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(Record::find(chair.id).await.unwrap().unwrap().stock, None);
}

#[laravel::test]
async fn every_record_save_checks_the_edit_and_category_abilities_again(app: Application) {
    let shop = shop_type().await;
    let mut role = create!(Role::factory() {
        key: "shop-editor",
        name: "Shop editor",
        abilities: laravel::db::Json(vec!["records.shop.view".to_owned(), "records.shop.edit".to_owned()]),
    })
    .await
    .unwrap();
    let clerk = create!(User::factory().role(&role) {}).await.unwrap();
    let chair = record(&shop, "Chair", json!({ "subtitle": { "en": "Oak" } })).await;
    let mut form = editor_form(&chair, json!({ "subtitle": { "en": "Oak" } })).await;
    form["new_categories"] = json!(["Sneaky"]);

    app.put(format!("/admin/records/shop/{}", chair.id))
        .json(form.clone())
        .acting_as(&clerk)
        .await
        .assert_invalid_messages(&[("categories", "You don’t have permission to create categories.")]);
    assert_eq!(Category::query().count().await.unwrap(), 0);

    update!(role {
        abilities: laravel::db::Json(vec!["records.shop.view".to_owned()])
    })
    .await
    .unwrap();
    app.put(format!("/admin/records/shop/{}", chair.id))
        .json(form)
        .acting_as(&clerk)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn the_record_editor_keeps_an_active_language_and_refuses_records_of_another_type(app: Application) {
    laravel::model::update!(app::models::Locale::query().filter(app::models::Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    let products = record_type("products", false, json!([])).await;
    let bundles = record_type("bundles", false, json!([])).await;
    let editor = user_with("editor").await;
    let mug = record(&products, "Mug", json!({})).await;
    let set = record(&bundles, "Set", json!({})).await;

    app.get(format!("/admin/records/products/{}/edit?locale=fr", mug.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("locale", "fr");
    app.get(format!("/admin/records/products/{}/edit?locale=ro", mug.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("locale", "en");

    app.get(format!("/admin/records/products/{}/edit", set.id))
        .acting_as(&editor)
        .await
        .assert_not_found();
    app.put(format!("/admin/records/products/{}", set.id))
        .json(editor_form(&set, json!({})).await)
        .acting_as(&editor)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn record_slugs_refuse_slashes_and_odd_characters(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let editor = user_with("editor").await;
    let mug = record(&products, "Mug", json!({})).await;

    for slug in ["a/b", "Bad Slug!"] {
        let mut form = editor_form(&mug, json!({})).await;
        form["slugs"] = json!({ "en": slug });
        app.put(format!("/admin/records/products/{}", mug.id))
            .json(form)
            .acting_as(&editor)
            .await
            .assert_invalid(&["slugs.en"]);
    }
    assert_eq!(mug.slug().await.unwrap(), "mug");
}

#[laravel::test]
async fn saving_a_record_links_chosen_and_new_categories_and_saves_its_layout(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let developer = user_with("developer").await;
    let mug = record(&products, "Mug", json!({})).await;
    let wall = Media::factory()
        .state(|media, _| media.source("media/wall.jpg").width(1600u32))
        .create()
        .await
        .unwrap();
    let news = Category::factory().create().await.unwrap();
    let mut form = editor_form(&mug, json!({})).await;
    form["categories"] = json!([news.id]);
    form["new_categories"] = json!(["Team"]);
    form["layout"] = json!({
        "hideHeader": true,
        "hideFooter": false,
        "backgroundColor": "#001122",
        "backgroundImage": { "id": wall.id },
        "backgroundFixed": true,
        "customCss": ".mug { color: red; }",
        "structuredData": "",
        "sidebar": { "menus": [] },
    });

    app.put(format!("/admin/records/products/{}", mug.id))
        .json(form)
        .from(&format!("/admin/records/products/{}/edit", mug.id))
        .acting_as(&developer)
        .await
        .assert_redirect_back_without_errors();

    let team = Category::query()
        .filter(Category::id.ne(news.id))
        .first()
        .await
        .unwrap()
        .unwrap();
    let mut linked = mug.category_ids().await.unwrap();
    linked.sort_unstable();
    assert_eq!(linked, [news.id, team.id]);
    let saved = Record::find(mug.id).await.unwrap().unwrap();
    let layout = saved.resolved_layout();
    assert!(layout.hide_header && !layout.hide_footer && layout.background_fixed);
    assert_eq!(layout.background_color.as_deref(), Some("#001122"));
    assert!(layout.background_image.unwrap().contains("/media/wall.jpg"));
    assert_eq!(layout.custom_css, ".mug { color: red; }");

    let mut expected = vec![news.id, team.id];
    expected.sort_unstable();
    app.get(format!("/admin/records/products/{}/edit", mug.id))
        .acting_as(&developer)
        .await
        .assert_inertia()
        .satisfies::<Vec<i64>>("form.categories", move |mut categories| {
            categories.sort_unstable();
            categories == expected
        });
}

#[laravel::test]
async fn stock_is_ignored_on_a_type_that_does_not_sell(app: Application) {
    let notes = record_type("notes", false, json!([])).await;
    let editor = user_with("editor").await;
    let note = record(&notes, "Note", json!({})).await;

    app.put(format!("/admin/records/notes/{}", note.id))
        .json(with_stock(editor_form(&note, json!({})).await, "9"))
        .from(&format!("/admin/records/notes/{}/edit", note.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(Record::find(note.id).await.unwrap().unwrap().stock, None);
}

#[laravel::test]
async fn the_records_list_combines_field_filters_status_and_search(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let editor = user_with("editor").await;
    record(&products, "Sold Live", json!({ "featured": true })).await;
    record(&products, "Sold Plain", json!({ "featured": false })).await;
    record(&products, "Kept Live", json!({ "featured": true })).await;
    let draft = record(&products, "Sold Draft", json!({ "featured": true })).await;
    update!(Record::query().filter(Record::id.eq(draft.id)) { status: ContentStatus::Draft })
        .await
        .unwrap();

    app.get("/admin/records/products?f[featured]=1&status=published&q=sold")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("records.data", 1)
        .equals("records.data.0.title", "Sold Live");
}

#[laravel::test]
async fn the_record_editor_saves_members_only_and_offers_it_only_while_sign_ups_are_on(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let editor = user_with("editor").await;
    let mug = record(&products, "Mug", json!({})).await;
    let edit = format!("/admin/records/products/{}/edit", mug.id);

    app.get(&edit)
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("members", false);
    app::services::settings::set([("allow_registration".to_owned(), json!(true))])
        .await
        .unwrap();
    app.get(&edit)
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("members", true);

    let mut form = editor_form(&mug, json!({})).await;
    form["members_only"] = json!(true);
    app.put(format!("/admin/records/products/{}", mug.id))
        .json(form)
        .from(&edit)
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(
        Record::find(mug.id).await.unwrap().unwrap().metadata.unwrap()["members_only"],
        true
    );
    app.get(&edit)
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.members_only", true);
}

#[laravel::test]
async fn linked_records_are_saved_once_each_in_the_order_chosen(app: Application) {
    let products = record_type("products", false, json!([])).await;
    let bundles = record_type(
        "bundles",
        false,
        json!([{ "key": "items", "type": "relationship", "record_type": "products", "multiple": true }]),
    )
    .await;
    let editor = user_with("editor").await;
    let mug = record(&products, "Mug", json!({})).await;
    let cap = record(&products, "Cap", json!({})).await;
    let bundle = record(&bundles, "Starter", json!({})).await;

    app.put(format!("/admin/records/bundles/{}", bundle.id))
        .json(editor_form(&bundle, json!({ "items": [cap.id, mug.id, cap.id] })).await)
        .from(&format!("/admin/records/bundles/{}/edit", bundle.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(
        Record::find(bundle.id).await.unwrap().unwrap().data.unwrap()["items"],
        json!([cap.id, mug.id])
    );
}

async fn named_category(name: &str) -> Category {
    let category = Category::factory().create().await.unwrap();
    create!(Translation {
        translatable_type: MorphType::of::<Category>(),
        translatable_id: category.id,
        locale: "en",
        key: "name",
        body: name,
    })
    .await
    .unwrap();

    category
}

#[laravel::test]
async fn new_records_and_duplicates_live_under_the_type_prefix_with_everything_copied(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let editor = user_with("editor").await;

    app.post("/admin/records/products")
        .json(json!({ "title": "Bottle" }))
        .acting_as(&editor)
        .await;
    let bottle = Record::query().latest(Record::id).first().await.unwrap().unwrap();
    let slug = app::models::Slug::query()
        .filter(app::models::Slug::sluggable_id.eq(bottle.id))
        .filter(app::models::Slug::sluggable_type.eq(Record::sluggable()))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(slug.base_path, "products");
    assert_eq!(bottle.metadata, Some(json!({ "published_locales": ["en"] })));

    let source = record(&products, "Mug", json!({ "sku": "B-200" })).await;
    let mut source = Record::find(source.id).await.unwrap().unwrap();
    update!(source {
        metadata: Some(json!({ "noindex": true, "published_locales": ["en"] }))
    })
    .await
    .unwrap();
    source
        .store_translations(&BTreeMap::from([(
            "description".to_owned(),
            BTreeMap::from([("en".to_owned(), "Stoneware".to_owned())]),
        )]))
        .await
        .unwrap();
    create!(Block {
        blockable_type: Record::blockable(),
        blockable_id: source.id,
        r#type: "rich-text",
        position: 0,
        content: Some(json!({})),
    })
    .await
    .unwrap();
    let photo = Media::factory().create().await.unwrap();
    create!(Mediable {
        media_id: photo.id,
        mediable_type: Record::media_owner(),
        mediable_id: source.id,
        locale: "en",
        role: Some("gallery".to_owned()),
    })
    .await
    .unwrap();
    let sale = named_category("Sale").await;
    source.attach_categories(&[sale.id]).await.unwrap();

    app.post(format!("/admin/records/products/{}/duplicate", source.id))
        .json(json!({ "title": "Mug 2" }))
        .acting_as(&editor)
        .await;
    let copy = Record::query().latest(Record::id).first().await.unwrap().unwrap();

    assert_eq!(
        copy.metadata,
        Some(json!({ "noindex": true, "published_locales": ["en"] }))
    );
    assert_eq!(copy.translation("description").await.unwrap(), "Stoneware");
    assert!(copy.published_at.is_none());
    assert_eq!(Block::query().filter(copy.block_owner()).count().await.unwrap(), 1);
    assert_eq!(copy.mediable_rows().await.unwrap().len(), 1);
    assert_eq!(copy.category_ids().await.unwrap(), vec![sale.id]);
    assert_eq!(copy.slug().await.unwrap(), "mug-2");
    let source = Record::find(source.id).await.unwrap().unwrap();
    assert_eq!(source.status, ContentStatus::Published);
}

#[laravel::test]
async fn saving_a_record_replaces_its_categories(app: Application) {
    let products = record_type("products", false, product_fields()).await;
    let editor = user_with("editor").await;
    let mug = record(&products, "Mug", json!({})).await;
    let sale = named_category("Sale").await;
    let new = named_category("New").await;
    mug.attach_categories(&[sale.id, new.id]).await.unwrap();

    let mut form = editor_form(&mug, json!({})).await;
    form["categories"] = json!([new.id]);
    app.put(format!("/admin/records/products/{}", mug.id))
        .json(form)
        .from(&format!("/admin/records/products/{}/edit", mug.id))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(
        Record::find(mug.id)
            .await
            .unwrap()
            .unwrap()
            .category_ids()
            .await
            .unwrap(),
        vec![new.id]
    );
}

#[laravel::test]
async fn renaming_a_live_record_redirects_only_when_the_type_has_record_pages(app: Application) {
    let guides = record_type("guides", false, json!([])).await;
    let notes = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("notes".to_owned())
                .slug_prefix("notes".to_owned())
                .has_detail_page(false)
        })
        .create()
        .await
        .unwrap();
    let editor = user_with("editor").await;
    let guide = record(&guides, "First steps", json!({})).await;
    let note = record(&notes, "Memo", json!({})).await;

    for (prefix, item, slug) in [("guides", &guide, "getting-started"), ("notes", &note, "reminder")] {
        let mut form = editor_form(item, json!({})).await;
        form["status"] = json!("published");
        form["published_locales"] = json!(["en"]);
        form["slugs"] = json!({ "en": slug });
        app.put(format!("/admin/records/{prefix}/{}", item.id))
            .json(form)
            .from(&format!("/admin/records/{prefix}/{}/edit", item.id))
            .acting_as(&editor)
            .await
            .assert_redirect_back_without_errors();
    }

    let redirects: Vec<(String, String)> = app::models::Redirect::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|redirect| (redirect.from, redirect.to))
        .collect();
    assert_eq!(
        redirects,
        [("/guides/first-steps".to_owned(), "/guides/getting-started".to_owned())]
    );
}

#[laravel::test]
async fn a_price_below_zero_is_refused(app: Application) {
    let shop = shop_type().await;
    let editor = user_with("editor").await;
    let chair = record(&shop, "Chair", json!({})).await;

    for (price, refused) in [(json!("-5"), true), (json!(-0.01), true), (json!("0"), false)] {
        let form = editor_form(&chair, json!({ "subtitle": { "en": "Oak" }, "price": price })).await;
        let response = app
            .put(format!("/admin/records/shop/{}", chair.id))
            .json(form)
            .acting_as(&editor)
            .await;

        if refused {
            response.assert_invalid_messages(&[("data.price", "Enter 0 or more.")]);
        } else {
            response.assert_valid(&["data.price"]);
        }
    }
}
