use app::models::{
    Activity, ContentStatus, HasPublishing, HasRevisions, HasSlugs, Page, PublishingStatus, Record, User,
};
use app::services::{content_actions, content_drafts, settings};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::drafts::{form, live, product, product_type, put, text_block, user_with};

fn in_days(days: i64) -> String {
    (laravel::now() + (days * 24).hours())
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

async fn end_page(page: &Page, at: &str) -> Page {
    let mut metadata = page.metadata.clone().unwrap();
    metadata["unpublish_at"] = json!(at);
    update!(Page::query().filter(Page::id.eq(page.id)) { metadata: Some(metadata) })
        .await
        .unwrap();

    Page::find(page.id).await.unwrap().unwrap()
}

async fn end_record(record: &Record, at: &str) -> Record {
    let mut metadata = record.metadata.clone().unwrap();
    metadata["unpublish_at"] = json!(at);
    update!(Record::query().filter(Record::id.eq(record.id)) { metadata: Some(metadata) })
        .await
        .unwrap();

    Record::find(record.id).await.unwrap().unwrap()
}

async fn save(app: &Application, editor: &User, page: &Page, changes: Value) -> TestResponse {
    let form = form(page, changes).await;

    put(app, editor, &format!("/admin/pages/{}", page.id), form).await
}

#[laravel::test]
async fn a_page_leaves_the_site_on_its_date(app: Application) {
    let editor = user_with("editor").await;
    let page = live("Winter sale").await;
    save(&app, &editor, &page, json!({ "unpublish_at": in_days(2) }))
        .await
        .assert_valid(&[]);
    app.get("/winter-sale").await.assert_ok();
    app.get("/winter-sale").await.assert_ok();
    app.get("/sitemap.xml").await.assert_see("/winter-sale");

    app.travel(49.hours());
    app.get("/winter-sale").await.assert_not_found();
    assert!(!app.get("/sitemap.xml").await.text().contains("/winter-sale"));
    let ended = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(ended.status, ContentStatus::Published);
    assert_eq!(ended.computed_status(), PublishingStatus::Ended);

    app.get("/admin/pages?status=ended")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("pages.data", 1)
        .equals("pages.data.0.status.label", "Ended");
    app.get("/admin/pages?status=published")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("pages.data", 0);
}

#[laravel::test]
async fn cached_copies_expire_on_the_date(app: Application) {
    let page = live("Winter sale").await;
    end_page(
        &page,
        &(laravel::now() + 10.minutes())
            .strftime("%Y-%m-%dT%H:%M:%SZ")
            .to_string(),
    )
    .await;
    app.get("/winter-sale").await.assert_header("x-page-cache", "miss");
    app.get("/winter-sale").await.assert_header("x-page-cache", "hit");
    app.get("/sitemap.xml").await.assert_see("/winter-sale");

    app.travel(11.minutes());
    app.get("/winter-sale").await.assert_not_found();
    assert!(!app.get("/sitemap.xml").await.text().contains("/winter-sale"));
}

#[laravel::test]
async fn the_sitemap_gains_a_scheduled_page_on_time(app: Application) {
    let page = live("Spring sale").await;
    update!(Page::query().filter(Page::id.eq(page.id)) { published_at: Some(laravel::now() + 10.minutes()) })
        .await
        .unwrap();
    assert!(!app.get("/sitemap.xml").await.text().contains("/spring-sale"));

    app.travel(11.minutes());
    app.get("/sitemap.xml").await.assert_see("/spring-sale");
}

#[laravel::test]
async fn an_ended_product_leaves_its_list(app: Application) {
    let products = product_type(false).await;
    update!(app::models::RecordType::query() { has_index_page: true })
        .await
        .unwrap();
    let chair = product(&products, "Chair").await;
    product(&products, "Stool").await;
    let chair = end_record(&chair, &in_days(-1)).await;

    app.get("/products").await.assert_see("Stool").assert_dont_see("Chair");
    app.get("/products/chair").await.assert_not_found();
    assert!(!chair.is_live_in_locale(None).await.unwrap());
}

#[laravel::test]
async fn the_date_has_to_make_sense(app: Application) {
    let editor = user_with("editor").await;
    let page = live("Winter sale").await;

    for (changes, message) in [
        (json!({ "unpublish_at": "soon" }), "Choose a valid date."),
        (
            json!({ "unpublish_at": in_days(-1) }),
            "The take-down date must be in the future.",
        ),
        (
            json!({ "status": "scheduled", "published_at": in_days(3), "unpublish_at": in_days(2) }),
            "The take-down date must be after the publish date.",
        ),
    ] {
        save(&app, &editor, &page, changes)
            .await
            .assert_invalid_messages(&[("unpublish_at", message)]);
    }

    let past = in_days(-1);
    let ended = end_page(&page, &past).await;
    save(
        &app,
        &editor,
        &ended,
        json!({ "unpublish_at": past, "blocks": text_block("Fixed typo") }),
    )
    .await
    .assert_valid(&[]);
    let ended = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(ended.computed_status(), PublishingStatus::Ended);

    save(&app, &editor, &ended, json!({ "unpublish_at": null }))
        .await
        .assert_valid(&[]);
    let back = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(back.computed_status(), PublishingStatus::Published);
    assert!(back.metadata.unwrap().get("unpublish_at").is_none());
    let last: Option<Activity> = Activity::query().latest(Activity::id).first().await.unwrap();
    assert_eq!(last.unwrap().event, "page.published");
}

#[laravel::test]
async fn publishing_from_the_list_brings_an_ended_page_back(app: Application) {
    let editor = user_with("editor").await;
    let page = live("Winter sale").await;
    end_page(&page, &in_days(-1)).await;

    app.post("/admin/pages/bulk")
        .json(json!({ "action": "publish", "ids": [page.id] }))
        .acting_as(&editor)
        .await
        .assert_redirect();

    app.get("/winter-sale").await.assert_ok();
    assert_eq!(Page::find(page.id).await.unwrap().unwrap().unpublish_at(), None);
}

#[laravel::test]
async fn drafts_history_and_copies_treat_the_date_as_a_publishing_setting(app: Application) {
    let editor = user_with("editor").await;
    let page = live("Winter sale").await;
    let address = format!("/admin/pages/{}", page.id);
    let date = in_days(5);
    let drafted = form(&page, json!({ "unpublish_at": date })).await;
    put(&app, &editor, &format!("{address}/draft"), drafted)
        .await
        .assert_valid(&[]);
    assert_eq!(Page::find(page.id).await.unwrap().unwrap().unpublish_at(), None);
    assert_eq!(
        content_drafts::all().await.unwrap()[0].content["unpublish_at"],
        json!(date)
    );
    app.get(format!("{address}/edit"))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.unpublish_at", date.clone());

    save(&app, &editor, &page, json!({ "unpublish_at": date }))
        .await
        .assert_valid(&[]);
    let page = Page::find(page.id).await.unwrap().unwrap();
    assert!(page.unpublish_at().is_some());
    assert!(
        page.revision_snapshot().await.unwrap()["metadata"]
            .get("unpublish_at")
            .is_none()
    );

    let copy = content_actions::duplicate_page(&page, "Copy").await.unwrap();
    assert_eq!(copy.unpublish_at(), None);
    assert_eq!(copy.published_locales(), ["en"]);
}

#[laravel::test]
async fn the_homepage_cannot_have_a_date(app: Application) {
    let editor = user_with("editor").await;
    let page = live("Welcome").await;
    settings::set(vec![("home_page_id".to_owned(), json!(page.id))])
        .await
        .unwrap();

    save(&app, &editor, &page, json!({ "unpublish_at": in_days(2) }))
        .await
        .assert_invalid_messages(&[("unpublish_at", "The homepage can’t have a take-down date.")]);

    let owner = user_with("owner").await;
    let sale = live("Winter sale").await;
    end_page(&sale, &in_days(2)).await;
    app.put("/admin/settings/general")
        .json(json!({
            "languages": ["en"],
            "home_page_id": sale.id,
            "contact_email": "",
            "currency": "USD",
            "allow_registration": false,
            "require_two_factor": false,
            "page_cache": true,
        }))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("home_page_id", "This page has a take-down date. Remove it first.")]);
}

#[laravel::test]
async fn a_scheduled_time_survives_opening_and_saving(app: Application) {
    let editor = user_with("editor").await;
    let page = live("Winter sale").await;
    let starts = "2099-01-01T05:00:00Z";
    save(
        &app,
        &editor,
        &page,
        json!({ "status": "scheduled", "published_at": starts }),
    )
    .await
    .assert_valid(&[]);

    let stored = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(stored.published_at.unwrap().to_string(), starts);
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.published_at", starts);
}

#[laravel::test]
async fn a_job_posting_says_when_it_closes(app: Application) {
    let jobs = product_type(false).await;
    update!(app::models::RecordType::query() { key: "job", slug_prefix: "jobs", sellable: false })
        .await
        .unwrap();
    let jobs = app::models::RecordType::find(jobs.id).await.unwrap().unwrap();
    let job = product(&jobs, "Carpenter").await;
    let closes = in_days(9);
    end_record(&job, &closes).await;

    app.get(format!("/jobs/{}", job.slug().await.unwrap()))
        .await
        .assert_ok()
        .assert_see(&format!(r#""validThrough":"{}"#, closes.trim_end_matches('Z')));
}
