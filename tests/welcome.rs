use std::collections::BTreeMap;

use app::models::{ContentStatus, HasBlocks, HasSlugs, HasTranslations, Page, User};
use app::services::site_settings::SiteSettings;
use app::services::{default_content, updates};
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
async fn a_fresh_install_shows_the_welcome_screen_until_the_home_page_is_published(app: Application) {
    assert!(default_content::seed_if_empty("en").await.unwrap());

    app.get("/")
        .await
        .assert_ok()
        .assert_see_html("data-welcome")
        .assert_see_html(r#"aria-label="Wire Up""#)
        .assert_see_html(r#"<meta name="robots" content="noindex">"#)
        .assert_see_html(r#"href="/login""#)
        .assert_see(&format!(
            "Wire Up {} (Rust {})",
            updates::current_version(),
            updates::rust_version()
        ));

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
        ]
    );

    let home = Page::query()
        .filter(Page::for_slug("home", None, ""))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        SiteSettings::current().await.unwrap().configured_home_page_id(),
        Some(home.id)
    );
    assert_eq!(home.block_rows().await.unwrap().len(), 2);

    Page::query()
        .filter(Page::id.eq(home.id))
        .update()
        .status(ContentStatus::Published)
        .published_at(Some(laravel::now() - 1.minutes()))
        .await
        .unwrap();

    app.get("/")
        .await
        .assert_ok()
        .assert_see("Welcome to our website!")
        .assert_dont_see_html("data-welcome");

    assert!(!default_content::seed_if_empty("en").await.unwrap());
    assert_eq!(Page::query().count().await.unwrap(), 3);
}

#[laravel::test]
async fn signed_in_visitors_are_sent_to_the_admin_from_the_welcome_screen(app: Application) {
    let user = User::factory().create().await.unwrap();

    app.get("/")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see_html(r#"href="/admin""#)
        .assert_dont_see_html(r#"href="/login""#);
}
