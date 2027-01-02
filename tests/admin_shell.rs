use std::collections::BTreeMap;

use app::models::{HasTranslations, Order, OrderStatus, Page, Role, Submission, User};
use app::services::{categories, settings};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { name: format!("A {key}") })
        .await
        .unwrap()
}

fn labels(items: &[Value]) -> Vec<String> {
    items
        .iter()
        .map(|item| item["label"].as_str().unwrap().to_owned())
        .collect()
}

fn group<'a>(body: &'a Value, heading: &str) -> Option<&'a Vec<Value>> {
    body["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["heading"] == heading)
        .and_then(|group| group["items"].as_array())
}

#[laravel::test]
async fn the_sidebar_follows_the_role(app: Application) {
    let editor = user_with("editor").await;
    let owner = user_with("owner").await;
    let developer = user_with("developer").await;

    app.get("/admin/settings/roles")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("admin.user.email", owner.email.as_str())
        .satisfies::<Vec<Value>>("admin.items", |items| {
            let labels = labels(&items);
            ["Dashboard", "Users", "Pages", "Media", "Redirects"]
                .iter()
                .all(|label| labels.contains(&(*label).to_owned()))
        })
        .satisfies::<Vec<Value>>("admin.settings", |sections| {
            let keys: Vec<&str> = sections
                .iter()
                .map(|section| section["key"].as_str().unwrap())
                .collect();
            keys == ["site", "design", "content", "integrations", "team", "system"]
                && sections[4]["tabs"].as_array().unwrap().len() == 2
        });

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.items", |items| {
            let labels = labels(&items);
            labels.contains(&"Pages".to_owned()) && !labels.contains(&"Users".to_owned())
        })
        .has_count("admin.settings", 0);

    app.get("/admin")
        .acting_as(&developer)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.settings", |sections| {
            sections.last().is_some_and(|section| section["key"] == "developer")
        });
}

#[laravel::test]
async fn the_sidebar_shows_the_name_of_the_site(app: Application) {
    let owner = user_with("owner").await;
    settings::set([("title".to_owned(), json!({ "en": "Harbour Lane Pottery" }))])
        .await
        .unwrap();

    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("admin.site_name", "Harbour Lane Pottery");

    settings::set([("title".to_owned(), json!({ "en": "" }))])
        .await
        .unwrap();

    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("admin.site_name", laravel::config().app.name.as_str());
}

#[laravel::test]
async fn search_finds_what_the_user_may_open(app: Application) {
    let page = Page::factory()
        .published()
        .state(|page, _| page.metadata(Some(json!({ "published_locales": ["en"] }))))
        .create()
        .await
        .unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Pricing plans".to_owned())]),
    )]))
    .await
    .unwrap();
    let owner = user_with("owner").await;
    let editor = user_with("editor").await;

    let found = app.get("/admin/search?q=pricing").acting_as(&editor).await.json();
    let pages = group(&found, "Pages").unwrap();
    assert_eq!(pages[0]["label"], "Pricing plans");
    assert_eq!(pages[0]["description"], "Published");
    assert_eq!(pages[0]["url"], format!("/admin/pages/{}/edit", page.id));

    for (words, question) in [
        ("domain", "How do I use my own domain?"),
        ("closed%20days", "How do I close for a day or a holiday?"),
    ] {
        let answers: Value = app
            .get(format!("/admin/search?q={words}"))
            .acting_as(&editor)
            .await
            .json();
        assert!(answers.to_string().contains(question), "{words}");
    }
    let people = app.get("/admin/search?q=owner").acting_as(&editor).await.json();
    assert!(group(&people, "Users").is_none());

    let people = app.get("/admin/search?q=owner").acting_as(&owner).await.json();
    assert_eq!(
        group(&people, "Users").unwrap()[0]["url"],
        format!("/admin/users/{}/edit", owner.id)
    );

    let places = app.get("/admin/search?q=permissions").acting_as(&owner).await.json();
    assert_eq!(labels(group(&places, "Go to").unwrap()), ["Roles"]);

    let places = app.get("/admin/search?q=permissions").acting_as(&editor).await.json();
    assert!(group(&places, "Go to").is_none());

    let help = app.get("/admin/search?q=help").acting_as(&editor).await.json();
    assert_eq!(labels(group(&help, "Go to").unwrap()), ["Help"]);

    let everything = app.get("/admin/search").acting_as(&editor).await.json();
    assert_eq!(everything["groups"].as_array().unwrap().len(), 2);
    let actions = group(&everything, "Actions").unwrap();
    assert!(actions.iter().any(|action| action["url"] == "/admin/pages#add-new"));
    assert!(actions.iter().any(|action| action["url"] == "#media"));
    assert!(!actions.iter().any(|action| action["url"] == "/admin/users#add-new"));

    let for_owner = app.get("/admin/search?q=new%20user").acting_as(&owner).await.json();
    assert_eq!(labels(group(&for_owner, "Actions").unwrap()), ["New user"]);
}

#[laravel::test]
async fn search_finds_categories_by_name(app: Application) {
    let category = categories::create(&BTreeMap::from([("en".to_owned(), "Sourdough breads".to_owned())]))
        .await
        .unwrap();
    categories::create(&BTreeMap::from([("en".to_owned(), "Pastries".to_owned())]))
        .await
        .unwrap();
    let editor = user_with("editor").await;
    let pages_only = Role::factory()
        .state(|role, _| role.abilities(Json(vec!["pages.view".to_owned()])))
        .create()
        .await
        .unwrap();
    let writer = create!(User::factory().role(&pages_only) {}).await.unwrap();

    let found = app.get("/admin/search?q=sourdough").acting_as(&editor).await.json();
    let items = group(&found, "Categories").unwrap();
    assert_eq!(labels(items), ["Sourdough breads"]);
    assert_eq!(items[0]["description"], "Category");
    assert_eq!(items[0]["url"], format!("/admin/categories/{}/edit", category.id));

    let hidden = app.get("/admin/search?q=sourdough").acting_as(&writer).await.json();
    assert!(group(&hidden, "Categories").is_none());
}

#[laravel::test]
async fn search_finds_records_and_people_without_a_name(app: Application) {
    let record_type = app::models::RecordType::factory()
        .state(|record_type, _| {
            record_type.key("recipes".to_owned()).fields(Some(json!([
                { "key": "cuisine", "type": "text", "label": { "en": "Cuisine" }, "searchable": true },
            ])))
        })
        .create()
        .await
        .unwrap();
    let type_id = record_type.id;
    let record = app::models::Record::factory()
        .state(move |record, _| {
            record
                .record_type_id(type_id)
                .data(Some(json!({ "cuisine": "Sicilian" })))
        })
        .create()
        .await
        .unwrap();
    record
        .store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), "Caponata".to_owned())]),
        )]))
        .await
        .unwrap();
    create!(User::factory() { name: "", email: "nameless@example.com" })
        .await
        .unwrap();
    let owner = user_with("owner").await;
    let people_only = Role::factory()
        .state(|role, _| role.abilities(Json(vec!["users.view".to_owned()])))
        .create()
        .await
        .unwrap();
    let manager = create!(User::factory().role(&people_only) {}).await.unwrap();

    let found = app.get("/admin/search?q=sicilian").acting_as(&owner).await.json();
    let heading = record_type.display_name().await.unwrap().to_string();
    let records = group(&found, &heading).unwrap();
    assert_eq!(records[0]["label"], "Caponata");
    assert_eq!(records[0]["description"], "Draft");
    assert_eq!(records[0]["url"], format!("/admin/records/recipes/{}/edit", record.id));

    let hidden = app.get("/admin/search?q=sicilian").acting_as(&manager).await.json();
    assert!(group(&hidden, &heading).is_none());
    let people = app.get("/admin/search?q=nameless").acting_as(&manager).await.json();
    assert_eq!(labels(group(&people, "Users").unwrap()), ["nameless@example.com"]);
}

#[laravel::test]
async fn search_finds_orders_and_messages_for_people_who_may_see_them(app: Application) {
    let owner = user_with("owner").await;
    let order = create!(Order::factory() {
        reference: "YB7QK2",
        name: Some("Joanna Reyes".to_owned()),
        status: OrderStatus::Paid,
    })
    .await
    .unwrap();
    let message = create!(Submission::factory() {
        name: Some("Joanna Reyes".to_owned()),
        message: Some("Do you deliver dining tables?".to_owned()),
        created_at: "2026-12-23T14:30:00Z".parse::<laravel::time::Timestamp>().unwrap(),
    })
    .await
    .unwrap();
    let pages_only = Role::factory()
        .state(|role, _| role.abilities(Json(vec!["pages.view".to_owned()])))
        .create()
        .await
        .unwrap();
    let writer = create!(User::factory().role(&pages_only) {}).await.unwrap();

    let by_reference = app.get("/admin/search?q=yb7").acting_as(&owner).await.json();
    let orders = group(&by_reference, "Orders").unwrap();
    assert_eq!(labels(orders), ["YB7QK2"]);
    assert_eq!(orders[0]["description"], "Joanna Reyes · Paid");
    assert_eq!(orders[0]["url"], format!("/admin/orders/{}", order.id));

    let by_name = app.get("/admin/search?q=reyes%20joanna").acting_as(&owner).await.json();
    assert_eq!(labels(group(&by_name, "Orders").unwrap()), ["YB7QK2"]);
    let messages = group(&by_name, "Inbox").unwrap();
    assert_eq!(labels(messages), ["Joanna Reyes"]);
    assert_eq!(
        messages[0]["description"],
        "Dec 23, 2026, 2:30 PM · Do you deliver dining tables?"
    );
    assert_eq!(messages[0]["url"], format!("/admin/inbox/{}", message.id));

    let hidden = app.get("/admin/search?q=joanna").acting_as(&writer).await.json();
    assert!(group(&hidden, "Orders").is_none());
    assert!(group(&hidden, "Inbox").is_none());
}

#[laravel::test]
async fn search_matches_words_in_any_order(app: Application) {
    let owner = user_with("owner").await;
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Walnut desk lamp".to_owned())]),
    )]))
    .await
    .unwrap();
    categories::create(&BTreeMap::from([("en".to_owned(), "Desk and table lamps".to_owned())]))
        .await
        .unwrap();

    let found = app.get("/admin/search?q=lamp%20desk").acting_as(&owner).await.json();
    assert_eq!(labels(group(&found, "Pages").unwrap()), ["Walnut desk lamp"]);
    assert_eq!(labels(group(&found, "Categories").unwrap()), ["Desk and table lamps"]);

    let missing = app.get("/admin/search?q=lamp%20oak").acting_as(&owner).await.json();
    assert!(group(&missing, "Pages").is_none());

    let places = app.get("/admin/search?q=log%20activity").acting_as(&owner).await.json();
    assert_eq!(labels(group(&places, "Go to").unwrap()), ["Activity log"]);
}

#[laravel::test]
async fn search_lists_the_closest_titles_first(app: Application) {
    let owner = user_with("owner").await;
    let titled = async |title: &str| {
        let page = Page::factory().create().await.unwrap();
        page.store_translations(&BTreeMap::from([(
            "title".to_owned(),
            BTreeMap::from([("en".to_owned(), title.to_owned())]),
        )]))
        .await
        .unwrap();
    };
    for title in [
        "Desk with a walnut lamp",
        "The walnut desk lamp story",
        "Lamp, desk and walnut shelf",
        "Old lamp on a walnut desk",
        "Desk lamp in walnut",
        "Walnut desk lamp shades",
        "Walnut desk lamp",
    ] {
        titled(title).await;
    }
    for name in ["Orders from the walnut desk lamp page", "Walnut desk lamp"] {
        categories::create(&BTreeMap::from([("en".to_owned(), name.to_owned())]))
            .await
            .unwrap();
    }
    titled("Moving orders abroad").await;
    titled("Categories of wood").await;

    let found = app
        .get("/admin/search?q=walnut%20desk%20LAMP")
        .acting_as(&owner)
        .await
        .json();
    let pages = labels(group(&found, "Pages").unwrap());
    assert_eq!(pages.len(), 5);
    assert_eq!(pages[..2], ["Walnut desk lamp", "Walnut desk lamp shades"]);
    assert_eq!(
        labels(group(&found, "Categories").unwrap()),
        ["Walnut desk lamp", "Orders from the walnut desk lamp page"]
    );

    for number in (1..=6).rev() {
        titled(&format!("Oak shelf {number}")).await;
    }
    titled("Oak shelf").await;
    let shelves = app.get("/admin/search?q=oak%20shelf").acting_as(&owner).await.json();
    assert_eq!(
        labels(group(&shelves, "Pages").unwrap()),
        ["Oak shelf", "Oak shelf 1", "Oak shelf 2", "Oak shelf 3", "Oak shelf 4"]
    );

    let places = app.get("/admin/search?q=categories").acting_as(&owner).await.json();
    assert_eq!(places["groups"][0]["heading"], "Go to");
    assert_eq!(places["groups"][0]["items"][0]["label"], "Categories");
    let partly = app.get("/admin/search?q=categor").acting_as(&owner).await.json();
    assert_eq!(partly["groups"][0]["heading"], "Pages");
}

#[laravel::test]
async fn warning_and_status_flashes_show_as_toasts(app: Application) {
    let editor = user_with("editor").await;

    app.get("/admin/pages")
        .acting_as(&editor)
        .with_session(json!({ "warning": "Not while viewing as someone else." }))
        .await
        .assert_inertia()
        .equals("toast.text", "Not while viewing as someone else.")
        .equals("toast.variant", "warning");
    app.get("/admin/pages")
        .acting_as(&editor)
        .with_session(json!({ "status": "Saved." }))
        .await
        .assert_inertia()
        .equals("toast.text", "Saved.")
        .equals("toast.variant", "success");
}

#[laravel::test]
async fn the_settings_menu_hides_sections_and_tabs_a_role_cannot_use(app: Application) {
    let role = create!(Role::factory() {
        key: "site-keeper",
        name: "Site keeper",
        abilities: Json(vec!["settings.view".to_owned(), "settings.edit".to_owned()]),
    })
    .await
    .unwrap();
    let keeper = create!(User::factory().role(&role) {}).await.unwrap();

    app.get("/admin")
        .acting_as(&keeper)
        .await
        .assert_inertia()
        .satisfies::<Vec<Value>>("admin.settings", |sections| {
            let keys: Vec<&str> = sections
                .iter()
                .map(|section| section["key"].as_str().unwrap())
                .collect();
            let integrations = sections
                .iter()
                .find(|section| section["key"] == "integrations")
                .map(|section| labels(section["tabs"].as_array().unwrap()))
                .unwrap_or_default();
            keys == ["site", "design", "content", "integrations", "system"]
                && integrations == ["Integrations", "Webhooks"]
        });
}

#[laravel::test]
async fn search_finds_help_answers_and_links_to_them(app: Application) {
    let editor = user_with("editor").await;

    for (query, question) in [
        ("refund", "How do I refund an order?"),
        ("change logo", "Can I use my own logo and favicon?"),
        ("how do I refund an order?", "How do I refund an order?"),
        ("schedule", "How do I schedule a page to go live or come down?"),
        ("add staff", "How do I invite a team member?"),
        ("where is the SEO", "How do I choose what search engines show?"),
        ("video", "How do I add a video?"),
    ] {
        let found = app
            .get(format!(
                "/admin/search?q={}",
                query.replace(' ', "+").replace('?', "%3F")
            ))
            .acting_as(&editor)
            .await
            .json();
        let answers = group(&found, "Help").unwrap();
        assert_eq!(answers[0]["label"], question, "{query}");
        assert!(answers.len() <= 3, "{query}");

        let url = answers[0]["url"].as_str().unwrap().to_owned();
        let key = url.split_once("?answer=").unwrap().1.to_owned();
        app.get(url)
            .acting_as(&editor)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("open", key.as_str())
            .satisfies::<Vec<Value>>("faqs", move |faqs| {
                faqs.iter()
                    .any(|faq| faq["key"] == key.as_str() && faq["question"] == question)
            });
    }

    let none = app.get("/admin/search?q=zebra").acting_as(&editor).await.json();
    assert!(group(&none, "Help").is_none());
    let empty = app.get("/admin/search").acting_as(&editor).await.json();
    assert!(group(&empty, "Help").is_none());
    let linked = app.get("/admin/search?q=answer%3D").acting_as(&editor).await.json();
    assert!(group(&linked, "Help").is_none());
}

#[laravel::test]
async fn the_sidebar_puts_content_first_then_customers_then_management(app: Application) {
    let owner = user_with("owner").await;
    let author = user_with("editor").await;
    create!(app::models::RecordType::factory() { key: "recipes".to_owned() })
        .await
        .unwrap();
    Submission::factory().create().await.unwrap();
    Order::factory().create().await.unwrap();

    let menu = |response: laravel::testing::TestResponse| {
        let items: Vec<Value> =
            serde_json::from_value(response.assert_inertia().prop("admin.items").unwrap().clone()).unwrap();
        items
            .iter()
            .map(|item| {
                (
                    item["group"].as_str().unwrap_or("top").to_owned(),
                    item["href"].as_str().unwrap_or("media").to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };
    let expected = |rows: &[(&str, &str)]| -> Vec<(String, String)> {
        rows.iter()
            .map(|(group, href)| ((*group).to_owned(), (*href).to_owned()))
            .collect()
    };
    let shared = [
        ("top", "/admin"),
        ("top", "/admin/analytics"),
        ("content", "/admin/pages"),
        ("content", "/admin/records/recipes"),
        ("content", "/admin/categories"),
        ("content", "media"),
        ("customers", "/admin/inbox"),
        ("customers", "/admin/orders"),
    ];

    assert_eq!(
        menu(app.get("/admin").acting_as(&owner).await),
        expected(
            &[
                &shared[..],
                &[("manage", "/admin/users"), ("manage", "/admin/redirects")]
            ]
            .concat()
        )
    );
    let for_author = menu(app.get("/admin").acting_as(&author).await);
    assert!(for_author.iter().all(|(group, _)| group != "manage"), "{for_author:?}");
}

#[laravel::test]
async fn the_team_section_takes_the_name_of_its_only_tab(app: Application) {
    for (abilities, label) in [
        (vec!["roles.view"], "Roles"),
        (vec!["activity.view"], "Activity log"),
        (vec!["roles.view", "activity.view"], "Team"),
    ] {
        let role = create!(Role {
            key: format!("team-{}", abilities.concat()),
            name: "Team",
            abilities: Json(
                ["settings.view"]
                    .into_iter()
                    .chain(abilities)
                    .map(str::to_owned)
                    .collect()
            ),
        })
        .await
        .unwrap();
        let user = create!(User::factory().role(&role) {}).await.unwrap();

        app.get("/admin")
            .acting_as(&user)
            .await
            .assert_inertia()
            .satisfies::<Vec<Value>>("admin.settings", |sections| {
                sections
                    .iter()
                    .any(|section| section["key"] == "team" && section["label"] == label)
            });
    }
}
