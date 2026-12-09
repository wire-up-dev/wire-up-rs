use app::models::{Role, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_admin_shell_renders(app: Application) {
    let role = Role::preset("editor").await.unwrap();
    let editor = User::factory().role(&role).create().await.unwrap();

    app.get("/admin").acting_as(&editor).await.assert_ok();
}

#[laravel::test]
async fn the_admin_is_for_staff_only(app: Application) {
    let member = User::factory().create().await.unwrap();

    app.get("/admin").await.assert_redirect_to("/login");
    app.get("/admin").acting_as(&member).await.assert_redirect_to("/");
}
