use app::models::{FieldPlacement, RecordType};
use app::services::{record_type_editor, record_types};
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

fn map(values: Value) -> Map<String, Value> {
    values.as_object().cloned().unwrap()
}

fn messages(error: &laravel::Error) -> Value {
    error
        .downcast_ref::<InvalidInput>()
        .map(|errors| json!(errors.errors()))
        .unwrap()
}

fn keys(record_type: &RecordType) -> Vec<String> {
    record_type
        .field_list()
        .iter()
        .map(|field| field["key"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[laravel::test]
async fn a_content_type_is_added_from_the_fields_it_needs(_app: Application) {
    let first = record_type_editor::add(&map(json!({ "name": "Team Member", "slug_prefix": "team" })))
        .await
        .unwrap();
    assert_eq!(first.key, "team_member");
    assert_eq!(first.icon, "rectangle-stack");
    assert!(first.has_detail_page);

    let course = record_type_editor::add(&map(json!({
        "name": "Course",
        "slug_prefix": "courses",
        "icon": "book-open",
        "fields": [
            { "key": "body", "type": "rich-text", "label": "Body" },
            { "key": "level", "type": "select", "label": "Level", "options": ["Beginner", "Advanced"], "translatable": false },
            { "key": "related", "type": "relationship", "label": "Related", "record_type": "course" },
        ],
    })))
    .await
    .unwrap();

    assert!(course.position > first.position);
    assert_eq!(course.icon, "book-open");
    let fields = course.field_list();
    assert_eq!(fields[0]["label"], json!({ "en": "Body" }));
    assert_eq!(fields[0]["placement"], FieldPlacement::Main.value());
    assert_eq!(fields[0]["translatable"], true);
    assert_eq!(fields[1]["options"], json!(["Beginner", "Advanced"]));
    assert_eq!(fields[1]["placement"], FieldPlacement::Sidebar.value());
    assert_eq!(fields[1]["translatable"], false);
    assert_eq!(fields[2]["record_type"], "course");
}

#[laravel::test]
async fn an_added_content_type_is_checked_like_in_the_admin(_app: Application) {
    record_type_editor::add(&map(json!({ "name": "Course", "slug_prefix": "courses" })))
        .await
        .unwrap();

    let error = record_type_editor::add(&map(json!({
        "name": "course",
        "slug_prefix": "courses",
        "fields": [
            { "key": "title", "type": "text", "label": "Title" },
            { "key": "teacher", "type": "relationship", "label": "Teacher", "record_type": "teacher" },
            { "key": "room", "type": "rooms", "label": "Room" },
        ],
    })))
    .await
    .unwrap_err();

    assert_eq!(
        messages(&error),
        json!({
            "type.name": ["You already have a content type called “course”."],
            "type.slug_prefix": ["That web address is already in use."],
            "type.fields.0.key": ["That field key is reserved. Choose another."],
            "type.fields.1.record_type": ["Choose a saved content type to link to."],
            "type.fields.2.type": ["Choose a type."],
        })
    );
    assert_eq!(RecordType::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn changing_a_content_type_leaves_out_what_is_not_given(_app: Application) {
    let mut course = record_type_editor::add(&map(json!({
        "name": "Course",
        "slug_prefix": "courses",
        "breadcrumbs": true,
        "translations": { "fr": "Cours" },
        "fields": [{ "key": "notes", "type": "text", "label": "Notes", "placement": "main" }],
    })))
    .await
    .unwrap();
    let mut fields = course.fields.clone().unwrap();
    fields[0]["label"]["fr"] = json!("Remarques");
    update!(course {
        fields: Some(fields.clone())
    })
    .await
    .unwrap();

    let renamed = record_type_editor::change(course, &map(json!({ "name": "Class", "key": "other" })))
        .await
        .unwrap();
    assert_eq!(renamed.name, "Class");
    assert_eq!(renamed.key, "course");
    assert!(renamed.breadcrumbs);
    assert_eq!(renamed.fields, Some(fields));
    assert_eq!(
        record_types::name_translations(renamed.id).await.unwrap()["fr"],
        "Cours"
    );

    let relabelled = record_type_editor::change(
        renamed,
        &map(json!({
            "fields": [
                { "key": "notes", "type": "text", "label": "Remarks" },
                { "key": "room", "type": "text", "label": "Room" },
            ],
        })),
    )
    .await
    .unwrap();
    let fields = relabelled.field_list();
    assert_eq!(fields[0]["label"], json!({ "en": "Remarks", "fr": "Remarques" }));
    assert_eq!(fields[0]["placement"], "main");
    assert_eq!(fields[1]["label"], json!({ "en": "Room" }));
    assert_eq!(fields[1]["placement"], "sidebar");

    let sellable = record_type_editor::change(relabelled, &map(json!({ "sellable": true })))
        .await
        .unwrap();
    let keys = keys(&sellable);
    assert_eq!(keys[..2], ["notes", "room"]);
    assert!(keys.contains(&"current_price".to_owned()), "{keys:?}");
}
