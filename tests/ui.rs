use laravel::testing::prelude::*;

#[laravel::test]
async fn the_ui_gallery_renders(app: Application) {
    app.get("/ui").await.assert_ok();
}
