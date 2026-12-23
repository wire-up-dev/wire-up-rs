use app::models::behaviours::BlockInput;
use app::models::{Block, HasBlocks, HasSeo, Page, Record, RecordType, Revision, Role, Submission, User};
use app::services::content_actions;
use app::services::site_forms;
use app::services::site_search_query;
use laravel::db::Json;
use laravel::mail;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::drafts::{form, live, product, product_type, put, user_with};

const REFUSED: &str = "This block can’t be shown here. Its original was deleted, or you don’t have access to it.";

fn input(block_type: &str, content: Value) -> BlockInput {
    BlockInput {
        id: None,
        r#type: block_type.to_owned(),
        content: content.as_object().cloned().unwrap_or_default(),
    }
}

fn text(body: &str) -> BlockInput {
    input(
        "rich-text",
        json!({ "anchor": "original", "body": { "en": format!("<p>{body}</p>") } }),
    )
}

fn link(id: i64) -> BlockInput {
    input("linked", json!({ "block": id, "anchor": "" }))
}

async fn first_block<C: HasBlocks>(content: &C) -> Block {
    content.block_rows().await.unwrap().remove(0)
}

async fn page_with(title: &str, blocks: &[BlockInput]) -> Page {
    let page = live(title).await;
    page.update_blocks(blocks).await.unwrap();

    page
}

async fn staff(abilities: &[&str]) -> User {
    let role = create!(Role::factory() {
        key: "limited",
        name: "Limited",
        abilities: Json(abilities.iter().map(|ability| (*ability).to_owned()).collect::<Vec<_>>()),
    })
    .await
    .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn sent(blocks: &[(Option<i64>, &str, Value)]) -> Value {
    blocks
        .iter()
        .map(|(id, block_type, content)| json!({ "id": id, "type": block_type, "content": content }))
        .collect()
}

fn toast(response: &TestResponse) -> String {
    response.assert_redirect();
    response.session("toast").unwrap()["text"].as_str().unwrap().to_owned()
}

#[laravel::test]
async fn editing_the_original_changes_every_page_that_shows_it(app: Application) {
    let editor = user_with("editor").await;
    let home = page_with("Home", &[text("First offer")]).await;
    let original = first_block(&home).await;
    let about = page_with(
        "About",
        &[input("linked", json!({ "block": original.id, "anchor": "offer" }))],
    )
    .await;
    page_with("Contact", &[link(original.id)]).await;

    let html = app.get("/about").await.assert_ok().text();
    assert!(html.contains("First offer"));
    assert!(html.contains(r#"data-block="rich-text""#));
    assert!(html.contains(r#"id="offer""#));
    assert!(!html.contains(r#"id="original""#));
    app.get("/about").await.assert_header("x-page-cache", "hit");
    assert!(
        app.get("/about")
            .header("accept", "text/markdown")
            .await
            .text()
            .contains("First offer")
    );
    assert_eq!(about.plain_text(None).await.unwrap(), "First offer");

    let changed = form(
        &home,
        json!({ "blocks": sent(&[(Some(original.id), "rich-text", json!({ "body": { "en": "<p>Second offer</p>" } }))]) }),
    )
    .await;
    put(&app, &editor, &format!("/admin/pages/{}", home.id), changed)
        .await
        .assert_valid(&[]);

    for path in ["/about", "/contact"] {
        let html = app.get(path).await.text();
        assert!(html.contains("Second offer"), "{path}");
        assert!(!html.contains("First offer"), "{path}");
    }
}

#[laravel::test]
async fn a_linked_contact_form_remembers_the_page_it_was_sent_from(app: Application) {
    let _mail = mail::fake();
    let _queue = queue::fake();
    let home = page_with(
        "Home",
        &[input(
            "contact-form",
            json!({ "formName": "Sales", "recipient": "owner@acme.test" }),
        )],
    )
    .await;
    let about = page_with("About", &[link(first_block(&home).await.id)]).await;
    let shown = first_block(&about).await;
    let started = site_forms::started_token();
    app.travel(5.seconds());

    let html = app.get("/about").await.text();
    assert!(html.contains(&format!(r#"action="/forms/{}""#, shown.id)));

    app.post(format!("/forms/{}", shown.id))
        .from("/about")
        .form(json!({
            "_form": format!("form-{}", shown.id),
            "_started": started,
            "_locale": "en",
            "website": "",
            "name": "Ada Lovelace",
            "email": "ada@example.com",
            "message": "Hello",
        }))
        .await
        .assert_redirect_to(format!("/about#form-{}", shown.id));

    let stored = Submission::query().first().await.unwrap().unwrap();
    assert_eq!(stored.page_id, Some(about.id));
    assert_eq!(stored.block_id, Some(shown.id));
    assert_eq!(stored.form_name.as_deref(), Some("Sales"));
}

#[laravel::test]
async fn removing_the_original_block_leaves_a_copy_on_every_page(app: Application) {
    let editor = user_with("editor").await;
    let home = page_with("Home", &[text("Our offer"), text("Stays")]).await;
    let [original, stays] = home.block_rows().await.unwrap().try_into().unwrap();
    let about = page_with(
        "About",
        &[input("linked", json!({ "block": original.id, "anchor": "offer" }))],
    )
    .await;
    let contact = page_with("Contact", &[text("Live text")]).await;
    let draft = form(
        &contact,
        json!({ "blocks": sent(&[(None, "linked", json!({ "block": original.id }))]) }),
    )
    .await;
    put(&app, &editor, &format!("/admin/pages/{}/draft", contact.id), draft)
        .await
        .assert_valid(&[]);

    let without = form(
        &home,
        json!({ "blocks": sent(&[(Some(stays.id), "rich-text", stays.content.clone().unwrap())]) }),
    )
    .await;
    put(&app, &editor, &format!("/admin/pages/{}", home.id), without)
        .await
        .assert_valid(&[]);

    assert!(Block::find(original.id).await.unwrap().is_none());
    let copy = first_block(&about).await;
    assert_eq!(copy.r#type, "rich-text");
    assert_eq!(
        copy.content,
        Some(json!({ "anchor": "offer", "body": { "en": "<p>Our offer</p>" } }))
    );
    let draft = Revision::query()
        .filter(Revision::source.eq("draft"))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(draft.content["blocks"][0]["type"], "rich-text");
    assert_eq!(draft.content["blocks"][0]["content"]["body"]["en"], "<p>Our offer</p>");
}

#[laravel::test]
async fn deleting_the_originals_page_or_record_says_how_many_pages_keep_a_copy(app: Application) {
    let admin = user_with("developer").await;
    let products = product_type(false).await;
    let chair = product(&products, "Chair").await;
    chair.update_blocks(&[text("Chair offer")]).await.unwrap();
    let first = page_with("First", &[text("First offer")]).await;
    let second = page_with("Second", &[link(first_block(&first).await.id)]).await;
    let about = page_with(
        "About",
        &[
            link(first_block(&first).await.id),
            link(first_block(&first).await.id),
            link(first_block(&chair).await.id),
        ],
    )
    .await;

    let response = app
        .post("/admin/pages/bulk")
        .json(json!({ "action": "delete", "ids": [first.id, second.id] }))
        .from("/admin/pages")
        .acting_as(&admin)
        .await;
    assert_eq!(
        toast(&response),
        "2 pages deleted. 1 page keeps a copy of a linked block."
    );

    let response = app
        .delete(format!("/admin/records/products/{}", chair.id))
        .from("/admin/records/products")
        .acting_as(&admin)
        .await;
    assert_eq!(
        toast(&response),
        "Products deleted successfully. 1 page keeps a copy of a linked block."
    );

    let html = app.get("/about").await.text();
    assert_eq!(html.matches("<p>First offer</p>").count(), 2);
    assert!(html.contains("Chair offer"));

    let response = app
        .delete(format!("/admin/pages/{}", about.id))
        .from("/admin/pages")
        .acting_as(&admin)
        .await;
    assert_eq!(toast(&response), "Page deleted successfully.");
}

#[laravel::test]
async fn the_editor_names_the_original_and_the_pages_that_show_it(app: Application) {
    let editor = user_with("editor").await;
    let home = page_with("Home", &[text("Our offer")]).await;
    let original = first_block(&home).await;
    let about = page_with("About", &[link(original.id), link(original.id)]).await;
    page_with("Contact", &[link(original.id)]).await;

    app.get(format!("/admin/pages/{}/edit", home.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("linked_blocks.originals", json!({}))
        .equals(
            &format!("linked_blocks.places.{}", original.id),
            json!(["About", "Contact"]),
        );
    app.get(format!("/admin/pages/{}/edit", about.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("blocks.0.type", "linked")
        .equals("linked_blocks.places", json!({}))
        .equals(
            &format!("linked_blocks.originals.{}", original.id),
            json!({
                "label": "Rich Text",
                "summary": "Our offer",
                "page": "Home",
                "edit_url": format!("/admin/pages/{}/edit", home.id),
                "can_copy": true,
            }),
        );
}

#[laravel::test]
async fn the_block_picker_offers_the_original_behind_a_link(app: Application) {
    let editor = user_with("editor").await;
    let mut home = page_with("Home", &[text("Our offer")]).await;
    let original = first_block(&home).await;
    let about = page_with("About", &[link(original.id)]).await;
    let shown = first_block(&about).await;
    update!(home {
        status: app::models::ContentStatus::Draft
    })
    .await
    .unwrap();

    app.get(format!("/admin/block-sources/page/{}", about.id))
        .acting_as(&editor)
        .await
        .assert_json_path("public", true)
        .assert_json_path("blocks.0.id", original.id)
        .assert_json_path("blocks.0.summary", "Our offer");
    app.get(format!("/admin/block-sources/page/{}", home.id))
        .acting_as(&editor)
        .await
        .assert_json_path("public", false);
    app.get(format!("/admin/blocks/{}", original.id))
        .acting_as(&editor)
        .await
        .assert_json_path("original.page", "Home");
    app.get(format!("/admin/blocks/{}", shown.id))
        .acting_as(&editor)
        .await
        .assert_status(404);

    assert!(app.get("/about").await.text().contains("Our offer"));
}

#[laravel::test]
async fn staff_cannot_link_a_block_they_may_not_open(app: Application) {
    let editor = staff(&["pages.view", "pages.edit"]).await;
    let products = product_type(false).await;
    let chair = product(&products, "Chair").await;
    chair.update_blocks(&[text("Chair offer")]).await.unwrap();
    let original = first_block(&chair).await;
    let about = page_with("About", &[]).await;
    let url = format!("/admin/pages/{}", about.id);
    let linking = json!({ "blocks": sent(&[(None, "linked", json!({ "block": original.id }))]) });

    put(&app, &editor, &url, form(&about, linking.clone()).await)
        .await
        .assert_invalid_messages(&[("blocks.0.type", REFUSED)]);
    let preview = app
        .post(format!("{url}/preview"))
        .json(form(&about, linking).await)
        .acting_as(&editor)
        .await
        .json();
    app.get(preview["url"].as_str().unwrap())
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_dont_see("Chair offer");
    put(
        &app,
        &editor,
        &url,
        form(
            &about,
            json!({ "blocks": sent(&[(None, "linked", json!({ "block": 999_999 }))]) }),
        )
        .await,
    )
    .await
    .assert_invalid_messages(&[("blocks.0.type", REFUSED)]);

    about.update_blocks(&[link(original.id)]).await.unwrap();
    let shown = first_block(&about).await;
    let kept = form(
        &about,
        json!({ "blocks": sent(&[(Some(shown.id), "linked", json!({ "block": original.id }))]) }),
    )
    .await;
    put(&app, &editor, &url, kept).await.assert_valid(&[]);
    app.get(format!("/admin/pages/{}/edit", about.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals(
            &format!("linked_blocks.originals.{}.edit_url", original.id),
            json!(null),
        )
        .equals(&format!("linked_blocks.originals.{}.can_copy", original.id), false);
}

#[laravel::test]
async fn an_original_that_turns_private_disappears_from_the_site_for_good(app: Application) {
    let products = product_type(false).await;
    let chair = product(&products, "Chair").await;
    chair.update_blocks(&[text("Chair offer")]).await.unwrap();
    let about = page_with("About", &[link(first_block(&chair).await.id)]).await;
    app.get("/about").await.assert_see("Chair offer");

    let mut products: RecordType = products;
    update!(products { admin_only: true }).await.unwrap();
    app.get("/about").await.assert_ok().assert_dont_see("Chair offer");

    content_actions::delete::<Record>(chair).await.unwrap();
    app.get("/about").await.assert_ok().assert_dont_see("Chair offer");
    assert_eq!(first_block(&about).await.r#type, "linked");
}

#[laravel::test]
async fn links_to_links_and_lost_originals_show_nothing(app: Application) {
    let home = page_with("Home", &[text("Our offer")]).await;
    let about = page_with("About", &[link(first_block(&home).await.id)]).await;
    page_with(
        "Contact",
        &[
            link(first_block(&about).await.id),
            link(999_999),
            input("linked", json!({ "block": null })),
        ],
    )
    .await;

    let html = app.get("/contact").await.assert_ok().text();
    assert!(!html.contains("Our offer"));
    assert!(!html.contains("data-block="));
}

#[laravel::test]
async fn a_copied_page_keeps_its_links_and_search_finds_only_the_original(app: Application) {
    let home = page_with("Home", &[text("Marmalade offer")]).await;
    let original = first_block(&home).await;
    let about = page_with("About", &[link(original.id)]).await;
    let copy = content_actions::duplicate_page(&about, "About again").await.unwrap();

    let shown = first_block(&copy).await;
    assert_eq!(shown.r#type, "linked");
    assert_eq!(shown.content.unwrap()["block"], original.id);

    let groups = site_search_query::search("marmalade", &["pages".to_owned()], 4, true)
        .await
        .unwrap();
    assert_eq!(groups[0].total, 1);
    app.get("/about").await.assert_see("Marmalade offer");
}
