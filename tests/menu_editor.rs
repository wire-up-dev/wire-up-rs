use app::models::Page;
use app::services::menu_editor;
use app::services::settings;
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

fn link(label: &str, url: &str) -> Value {
    json!({ "type": "link", "appearance": "link", "target": "_self", "label": label, "url": url })
}

#[laravel::test]
async fn replacing_one_menu_keeps_the_other_menus_and_languages(_app: Application) {
    let gone = json!({ "type": "page", "label": "Gone", "page_id": 999 });
    settings::set([(
        "menus".to_owned(),
        json!([
            { "key": "header", "name": "Main", "items": { "en": [], "fr": [link("Accueil", "/")] } },
            { "key": "footer", "name": "Footer", "items": { "en": [gone] } },
        ]),
    )])
    .await
    .unwrap();
    let page = Page::factory().published().create().await.unwrap();
    let about = json!({
        "type": "page", "appearance": "link", "target": "_self", "label": "About", "page_id": page.id,
    });

    let menu = menu_editor::set_items(
        "header",
        "en",
        &[about, link("Contact", "/contact")],
        json!({ "sticky": true }).as_object(),
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(menu.name, "Main");
    assert!(menu.display.sticky);
    assert!(menu.display.background);
    let stored = settings::get("menus").await.unwrap().unwrap();
    assert_eq!(stored[0]["items"]["en"][0]["page_id"], page.id);
    assert_eq!(stored[0]["items"]["en"][1]["url"], "/contact");
    assert_eq!(stored[0]["items"]["fr"][0]["label"], "Accueil");
    assert_eq!(stored[1]["items"]["en"][0]["label"], "Gone");
}

#[laravel::test]
async fn menu_items_are_checked_like_in_the_admin(_app: Application) {
    let error = menu_editor::set_items("footer", "en", &[link("", "contact")], None)
        .await
        .unwrap_err();
    let errors = error
        .downcast_ref::<InvalidInput>()
        .map(|errors| json!(errors.errors()).to_string())
        .unwrap();
    assert!(errors.contains("Give this menu item a label."), "{errors}");
    assert!(errors.contains("Enter a full URL"), "{errors}");

    assert!(menu_editor::set_items("docs", "en", &[], None).await.unwrap().is_none());
    assert!(settings::get("menus").await.unwrap().is_none());
}

#[laravel::test]
async fn a_new_menu_gets_a_key_of_its_own(_app: Application) {
    let display = json!({ "position": "right" });

    let docs = menu_editor::create("Docs sidebar", None, &display)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(docs.key, "docs-sidebar");
    assert_eq!(docs.display.position, "right");
    let second = menu_editor::create("Docs sidebar", None, &display)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(second.key, "docs-sidebar-2");
    let unnamed = menu_editor::create("???", None, &display).await.unwrap().unwrap();
    assert_eq!(unnamed.key, "menu");
    let chosen = menu_editor::create("Help", Some("help"), &display)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(chosen.key, "help");
    let filled = menu_editor::set_items("help", "en", &[link("Contact", "/contact")], None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(filled.items["en"][0]["label"], "Contact");
    assert_eq!(filled.display.position, "right");

    assert!(
        menu_editor::create("Again", Some("header"), &display)
            .await
            .unwrap()
            .is_none()
    );
    let stored = settings::get("menus").await.unwrap().unwrap();
    assert_eq!(stored.as_array().unwrap().len(), 6);
}
