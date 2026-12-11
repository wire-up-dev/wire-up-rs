use app::models::{Page, Role, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn public_files_win_over_page_and_record_slugs(app: Application) {
    Page::factory().published().create().await.unwrap();

    app.get("/favicon.ico")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "image/")
        .assert_header_missing("set-cookie");
    app.get("/images/favicon.svg")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "image/svg+xml");
    app.get("/images/apple-touch-icon.png").await.assert_ok();

    app.get("/images/missing.svg").await.assert_not_found();
    app.get("/images/../Cargo.toml").await.assert_not_found();
    app.get("/.env").await.assert_not_found();
}

#[laravel::test]
async fn the_admin_links_the_default_favicon(app: Application) {
    let role = Role::preset("owner").await.unwrap();
    let owner = create!(User::factory().role(&role) {}).await.unwrap();

    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see(r#"<link rel="icon" type="image/svg+xml" href="/images/favicon.svg">"#)
        .assert_see(r#"<link rel="shortcut icon" href="/favicon.ico">"#);
}
