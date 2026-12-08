use laravel::testing::prelude::*;

#[laravel::test]
async fn the_admin_shell_renders(app: Application) {
    app.get("/admin").await.assert_ok();
}
