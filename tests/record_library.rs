use std::collections::BTreeMap;

use app::models::{ContentStatus, HasSlugs, HasTranslations, Media, Mediable, Record, RecordType, Role, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

async fn user_with_abilities(abilities: &[&str]) -> User {
    let abilities: Vec<String> = abilities.iter().map(|ability| (*ability).to_owned()).collect();
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(abilities.clone())))
        .create()
        .await
        .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn record_type(key: &str, admin_only: bool) -> RecordType {
    let key = key.to_owned();

    RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .key(key.clone())
                .slug_prefix(key.clone())
                .name("Books".to_owned())
                .admin_only(admin_only)
                .has_detail_page(!admin_only)
                .fields(Some(json!([
                    { "key": "author", "type": "text", "label": { "en": "Author" }, "column": true, "searchable": true },
                ])))
        })
        .create()
        .await
        .unwrap()
}

async fn record(record_type: &RecordType, title: &str, author: &str) -> Record {
    let data = json!({ "author": author });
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

fn titles(response: &Value) -> Vec<String> {
    response["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap().to_owned())
        .collect()
}

#[laravel::test]
async fn the_library_lists_searches_and_pages_records_by_title(app: Application) {
    let books = record_type("books", false).await;
    let staff = user_with_abilities(&["records.books.view"]).await;
    let dune = record(&books, "Dune", "Herbert").await;
    let emma = record(&books, "Emma", "Austen").await;
    let ada = record(&books, "Ada", "Nabokov").await;

    let all = app
        .get(format!("/admin/record-library?type={}", books.id))
        .acting_as(&staff)
        .await;
    all.assert_ok();
    assert_eq!(titles(&all.json()), vec!["Ada", "Dune", "Emma"]);
    assert_eq!(all.json()["name"], json!("Books"));
    assert_eq!(all.json()["has_more"], json!(false));
    assert_eq!(all.json()["items"][1]["id"], json!(dune.id.to_string()));
    assert_eq!(all.json()["items"][1]["details"], json!("Herbert"));
    assert_eq!(all.json()["items"][1]["status"]["label"], json!("Published"));

    let search = app
        .get(format!("/admin/record-library?type={}&search=austen", books.id))
        .acting_as(&staff)
        .await;
    assert_eq!(titles(&search.json()), vec!["Emma"]);

    let excluded = app
        .get(format!("/admin/record-library?type={}&exclude={}", books.id, ada.id))
        .acting_as(&staff)
        .await;
    assert_eq!(titles(&excluded.json()), vec!["Dune", "Emma"]);

    let chosen = app
        .get(format!(
            "/admin/record-library?type={}&ids={},{},999999",
            books.id, emma.id, ada.id
        ))
        .acting_as(&staff)
        .await;
    assert_eq!(titles(&chosen.json()), vec!["Emma", "Ada"]);

    for index in 0..20 {
        record(&books, &format!("Zed {index:02}"), "").await;
    }
    let first = app
        .get(format!("/admin/record-library?type={}", books.id))
        .acting_as(&staff)
        .await;
    assert_eq!(first.json()["items"].as_array().unwrap().len(), 20);
    assert_eq!(first.json()["has_more"], json!(true));
    let rest = app
        .get(format!("/admin/record-library?type={}&offset=20", books.id))
        .acting_as(&staff)
        .await;
    assert_eq!(rest.json()["items"].as_array().unwrap().len(), 3);
    assert_eq!(rest.json()["has_more"], json!(false));
}

#[laravel::test]
async fn page_editors_see_public_types_but_not_admin_only_ones(app: Application) {
    let books = record_type("books", false).await;
    let notes = record_type("notes", true).await;
    record(&books, "Dune", "Herbert").await;
    let page_editor = user_with_abilities(&["pages.edit"]).await;
    let nobody = user_with_abilities(&["users.view"]).await;

    app.get(format!("/admin/record-library?type={}", books.id))
        .acting_as(&page_editor)
        .await
        .assert_ok();
    app.get(format!("/admin/record-library?type={}", notes.id))
        .acting_as(&page_editor)
        .await
        .assert_forbidden();
    app.get(format!("/admin/record-library?type={}", books.id))
        .acting_as(&nobody)
        .await
        .assert_forbidden();
    app.get("/admin/record-library?type=999999")
        .acting_as(&page_editor)
        .await
        .assert_not_found();
}

#[laravel::test]
async fn types_with_a_photo_field_show_a_thumbnail(app: Application) {
    let posters = RecordType::factory()
        .state(|record_type, _| {
            record_type.key("posters".to_owned()).fields(Some(json!([
                { "key": "photo", "type": "photo", "label": { "en": "Photo" } },
            ])))
        })
        .create()
        .await
        .unwrap();
    let staff = user_with_abilities(&["records.posters.view"]).await;
    let framed = record(&posters, "Framed", "").await;
    record(&posters, "Bare", "").await;
    let photo = Media::factory().create().await.unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &framed)
        .for_(Mediable::media, &photo)
        .state(|item, _| item.role("photo").locale("en"))
        .create()
        .await
        .unwrap();

    let listed = app
        .get(format!("/admin/record-library?type={}", posters.id))
        .acting_as(&staff)
        .await
        .json();

    assert_eq!(titles(&listed), vec!["Bare", "Framed"]);
    assert_eq!(listed["items"][0]["thumbnail"], Value::Null);
    assert!(listed["items"][1]["thumbnail"].as_str().unwrap().contains("w=200"));
}

#[laravel::test]
async fn chosen_ids_from_another_type_are_left_out(app: Application) {
    let books = record_type("books", false).await;
    let notes = record_type("notes", false).await;
    let staff = user_with_abilities(&["records.books.view", "records.notes.view"]).await;
    let dune = record(&books, "Dune", "Herbert").await;
    let memo = record(&notes, "Memo", "").await;

    let chosen = app
        .get(format!(
            "/admin/record-library?type={}&ids={},{}",
            books.id, dune.id, memo.id
        ))
        .acting_as(&staff)
        .await;

    assert_eq!(titles(&chosen.json()), vec!["Dune"]);
}
