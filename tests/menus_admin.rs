use app::models::{Activity, Page, Role, User};
use app::services::{lucide, settings};
use laravel::db::Json;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const SEARCH_SVG: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="11" cy="11" r="8"/></svg>"#;

async fn user_with_abilities(abilities: &[&str]) -> User {
    let abilities: Vec<String> = abilities.iter().map(|ability| (*ability).to_owned()).collect();
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(abilities.clone())))
        .create()
        .await
        .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn item(fields: Value) -> Value {
    let mut item = json!({
        "type": "page",
        "appearance": "link",
        "target": "_self",
        "label": "",
        "page_id": null,
        "url": "",
        "icon": "",
        "icon_name": "",
        "badge": "",
        "badgeColor": "zinc",
    });

    for (key, value) in fields.as_object().unwrap() {
        item[key] = value.clone();
    }

    item
}

fn menus(header: Vec<Value>, custom: Vec<Value>) -> Value {
    json!({
        "menus": [
            { "key": "header", "name": "Header", "builtin": true, "display": {}, "items": { "en": header } },
            { "key": "footer", "name": "Footer", "builtin": true, "display": {}, "items": { "en": [] } },
            {
                "key": "docs",
                "name": "Docs",
                "builtin": false,
                "display": { "background": false, "position": "right", "sticky": true, "mobile": "toggle" },
                "items": { "en": custom },
            },
        ]
    })
}

#[laravel::test]
async fn the_menus_page_lists_menus_pages_and_permissions(app: Application) {
    let viewer = user_with_abilities(&["settings.view"]).await;
    let outsider = user_with_abilities(&["pages.view"]).await;
    let page = Page::factory().published().create().await.unwrap();
    Page::factory().create().await.unwrap();

    app.get("/admin/settings/menus")
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    app.get("/admin/settings/menus")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Menus")
        .has_count("menus", 2)
        .equals("menus.0.key", "header")
        .equals("menus.1.key", "footer")
        .has_count("pages", 1)
        .equals("pages.0.id", page.id)
        .equals("auth_pages", json!([{ "value": "auth:login", "label": "Login" }]))
        .equals("can_edit", false);

    app.put("/admin/settings/menus")
        .acting_as(&viewer)
        .json(menus(vec![], vec![]))
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn editors_save_menus_with_friendly_errors(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let page = Page::factory().published().create().await.unwrap();
    let http = client::fake()
        .with(
            "unpkg.com/lucide-static@*/icons/search.svg",
            client::response().body(SEARCH_SVG),
        )
        .with("unpkg.com/*", client::response().status(404));

    app.put("/admin/settings/menus")
        .acting_as(&editor)
        .from("/admin/settings/menus")
        .json(json!({
            "menus": [
                { "key": "header", "name": "Header", "display": {}, "items": { "en": [
                    item(json!({ "label": "" })),
                    item(json!({ "label": "Docs", "type": "link", "url": "" })),
                    item(json!({ "label": "Bad", "type": "link", "url": "not a url" })),
                    item(json!({ "label": "Find", "appearance": "icon", "page_id": page.id, "icon_name": "Search!" })),
                    item(json!({ "label": "Cart", "appearance": "icon", "page_id": page.id, "icon_name": "no-such-icon" })),
                    item(json!({ "label": "Join", "page_id": "auth:register" })),
                ] } },
                { "key": "sidebar", "name": " ", "display": {}, "items": { "en": [] } },
            ]
        }))
        .await
        .assert_invalid_messages(&[
            ("menus.0.items.en.0.label", "Give this menu item a label."),
            ("menus.0.items.en.0.page_id", "Choose a page for this menu item."),
            ("menus.0.items.en.1.url", "Enter a link for this menu item."),
            (
                "menus.0.items.en.2.url",
                "Enter a full URL (https://…), a path (/about), or an anchor link (#contact).",
            ),
            (
                "menus.0.items.en.3.icon_name",
                "Use only lowercase letters, numbers and hyphens (e.g. shopping-cart).",
            ),
            (
                "menus.0.items.en.4.icon_name",
                "No Lucide icon named \"no-such-icon\". Find names at lucide.dev/icons.",
            ),
            ("menus.0.items.en.5.page_id", "Select a valid page."),
            ("menus.1.name", "Give this menu a name."),
        ]);
    assert!(settings::uncached(&["menus"]).await.unwrap().is_empty());

    app.put("/admin/settings/menus")
        .acting_as(&editor)
        .from("/admin/settings/menus")
        .json(menus(
            vec![
                item(json!({ "label": "Find", "appearance": "icon", "page_id": page.id, "url": "/stale", "icon_name": "search" })),
                item(json!({ "type": "account", "appearance": "button" })),
            ],
            vec![
                item(json!({ "type": "heading", "label": "Guides" })),
                item(json!({ "label": "Docs", "type": "link", "url": "/docs", "page_id": page.id, "icon": "book-open", "badge": "New", "badgeColor": "green" })),
            ],
        ))
        .await
        .assert_redirect_to("/admin/settings/menus")
        .assert_session_present("toast");

    let saved = settings::uncached(&["menus"]).await.unwrap()["menus"].clone();
    let header = &saved[0]["items"]["en"];
    let docs = &saved[2];

    assert_eq!(header[0]["page_id"], page.id);
    assert_eq!(header[0]["url"], "");
    assert_eq!(header[0]["icon_name"], "search");
    assert!(header[0]["icon_svg"].as_str().unwrap().starts_with("<svg"));
    assert_eq!(header[1]["type"], "account");
    assert_eq!(docs["key"], "docs");
    assert_eq!(docs["builtin"], false);
    assert_eq!(
        docs["display"],
        json!({ "background": false, "position": "right", "sticky": true, "mobile": "toggle" })
    );
    assert_eq!(docs["items"]["en"][1]["page_id"], Value::Null);
    assert_eq!(docs["items"]["en"][1]["url"], "/docs");
    assert_eq!(docs["items"]["en"][1]["badgeColor"], "green");
    assert_eq!(
        Activity::query().first().await.unwrap().unwrap().event,
        "settings.updated"
    );
    http.assert_sent(|request| request.url().ends_with("/icons/search.svg"));

    app.get("/admin/settings/menus")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("menus", 3)
        .equals("menus.2.name", "Docs")
        .equals("menus.0.items.en.0.page_id", page.id)
        .equals("can_edit", true);
}

#[laravel::test]
async fn lucide_icons_are_fetched_once_and_refused_when_unusable(_: Application) {
    let http = client::fake()
        .with("icons/search.svg", client::response().body(SEARCH_SVG))
        .with("icons/offline.svg", client::failed_connection())
        .with("icons/broken.svg", client::response().body("<html></html>"));

    assert_eq!(lucide::svg(" Search ").await.as_deref(), Some(SEARCH_SVG));
    assert_eq!(lucide::svg("search").await.as_deref(), Some(SEARCH_SVG));
    assert_eq!(lucide::svg("Bad!").await, None);
    assert_eq!(lucide::svg("offline").await, None);
    assert_eq!(lucide::svg("broken").await, None);

    http.assert_sent_count(3);
}

#[laravel::test]
async fn every_menu_item_field_is_checked_with_a_friendly_message(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let page = Page::factory().published().create().await.unwrap();
    let _http = client::fake().prevent_stray_requests();

    app.put("/admin/settings/menus")
        .acting_as(&editor)
        .json(json!({
            "menus": [
                { "key": "header", "name": "Header", "display": {}, "items": { "en": [
                    item(json!({ "label": "Bad", "type": "widget", "appearance": "banner", "target": "_parent", "page_id": page.id })),
                    item(json!({ "label": "L".repeat(101), "page_id": page.id + 1000 })),
                    item(json!({ "label": "Long", "type": "link", "url": format!("/{}", "a".repeat(255)) })),
                    item(json!({ "label": "Icon", "type": "link", "url": "https://example.com", "icon": "rocket-ship", "badge": "B".repeat(21), "badgeColor": "plaid" })),
                    item(json!({ "label": "Icon only", "type": "link", "url": "#contact", "appearance": "icon" })),
                    item(json!({ "label": "Long icon", "type": "link", "url": "#top", "appearance": "icon", "icon_name": "a".repeat(61) })),
                ] } },
                { "key": "footer", "name": "N".repeat(101), "display": {}, "items": { "en": [
                    item(json!({ "label": "Button icon", "type": "link", "url": "/x", "appearance": "icon" })),
                ] } },
                { "key": "footer", "name": "Again", "display": {}, "items": { "en": [] } },
                { "key": "", "name": "Keyless", "display": {}, "items": { "en": (0..21).map(|_| item(json!({ "type": "heading", "label": "H" }))).collect::<Vec<_>>() } },
            ]
        }))
        .await
        .assert_invalid_messages(&[
            ("menus.0.items.en.0.type", "The selected type is invalid."),
            ("menus.0.items.en.0.appearance", "The selected appearance is invalid."),
            ("menus.0.items.en.0.target", "The selected target is invalid."),
            (
                "menus.0.items.en.1.label",
                "The label field must not be greater than 100 characters.",
            ),
            ("menus.0.items.en.1.page_id", "Select a valid page."),
            (
                "menus.0.items.en.2.url",
                "The link field must not be greater than 255 characters.",
            ),
            ("menus.0.items.en.3.icon", "The selected icon is invalid."),
            (
                "menus.0.items.en.3.badge",
                "The badge field must not be greater than 20 characters.",
            ),
            ("menus.0.items.en.3.badgeColor", "The selected badge color is invalid."),
            ("menus.0.items.en.4.icon_name", "Enter a Lucide icon name."),
            (
                "menus.0.items.en.5.icon_name",
                "The Lucide icon field must not be greater than 60 characters.",
            ),
            (
                "menus.1.name",
                "The menu name field must not be greater than 100 characters.",
            ),
            ("menus.1.items.en.0.appearance", "The selected appearance is invalid."),
            (
                "menus.2.name",
                "This menu could not be saved. Reload the page and try again.",
            ),
            (
                "menus.3.name",
                "This menu could not be saved. Reload the page and try again.",
            ),
            ("menus.3.items.en", "A menu can have up to 20 items."),
        ]);
    assert!(settings::uncached(&["menus"]).await.unwrap().is_empty());
}

#[laravel::test]
async fn the_register_page_is_offered_once_sign_ups_are_open(app: Application) {
    let viewer = user_with_abilities(&["settings.view"]).await;
    settings::set([("allow_registration".to_owned(), json!(true))])
        .await
        .unwrap();

    app.get("/admin/settings/menus")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals(
            "auth_pages",
            json!([
                { "value": "auth:login", "label": "Login" },
                { "value": "auth:register", "label": "Register" },
            ]),
        );
}

#[laravel::test]
async fn menu_links_must_be_a_url_a_path_or_an_anchor(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let message = "Enter a full URL (https://…), a path (/about), or an anchor link (#contact).";

    app.put("/admin/settings/menus")
        .acting_as(&editor)
        .from("/admin/settings/menus")
        .json(json!({
            "menus": [
                { "key": "header", "name": "Header", "display": {}, "items": { "en": [
                    item(json!({ "label": "Script", "type": "link", "url": "javascript:alert(1)" })),
                    item(json!({ "label": "Word", "type": "link", "url": "contact" })),
                    item(json!({ "label": "Space", "type": "link", "url": "/foo bar" })),
                    item(json!({ "label": "Data", "type": "link", "url": "data:text/html,hi" })),
                    item(json!({ "label": "Fine", "type": "link", "url": "https://wire-up.dev" })),
                    item(json!({ "label": "Path", "type": "link", "url": "/about" })),
                    item(json!({ "label": "Anchor", "type": "link", "url": "#contact" })),
                ] } },
            ]
        }))
        .await
        .assert_invalid_messages(&[
            ("menus.0.items.en.0.url", message),
            ("menus.0.items.en.1.url", message),
            ("menus.0.items.en.2.url", message),
            ("menus.0.items.en.3.url", message),
        ])
        .assert_valid(&[
            "menus.0.items.en.4.url",
            "menus.0.items.en.5.url",
            "menus.0.items.en.6.url",
        ]);
}

#[test]
fn every_menu_icon_has_an_svg() {
    for name in app::services::menu_resolver::MENU_ICONS {
        assert!(app::icons::svg(name, "micro", "").is_some(), "{name}");
    }
}
