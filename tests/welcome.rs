use std::collections::BTreeMap;

use app::models::{ContentStatus, HasBlocks, HasSlugs, HasTranslations, Page};
use app::services::default_content;
use app::services::site_settings::SiteSettings;
use laravel::testing::prelude::*;
use serde_json::json;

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

#[laravel::test]
async fn a_fresh_install_shows_the_welcome_page_at_the_site_root(app: Application) {
    assert!(default_content::seed_if_empty().await.unwrap());

    app.get("/")
        .await
        .assert_ok()
        .assert_see("Wire Up has clear documentation")
        .assert_see_html("grid-template-columns:repeat(auto-fit")
        .assert_see_html(r#"aria-label="Wire Up""#)
        .assert_see_html(r#"<meta name="robots" content="noindex"#)
        .assert_dont_see_html("data-site-header");

    let pages = Page::query().get().await.unwrap();
    let mut seeded = Vec::new();
    for page in &pages {
        seeded.push((
            page.slugs_array().await.unwrap().get("en").cloned().unwrap_or_default(),
            page.status,
            page.metadata.as_ref().unwrap()["published_locales"].clone(),
        ));
    }
    seeded.sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        seeded,
        vec![
            ("about".to_owned(), ContentStatus::Draft, json!(["en"])),
            ("contact".to_owned(), ContentStatus::Draft, json!(["en"])),
            ("home".to_owned(), ContentStatus::Draft, json!(["en"])),
            ("welcome".to_owned(), ContentStatus::Published, json!(["en"])),
        ]
    );

    let welcome = pages
        .iter()
        .find(|page| page.status == ContentStatus::Published)
        .unwrap();
    assert_eq!(
        SiteSettings::current().await.unwrap().configured_home_page_id(),
        Some(welcome.id)
    );
    assert_eq!(welcome.block_rows().await.unwrap().len(), 3);

    assert!(!default_content::seed_if_empty().await.unwrap());
    assert_eq!(Page::query().count().await.unwrap(), 4);
}
