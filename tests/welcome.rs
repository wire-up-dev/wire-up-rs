use std::collections::BTreeMap;

use app::models::{HasSlugs, HasTranslations, Page};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_renders(app: Application) {
    let home = Page::factory().published().create().await.unwrap();
    home.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Home".to_owned())]),
    )]))
    .await
    .unwrap();
    home.set_slugs().await.unwrap();

    app.get("/").await.assert_ok().assert_see("<title>Home");
}
