use std::collections::BTreeMap;

use app::http::handlers::pages::{HOME_PAGE_KEPT, PAGE_DELETED};
use app::models::behaviours::BlockInput;
use app::models::{
    Activity, Block, Category, Content, ContentStatus, HasBlocks, HasCategories, HasMedia, HasPublishing, HasSlugs,
    HasTranslations, Media, Mediable, Page, Role, Translation, User,
};
use app::services::settings;
use laravel::db::{self, Json, col, values};
use laravel::model::{MorphType, create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Map, json};

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn viewer() -> User {
    let role = create!(Role::factory() {
        key: "page-viewer",
        name: "Page viewer",
        abilities: Json(vec!["pages.view".to_owned()]),
    })
    .await
    .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn titled(title: &str) -> Page {
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();

    page
}

async fn category(name: &str) -> Category {
    let category = Category::factory().create().await.unwrap();
    create!(Translation {
        translatable_type: MorphType::of::<Category>(),
        translatable_id: category.id,
        locale: "en",
        key: "name",
        body: name,
    })
    .await
    .unwrap();

    category
}

async fn events() -> Vec<String> {
    Activity::query()
        .order_by(Activity::id)
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect()
}

fn toast(response: &TestResponse) -> (String, String) {
    let toast = response.session("toast").unwrap();

    (
        toast["text"].as_str().unwrap().to_owned(),
        toast["variant"].as_str().unwrap().to_owned(),
    )
}

#[laravel::test]
async fn the_pages_list_filters_searches_and_sorts(app: Application) {
    let author = viewer().await;
    let about = titled("About").await;
    let contact = titled("Contact").await;
    let mut later = titled("Launch").await;
    update!(later {
        status: ContentStatus::Published,
        published_at: laravel::now() + 2.days(),
    })
    .await
    .unwrap();
    settings::set([("home_page_id".to_owned(), json!(about.id))])
        .await
        .unwrap();

    let page = app.get("/admin/pages").acting_as(&author).await;
    let page = page.assert_ok().assert_inertia();
    page.component("Pages/Index")
        .has_count("pages.data", 3)
        .has_count("statuses", 7)
        .equals("pages.data.0.title", "Launch")
        .equals("pages.data.0.status.value", "scheduled")
        .equals("pages.data.2.deletable", false)
        .equals("pages.data.1.url", "/contact")
        .equals("can.create", false)
        .equals("can.delete", false)
        .equals("filters.sort", "updated_at");

    db::table("pages")
        .filter(col("id").eq(about.id))
        .update(values! { updated_at: laravel::now().timestamp() + 1.hours() })
        .await
        .unwrap();
    app.get("/admin/pages")
        .acting_as(&author)
        .await
        .assert_inertia()
        .equals("pages.data.0.title", "About");

    app.get("/admin/pages?status=scheduled")
        .acting_as(&author)
        .await
        .assert_inertia()
        .has_count("pages.data", 1);
    app.get("/admin/pages?q=cont")
        .acting_as(&author)
        .await
        .assert_inertia()
        .has_count("pages.data", 1)
        .equals("pages.data.0.id", contact.id);
    app.get("/admin/pages?sort=title&direction=asc")
        .acting_as(&author)
        .await
        .assert_inertia()
        .equals("pages.data.0.title", "About")
        .equals("pages.data.2.title", "Launch")
        .equals("filters.sort", "title");
    app.get("/admin/pages?q=t&status=draft&sort=title&direction=desc")
        .acting_as(&author)
        .await
        .assert_inertia()
        .has_count("pages.data", 2)
        .equals("pages.data.0.title", "Contact");
}

#[laravel::test]
async fn staff_create_a_draft_page_and_land_in_its_editor(app: Application) {
    let editor = user_with("editor").await;

    app.post("/admin/pages")
        .json(json!({ "title": "" }))
        .acting_as(&editor)
        .await
        .assert_invalid(&["title"]);

    let response = app
        .post("/admin/pages")
        .json(json!({ "title": "Our story" }))
        .acting_as(&editor)
        .await;
    let page = Page::query().latest(Page::id).first().await.unwrap().unwrap();

    response.assert_redirect_to(format!("/admin/pages/{}/edit", page.id));
    assert_eq!(page.status, ContentStatus::Draft);
    assert_eq!(page.published_locales(), vec!["en".to_owned()]);
    assert_eq!(page.translation("title").await.unwrap(), "Our story");
    assert_eq!(page.slug().await.unwrap(), "our-story");
    assert_eq!(events().await, vec!["page.created"]);
}

#[laravel::test]
async fn duplicating_copies_the_content_into_a_new_draft(app: Application) {
    let editor = user_with("editor").await;
    let mut source = titled("Pricing").await;
    update!(source {
        status: ContentStatus::Published,
        published_at: laravel::now(),
    })
    .await
    .unwrap();
    source
        .update_blocks(&[BlockInput {
            id: None,
            r#type: "rich-text".into(),
            content: Map::new(),
        }])
        .await
        .unwrap();
    let news = category("News").await;
    source.attach_categories(&[news.id]).await.unwrap();

    let response = app
        .post(format!("/admin/pages/{}/duplicate", source.id))
        .json(json!({ "title": "Pricing 2027" }))
        .acting_as(&editor)
        .await;
    let copy = Page::query().latest(Page::id).first().await.unwrap().unwrap();

    response.assert_redirect_to(format!("/admin/pages/{}/edit", copy.id));
    assert_ne!(copy.id, source.id);
    assert_eq!(copy.status, ContentStatus::Draft);
    assert_eq!(copy.translation("title").await.unwrap(), "Pricing 2027");
    assert_eq!(copy.slug().await.unwrap(), "pricing-2027");
    assert_eq!(Block::query().filter(copy.block_owner()).count().await.unwrap(), 1);
    assert_eq!(copy.category_ids().await.unwrap(), vec![news.id]);
    assert_eq!(events().await, vec!["page.duplicated"]);
}

#[laravel::test]
async fn deleting_a_page_keeps_the_homepage(app: Application) {
    let editor = user_with("editor").await;
    let home = titled("Home").await;
    let old = titled("Old").await;
    settings::set([("home_page_id".to_owned(), json!(home.id))])
        .await
        .unwrap();

    let refused = app
        .delete(format!("/admin/pages/{}", home.id))
        .from("/admin/pages")
        .acting_as(&editor)
        .await;
    refused.assert_redirect_to("/admin/pages");
    assert_eq!(toast(&refused), (HOME_PAGE_KEPT.to_owned(), "danger".to_owned()));
    assert!(Page::find(home.id).await.unwrap().is_some());

    let deleted = app
        .delete(format!("/admin/pages/{}", old.id))
        .from("/admin/pages")
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&deleted).0, PAGE_DELETED);
    assert!(Page::find(old.id).await.unwrap().is_none());
    assert_eq!(events().await, vec!["page.deleted"]);
}

#[laravel::test]
async fn bulk_publish_and_unpublish_skip_pages_already_there(app: Application) {
    let editor = user_with("editor").await;
    let draft = titled("Draft").await;
    let mut live = titled("Live").await;
    update!(live {
        status: ContentStatus::Published,
        published_at: laravel::now() - 1.days(),
    })
    .await
    .unwrap();
    let ids = json!([draft.id, live.id]);

    let published = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "publish", "ids": ids }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&published).0, "1 page published.");
    assert_eq!(
        Page::find(draft.id).await.unwrap().unwrap().computed_status(),
        app::models::PublishingStatus::Published
    );

    let again = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "publish", "ids": ids }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&again).0, "The selected pages are already published.");

    let unpublished = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "unpublish", "ids": ids }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&unpublished).0, "2 pages unpublished.");
    assert_eq!(
        events().await,
        vec!["page.published", "page.unpublished", "page.unpublished"]
    );
}

#[laravel::test]
async fn bulk_add_to_category_counts_only_new_links(app: Application) {
    let editor = user_with("editor").await;
    let first = titled("First").await;
    let second = titled("Second").await;
    let news = category("News").await;
    first.attach_categories(&[news.id]).await.unwrap();
    let ids = json!([first.id, second.id]);

    app.post("/admin/pages/bulk")
        .json(json!({ "action": "category", "ids": ids, "category_id": 999 }))
        .acting_as(&editor)
        .await
        .assert_invalid(&["category_id"]);

    let added = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "category", "ids": ids, "category_id": news.id }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&added).0, "1 page added to News.");
    assert_eq!(second.category_ids().await.unwrap(), vec![news.id]);
    assert_eq!(events().await, vec!["page.updated"]);
}

#[laravel::test]
async fn bulk_delete_keeps_the_homepage_and_warns(app: Application) {
    let owner = user_with("owner").await;
    let home = titled("Home").await;
    let spare = titled("Spare").await;
    settings::set([("home_page_id".to_owned(), json!(home.id))])
        .await
        .unwrap();

    let response = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "delete", "ids": [home.id, spare.id] }))
        .acting_as(&owner)
        .await;
    let (text, variant) = toast(&response);

    assert!(text.starts_with("1 page deleted. The homepage was kept."));
    assert_eq!(variant, "warning");
    assert!(Page::find(home.id).await.unwrap().is_some());
    assert!(Page::find(spare.id).await.unwrap().is_none());
}

#[laravel::test]
async fn going_back_keeps_https_behind_a_local_proxy(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("Proxied").await;

    app.delete(format!("/admin/pages/{}", page.id))
        .header("x-forwarded-proto", "https")
        .header("referer", "https://localhost/admin/pages")
        .acting_as(&editor)
        .await
        .assert_redirect_to("https://localhost/admin/pages");

    let other = titled("Spoofed").await;
    let spoofed = app
        .delete(format!("/admin/pages/{}", other.id))
        .with_ip([203, 0, 113, 7])
        .header("x-forwarded-proto", "https")
        .header("referer", "https://localhost/admin/pages")
        .acting_as(&editor)
        .await;

    assert!(!spoofed.header("location").unwrap_or_default().starts_with("https://"));
}

#[laravel::test]
async fn the_pages_list_sorts_by_dates_and_links_the_live_homepage(app: Application) {
    let author = viewer().await;
    let mut home = titled("Home").await;
    update!(home {
        status: ContentStatus::Published,
        published_at: laravel::now() - 1.days(),
        updated_at: laravel::now() - 3.days(),
    })
    .await
    .unwrap();
    app.travel(1.minutes());
    titled("Later").await;
    settings::set([("home_page_id".to_owned(), json!(home.id))])
        .await
        .unwrap();
    let titles = async |query: &str| -> Vec<String> {
        app.get(format!("/admin/pages{query}"))
            .acting_as(&author)
            .await
            .assert_inertia()
            .prop("pages.data")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["title"].as_str().unwrap().to_owned())
            .collect()
    };

    assert_eq!(titles("?sort=updated_at&direction=desc").await, ["Later", "Home"]);
    assert_eq!(titles("?sort=updated_at&direction=asc").await, ["Home", "Later"]);
    assert_eq!(titles("?sort=created_at&direction=asc").await, ["Home", "Later"]);
    app.get("/admin/pages?sort=created_at&direction=asc")
        .acting_as(&author)
        .await
        .assert_inertia()
        .equals("pages.data.0.url", "/");
}

#[laravel::test]
async fn bulk_unpublish_skips_drafts_delete_reports_plainly_and_unknown_actions_fail(app: Application) {
    let owner = user_with("owner").await;
    let draft = titled("Draft").await;
    let spare = titled("Spare").await;

    let unpublished = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "unpublish", "ids": [draft.id] }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&unpublished).0, "The selected pages are already drafts.");

    let deleted = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "delete", "ids": [spare.id] }))
        .acting_as(&owner)
        .await;
    assert_eq!(toast(&deleted), ("1 page deleted.".to_owned(), "success".to_owned()));
    assert!(Page::find(spare.id).await.unwrap().is_none());

    app.post("/admin/pages/bulk")
        .json(json!({ "action": "archive", "ids": [draft.id] }))
        .acting_as(&owner)
        .await
        .assert_status(422);
}

#[laravel::test]
async fn the_pages_list_offers_languages_and_filters_published_pages(app: Application) {
    let author = viewer().await;
    update!(app::models::Locale::query().filter(app::models::Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    titled("Draft").await;
    let mut live = titled("Live").await;
    update!(live {
        status: ContentStatus::Published,
        published_at: laravel::now() - 1.days(),
    })
    .await
    .unwrap();

    app.get("/admin/pages?status=published")
        .acting_as(&author)
        .await
        .assert_inertia()
        .has_count("pages.data", 1)
        .equals("pages.data.0.title", "Live")
        .equals(
            "locales",
            json!([{ "code": "en", "name": "English" }, { "code": "fr", "name": "French" }]),
        );
    app.get("/admin/pages?status=private")
        .acting_as(&author)
        .await
        .assert_inertia()
        .has_count("pages.data", 0);
}

#[laravel::test]
async fn bulk_unpublish_turns_scheduled_pages_into_drafts_and_categories_leave_status_alone(app: Application) {
    let editor = user_with("editor").await;
    let draft = titled("Draft").await;
    let mut live = titled("Live").await;
    let went_live = laravel::now() - 1.days();
    update!(live {
        status: ContentStatus::Published,
        published_at: went_live.clone()
    })
    .await
    .unwrap();
    let mut scheduled = titled("Soon").await;
    update!(scheduled {
        status: ContentStatus::Published,
        published_at: laravel::now() + 1.days()
    })
    .await
    .unwrap();
    let news = category("News").await;

    let added = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "category", "ids": [draft.id, live.id], "category_id": news.id }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&added).0, "2 pages added to News.");
    let live = Page::find(live.id).await.unwrap().unwrap();
    assert_eq!(live.status, ContentStatus::Published);
    assert_eq!(
        live.published_at.map(|at| at.as_second()),
        Some(went_live.timestamp().as_second())
    );
    assert_eq!(
        Page::find(draft.id).await.unwrap().unwrap().status,
        ContentStatus::Draft
    );

    let unpublished = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "unpublish", "ids": [live.id, scheduled.id] }))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&unpublished).0, "2 pages unpublished.");
    let scheduled = Page::find(scheduled.id).await.unwrap().unwrap();
    assert_eq!(scheduled.status, ContentStatus::Draft);
    assert!(scheduled.published_at.is_none());
    assert_eq!(Page::find(live.id).await.unwrap().unwrap().status, ContentStatus::Draft);
}

#[laravel::test]
async fn adding_a_page_to_a_category_keeps_its_other_categories(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("Live").await;
    let news = category("News").await;
    let guides = category("Guides").await;
    page.attach_categories(&[news.id]).await.unwrap();

    app.post("/admin/pages/bulk")
        .json(json!({ "action": "category", "ids": [page.id], "category_id": guides.id }))
        .acting_as(&editor)
        .await;

    let mut ids = Page::find(page.id)
        .await
        .unwrap()
        .unwrap()
        .category_ids()
        .await
        .unwrap();
    ids.sort_unstable();
    assert_eq!(ids, vec![news.id, guides.id]);
}

#[laravel::test]
async fn a_duplicate_page_carries_its_description_layout_media_and_other_languages(app: Application) {
    update!(app::models::Locale::query().filter(app::models::Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    let editor = user_with("editor").await;
    let mut source = titled("Pricing").await;
    update!(source {
        status: ContentStatus::Published,
        published_at: laravel::now(),
        metadata: json!({ "published_locales": ["en", "fr"], "layout": { "hideHeader": true } }),
    })
    .await
    .unwrap();
    source
        .store_translations(&BTreeMap::from([
            (
                "title".to_owned(),
                BTreeMap::from([
                    ("en".to_owned(), "Pricing".to_owned()),
                    ("fr".to_owned(), "Tarifs".to_owned()),
                ]),
            ),
            (
                "description".to_owned(),
                BTreeMap::from([("en".to_owned(), "What it costs".to_owned())]),
            ),
        ]))
        .await
        .unwrap();
    let media = Media::factory().create().await.unwrap();
    create!(Mediable {
        media_id: media.id,
        mediable_type: Page::media_owner(),
        mediable_id: source.id,
        locale: "en",
        role: Some("og_image".to_owned()),
    })
    .await
    .unwrap();

    app.post(format!("/admin/pages/{}/duplicate", source.id))
        .json(json!({ "title": "Pricing 2027" }))
        .acting_as(&editor)
        .await;
    let copy = Page::query().latest(Page::id).first().await.unwrap().unwrap();

    assert_eq!(copy.status, ContentStatus::Draft);
    assert!(copy.published_at.is_none());
    assert_eq!(
        copy.metadata,
        Some(json!({ "published_locales": ["en", "fr"], "layout": { "hideHeader": true } }))
    );
    let titles = copy.translations_for("title").await.unwrap();
    assert_eq!(titles.get("en").map(String::as_str), Some("Pricing 2027"));
    assert_eq!(titles.get("fr").map(String::as_str), Some("Copy of Tarifs"));
    assert_eq!(copy.translation("description").await.unwrap(), "What it costs");
    let copied = copy.mediable_rows().await.unwrap();
    assert_eq!(copied.len(), 1);
    assert_eq!(
        (copied[0].media_id, copied[0].role.as_deref()),
        (media.id, Some("og_image"))
    );
    let source = Page::find(source.id).await.unwrap().unwrap();
    assert_eq!(source.status, ContentStatus::Published);
    assert_eq!(source.translation("title").await.unwrap(), "Pricing");
}
