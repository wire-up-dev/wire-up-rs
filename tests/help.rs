use std::collections::BTreeMap;

use app::models::{Role, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn any_staff_member_can_read_the_help_topics(app: Application) {
    let role = Role::preset("editor").await.unwrap();
    let editor = create!(User::factory().role(&role) {}).await.unwrap();

    let page = app.get("/admin/help").acting_as(&editor).await;
    let props = serde_json::to_value(&page.assert_inertia().component("Help").page().props).unwrap();

    let categories = props["categories"].as_array().unwrap();
    let faqs = props["faqs"].as_array().unwrap();
    assert_eq!(categories.len(), 7);
    assert_eq!(faqs.len(), 25);
    assert!(
        faqs.iter()
            .all(|faq| { categories.iter().any(|category| category["key"] == faq["category"]) })
    );
    assert!(
        faqs.iter()
            .any(|faq| faq["question"] == "How do I keep Wire Up up to date?")
    );

    for (query, topic) in [("shop", "shop"), ("nothing", "all")] {
        app.get(format!("/admin/help?topic={query}"))
            .acting_as(&editor)
            .await
            .assert_inertia()
            .equals("topic", topic);
    }

    app.get("/admin/help").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn help_links_open_and_name_the_place_the_way_the_sidebar_does(app: Application) {
    let role = Role::preset("owner").await.unwrap();
    let owner = create!(User::factory().role(&role) {}).await.unwrap();
    let page = app.get("/admin/help").acting_as(&owner).await;
    let props = serde_json::to_value(&page.assert_inertia().page().props).unwrap();

    let mut names = BTreeMap::new();
    for section in props["admin"]["settings"].as_array().unwrap() {
        let label = section["label"].as_str().unwrap();
        let tabs = section["tabs"].as_array().unwrap();
        for tab in tabs {
            let href = tab["href"].as_str().unwrap().to_owned();
            let name = tab["label"].as_str().unwrap();
            names.insert(
                href,
                if name == label || name == "App Integrations" {
                    format!("Settings → {label}")
                } else {
                    format!("Settings → {label} → {name}")
                },
            );
        }
    }

    let mut checked = 0;
    for faq in props["faqs"].as_array().unwrap() {
        let answer = faq["answer"].as_str().unwrap();
        let mut plain = answer.split('[').next().unwrap().to_owned();
        for part in answer.split('[').skip(1) {
            let (label, rest) = part.split_once("](").unwrap();
            let (href, after) = rest.split_once(')').unwrap();
            plain.push_str(after);
            app.get(href).acting_as(&owner).await.assert_ok();
            if let Some(name) = names.get(href) {
                assert_eq!(label, name);
                checked += 1;
            }
        }
        assert!(!plain.contains("Settings → "), "{answer}");
    }
    assert!(checked > 10);
}
