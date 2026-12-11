use std::collections::BTreeMap;

use app::models::{HasTranslations, Page, Role, User};
use app::services::categories;
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { name: format!("A {key}") })
        .await
        .unwrap()
}

fn labels(items: &[Value]) -> Vec<String> {
    items
        .iter()
        .map(|item| item["label"].as_str().unwrap().to_owned())
        .collect()
}

fn group<'a>(body: &'a Value, heading: &str) -> Option<&'a Vec<Value>> {
    body["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["heading"] == heading)
        .and_then(|group| group["items"].as_array())
}

#[laravel::test]
async fn the_sidebar_follows_the_role(app: Application) {
    let editor = user_with("editor").await;
    let owner = user_with("owner").await;
    let developer = user_with("developer").await;

    app.get("/admin/settings/roles")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("admin.user.email", owner.email.as_str())
        .satisfies::<Vec<Value>>("admin.items", |items| {
            let labels = labels(&items);
            ["Dashboard", "Users", "Pages", "Media", "Redirects"]
                .iter()
                .all(|label| labels.contains(&(*label).to_owned()))
        })
        .satisfies::<Vec<Value>>("admin.settings", |sections| {
            let keys: Vec<&str> = sections
                .iter()
                .map(|section| section["key"].as_str().unwrap())
                .collect();
            keys == ["site", "design", "content", "integrations", "team", "system"]
                && sections[4]["tabs"].as_array().unwrap().len() == 2
        });

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| {
            let labels = labels(&items);
            labels.contains(&"Pages".to_owned()) && !labels.contains(&"Users".to_owned())
        })
        .has_count("admin.settings", 0);

    app.get("/admin")
        .acting_as(&developer)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.settings", |sections| {
            sections.last().is_some_and(|section| section["key"] == "developer")
        });
}

#[laravel::test]
async fn search_finds_what_the_user_may_open(app: Application) {
    let page = Page::factory()
        .published()
        .state(|page, _| page.metadata(Some(json!({ "published_locales": ["en"] }))))
        .create()
        .await
        .unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Pricing plans".to_owned())]),
    )]))
    .await
    .unwrap();
    let owner = user_with("owner").await;
    let editor = user_with("editor").await;

    let found = app.get("/admin/search?q=pricing").acting_as(&editor).await.json();
    let pages = group(&found, "Pages").unwrap();
    assert_eq!(pages[0]["label"], "Pricing plans");
    assert_eq!(pages[0]["description"], "Published");
    assert_eq!(pages[0]["url"], format!("/admin/pages/{}/edit", page.id));

    let people = app.get("/admin/search?q=owner").acting_as(&editor).await.json();
    assert!(group(&people, "Users").is_none());

    let people = app.get("/admin/search?q=owner").acting_as(&owner).await.json();
    assert_eq!(
        group(&people, "Users").unwrap()[0]["url"],
        format!("/admin/users/{}/edit", owner.id)
    );

    let places = app.get("/admin/search?q=permissions").acting_as(&owner).await.json();
    assert_eq!(labels(group(&places, "Go to").unwrap()), ["Roles"]);

    let places = app.get("/admin/search?q=permissions").acting_as(&editor).await.json();
    assert!(group(&places, "Go to").is_none());

    let everything = app.get("/admin/search").acting_as(&editor).await.json();
    assert_eq!(everything["groups"].as_array().unwrap().len(), 2);
    let actions = group(&everything, "Actions").unwrap();
    assert!(actions.iter().any(|action| action["url"] == "/admin/pages#add-new"));
    assert!(actions.iter().any(|action| action["url"] == "#media"));
    assert!(!actions.iter().any(|action| action["url"] == "/admin/users#add-new"));

    let for_owner = app.get("/admin/search?q=new%20user").acting_as(&owner).await.json();
    assert_eq!(labels(group(&for_owner, "Actions").unwrap()), ["New user"]);
}

#[laravel::test]
async fn search_finds_categories_by_name(app: Application) {
    let category = categories::create(&BTreeMap::from([("en".to_owned(), "Sourdough breads".to_owned())]))
        .await
        .unwrap();
    categories::create(&BTreeMap::from([("en".to_owned(), "Pastries".to_owned())]))
        .await
        .unwrap();
    let editor = user_with("editor").await;
    let pages_only = Role::factory()
        .state(|role, _| role.abilities(Json(vec!["pages.view".to_owned()])))
        .create()
        .await
        .unwrap();
    let writer = create!(User::factory().role(&pages_only) {}).await.unwrap();

    let found = app.get("/admin/search?q=sourdough").acting_as(&editor).await.json();
    let items = group(&found, "Categories").unwrap();
    assert_eq!(labels(items), ["Sourdough breads"]);
    assert_eq!(items[0]["description"], "Category");
    assert_eq!(items[0]["url"], format!("/admin/categories/{}/edit", category.id));

    let hidden = app.get("/admin/search?q=sourdough").acting_as(&writer).await.json();
    assert!(group(&hidden, "Categories").is_none());
}
