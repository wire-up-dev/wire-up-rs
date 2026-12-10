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
    assert_eq!(categories.len(), 5);
    assert_eq!(faqs.len(), 16);
    assert!(
        faqs.iter()
            .all(|faq| { categories.iter().any(|category| category["key"] == faq["category"]) })
    );
    assert!(
        faqs.iter()
            .any(|faq| faq["question"] == "How do I keep Wire Up up to date?")
    );

    app.get("/admin/help").await.assert_redirect_to("/login");
}
