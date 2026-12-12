use app::models::{Role, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn user_with(key: &str, name: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { name: name.to_owned() })
        .await
        .unwrap()
}

async fn beat(app: &Application, user: &User, path: &str, leave: bool) -> Value {
    app.post("/admin/presence")
        .json(json!({ "path": path, "leave": leave }))
        .acting_as(user)
        .await
        .json()
}

#[laravel::test]
async fn editors_on_the_same_screen_see_each_other_until_one_leaves(app: Application) {
    let ana = user_with("editor", "Ana").await;
    let bo = user_with("editor", "Bo").await;

    let alone = beat(&app, &ana, "/admin/pages/4/edit", false).await;
    assert_eq!(alone["editors"], json!([]));

    let together = beat(&app, &bo, "/admin/pages/4/edit", false).await;
    assert_eq!(together["editors"][0]["name"], "Ana");
    assert_eq!(together["editors"].as_array().unwrap().len(), 1);

    let elsewhere = beat(&app, &bo, "/admin/pages/5/edit", false).await;
    assert_eq!(elsewhere["editors"], json!([]));

    beat(&app, &ana, "/admin/pages/4/edit", true).await;
    let after = beat(&app, &bo, "/admin/pages/4/edit", false).await;
    assert_eq!(after["editors"], json!([]));
}

#[laravel::test]
async fn presence_is_only_tracked_on_edit_screens(app: Application) {
    let ana = user_with("editor", "Ana").await;
    let bo = user_with("editor", "Bo").await;

    beat(&app, &ana, "/admin/pages", false).await;
    let listing = beat(&app, &bo, "/admin/pages", false).await;
    assert_eq!(listing["editors"], json!([]));

    beat(&app, &ana, "/admin/pages/4/edit?x=<b>", false).await;
    let odd = beat(&app, &bo, "/admin/pages/4/edit?x=<b>", false).await;
    assert_eq!(odd["editors"], json!([]));
}

#[laravel::test]
async fn developers_stay_hidden_from_staff_but_see_everyone(app: Application) {
    let dev = user_with("developer", "Dev").await;
    let ana = user_with("editor", "Ana").await;

    beat(&app, &dev, "/admin/pages/4/edit", false).await;
    let editor_view = beat(&app, &ana, "/admin/pages/4/edit", false).await;
    assert_eq!(editor_view["editors"], json!([]));

    let developer_view = beat(&app, &dev, "/admin/pages/4/edit", false).await;
    assert_eq!(developer_view["editors"][0]["name"], "Ana");
    assert_eq!(developer_view["editors"].as_array().unwrap().len(), 1);
}
