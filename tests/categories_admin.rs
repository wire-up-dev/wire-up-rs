use std::collections::BTreeMap;

use app::localization;
use app::models::{Activity, Category, HasCategories, Locale, Page, Role, Translation, User};
use app::services::categories;
use laravel::db::{self, Json, col};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

async fn user_with_abilities(abilities: &[&str]) -> User {
    let abilities: Vec<String> = abilities.iter().map(|ability| (*ability).to_owned()).collect();
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(abilities.clone())))
        .create()
        .await
        .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn category(name: &str) -> Category {
    categories::create(&BTreeMap::from([("en".to_owned(), name.to_owned())]))
        .await
        .unwrap()
}

async fn events() -> Vec<String> {
    Activity::query()
        .order_by(Activity::id.asc())
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect()
}

#[laravel::test]
async fn the_category_list_searches_sorts_and_counts_usage(app: Application) {
    let viewer = user_with_abilities(&["categories.view"]).await;
    let outsider = user_with_abilities(&["pages.view"]).await;
    let news = category("News").await;
    category("Events").await;
    category("Archive").await;
    let page = Page::factory().create().await.unwrap();
    let other = Page::factory().create().await.unwrap();
    page.attach_categories(&[news.id]).await.unwrap();
    other.attach_categories(&[news.id]).await.unwrap();

    app.get("/admin/categories")
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    app.get("/admin/categories?sort=name&direction=asc")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Categories/Index")
        .has_count("categories.data", 3)
        .equals("categories.data.0.name", "Archive")
        .equals("categories.data.2.name", "News")
        .equals("categories.data.2.used", 2)
        .equals("can", json!({ "create": false, "edit": false, "delete": false }));

    app.get("/admin/categories?q=ven")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .has_count("categories.data", 1)
        .equals("categories.data.0.name", "Events");
}

#[laravel::test]
async fn editors_create_rename_and_delete_categories(app: Application) {
    let editor = user_with_abilities(&[
        "categories.view",
        "categories.create",
        "categories.edit",
        "categories.delete",
    ])
    .await;
    let viewer = user_with_abilities(&["categories.view"]).await;
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;

    app.post("/admin/categories")
        .acting_as(&viewer)
        .form([("name", "News")])
        .await
        .assert_forbidden();
    app.post("/admin/categories")
        .acting_as(&editor)
        .from("/admin/categories")
        .form([("name", "")])
        .await
        .assert_invalid_messages(&[("name", "The name field is required.")]);

    let created = app
        .post("/admin/categories")
        .acting_as(&editor)
        .form([("name", " News ")])
        .await;
    let news = Category::query().first().await.unwrap().unwrap();
    created.assert_redirect_to(format!("/admin/categories/{}/edit", news.id));

    app.get(format!("/admin/categories/{}/edit", news.id))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Categories/Edit")
        .equals("category.name", "News")
        .equals("names", json!({ "en": "News", "fr": "" }));
    app.get(format!("/admin/categories/{}/edit", news.id))
        .acting_as(&viewer)
        .await
        .assert_forbidden();

    app.put(format!("/admin/categories/{}", news.id))
        .acting_as(&editor)
        .from(&format!("/admin/categories/{}/edit", news.id))
        .json(json!({ "name": { "en": "", "fr": "Actualités" } }))
        .await
        .assert_invalid_messages(&[("name.en", "The name field is required.")]);

    let saved = app
        .put(format!("/admin/categories/{}", news.id))
        .acting_as(&editor)
        .from(&format!("/admin/categories/{}/edit", news.id))
        .json(json!({ "name": { "en": "News", "fr": "Actualités" } }))
        .await;
    saved.assert_redirect_to(format!("/admin/categories/{}/edit", news.id));
    assert_eq!(saved.session("toast").unwrap()["text"], "Changes saved.");
    assert_eq!(
        categories::names(news.id).await.unwrap(),
        BTreeMap::from([
            ("en".to_owned(), "News".to_owned()),
            ("fr".to_owned(), "Actualités".to_owned())
        ])
    );

    app.put(format!("/admin/categories/{}", news.id))
        .acting_as(&editor)
        .from(&format!("/admin/categories/{}/edit", news.id))
        .json(json!({ "name": { "en": "News", "fr": "Actualités" } }))
        .await
        .assert_redirect_to(format!("/admin/categories/{}/edit", news.id));

    let page = Page::factory().create().await.unwrap();
    page.attach_categories(&[news.id]).await.unwrap();

    app.delete(format!("/admin/categories/{}", news.id))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    let deleted = app
        .delete(format!("/admin/categories/{}", news.id))
        .acting_as(&editor)
        .from("/admin/categories")
        .await;
    deleted.assert_redirect_to("/admin/categories");
    assert_eq!(deleted.session("toast").unwrap()["text"], "“News” deleted.");

    assert_eq!(Category::query().count().await.unwrap(), 0);
    assert_eq!(Translation::query().count().await.unwrap(), 0);
    assert_eq!(
        db::table("categorizables")
            .filter(col("category_id").eq(news.id))
            .count()
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        events().await,
        vec!["category.created", "category.updated", "category.deleted"]
    );
}

#[laravel::test]
async fn an_owner_translation_of_the_required_message_reaches_category_names(app: Application) {
    app::services::settings::set([(
        "ui_translations".to_owned(),
        json!({ "en": { "The :attribute field is required.": "Please fill in the :attribute." } }),
    )])
    .await
    .unwrap();
    let editor = user_with_abilities(&["categories.view", "categories.edit"]).await;
    let news = category("News").await;

    app.put(format!("/admin/categories/{}", news.id))
        .acting_as(&editor)
        .from("/admin/categories")
        .json(json!({ "name": { "en": "" } }))
        .await
        .assert_invalid_messages(&[("name.en", "Please fill in the name.")]);
}

#[laravel::test]
async fn category_names_are_limited_and_matched_once_per_category(app: Application) {
    let editor = user_with_abilities(&["categories.view", "categories.edit"]).await;
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    let news = categories::create(&BTreeMap::from([
        ("en".to_owned(), "News".to_owned()),
        ("fr".to_owned(), "Newsletter".to_owned()),
    ]))
    .await
    .unwrap();

    app.put(format!("/admin/categories/{}", news.id))
        .acting_as(&editor)
        .from(&format!("/admin/categories/{}/edit", news.id))
        .json(json!({ "name": { "en": "n".repeat(256) } }))
        .await
        .assert_invalid_messages(&[("name.en", "The name field must not be greater than 255 characters.")]);

    assert_eq!(
        categories::matching("News", 5).await.unwrap(),
        vec![(news.id, "News".to_owned())]
    );
}

#[laravel::test]
async fn categories_sort_by_last_change_and_an_empty_list_is_fine(app: Application) {
    let viewer = user_with_abilities(&["categories.view"]).await;

    app.get("/admin/categories")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .has_count("categories.data", 0);

    let mut older = category("Older").await;
    update!(older {
        updated_at: laravel::now() - laravel::time::ToSpan::days(2)
    })
    .await
    .unwrap();
    category("Newer").await;
    let names = async |direction: &str| -> Vec<String> {
        app.get(format!("/admin/categories?sort=updated_at&direction={direction}"))
            .acting_as(&viewer)
            .await
            .assert_inertia()
            .prop("categories.data")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["name"].as_str().unwrap().to_owned())
            .collect()
    };

    assert_eq!(names("asc").await, ["Older", "Newer"]);
    assert_eq!(names("desc").await, ["Newer", "Older"]);
}
