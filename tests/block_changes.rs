use app::models::behaviours::{BlockInput, PublishingStatus};
use app::models::{Block, HasBlocks, HasPublishing, HasRevisions, Media, Page, User};
use app::services::admin_shell::Access;
use app::services::block_changes::{Action, BlockChange, Edited, EditedBlock, edit, prepare};
use app::services::content_actions::ManagedContent;
use app::services::redirects::Movable;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::drafts::{events, image, live, product, product_type, user_with};

struct Site {
    page: Page,
    editor: User,
    hero: i64,
    cards: i64,
    closing: i64,
}

fn input(block_type: &str, content: Value) -> BlockInput {
    BlockInput {
        id: None,
        r#type: block_type.to_owned(),
        content: content.as_object().cloned().unwrap(),
    }
}

async fn page_with(title: &str, blocks: &[BlockInput]) -> (Page, Vec<i64>) {
    let page = live(title).await;
    page.update_blocks(blocks).await.unwrap();
    let ids = page.block_rows().await.unwrap().iter().map(|block| block.id).collect();

    (page, ids)
}

async fn site() -> Site {
    let (page, ids) = page_with(
        "Editable",
        &[
            input(
                "hero",
                json!({ "heading": { "en": "Welcome", "nl": "Welkom" }, "align": "center" }),
            ),
            input(
                "feature-cards",
                json!({ "heading": { "en": "Features" }, "items": [
                    { "id": "c-1", "media": "icon", "icon": "bolt", "title": { "en": "Fast" }, "body": { "en": "<p>Quick.</p>" } },
                    { "id": "c-2", "media": "icon", "icon": "tag", "title": { "en": "Cheap" }, "body": { "en": "<p>Low.</p>" } },
                ] }),
            ),
            input("rich-text", json!({ "body": { "en": "<p>Closing words.</p>" } })),
        ],
    )
    .await;

    Site {
        page,
        editor: user_with("editor").await,
        hero: ids[0],
        cards: ids[1],
        closing: ids[2],
    }
}

async fn run<C: ManagedContent + Movable>(content: &mut C, user: &User, changes: Value) -> Edited {
    let changes: Vec<BlockChange> = serde_json::from_value(changes).unwrap();

    edit(content, &Access::of(user).await.unwrap(), &changes).await.unwrap()
}

async fn saved<C: ManagedContent + Movable>(content: &mut C, user: &User, changes: Value) -> bool {
    match run(content, user, changes).await {
        Edited::Saved(saved) => saved.changed,
        Edited::Refused(problem) => panic!("{problem}"),
    }
}

async fn refusal<C: ManagedContent + Movable>(content: &mut C, user: &User, changes: Value) -> String {
    match run(content, user, changes).await {
        Edited::Saved(_) => panic!("the change was saved"),
        Edited::Refused(problem) => problem,
    }
}

async fn content(id: i64) -> Value {
    Block::find(id).await.unwrap().unwrap().content.unwrap()
}

async fn types(page: &Page) -> Vec<String> {
    page.block_rows()
        .await
        .unwrap()
        .into_iter()
        .map(|block| block.r#type)
        .collect()
}

#[laravel::test]
async fn a_change_is_merged_into_one_block_and_one_item(_app: Application) {
    let mut site = site().await;
    let closing = content(site.closing).await;

    let changed = saved(
        &mut site.page,
        &site.editor,
        json!([
            { "action": "update", "block": site.hero, "content": { "heading": "Hello there" } },
            { "action": "update-item", "block": site.cards.to_string(), "item": "c-2", "content": { "title": { "en": "Affordable" } } },
        ]),
    )
    .await;

    assert!(changed);
    let hero = content(site.hero).await;
    assert_eq!(hero["heading"], json!({ "en": "Hello there", "nl": "Welkom" }));
    assert_eq!(hero["align"], "center");
    let items = &content(site.cards).await["items"];
    assert_eq!(items[0]["title"]["en"], "Fast");
    assert_eq!(
        items[1],
        json!({ "id": "c-2", "media": "icon", "icon": "tag", "title": { "en": "Affordable" }, "body": { "en": "<p>Low.</p>" } })
    );
    assert_eq!(content(site.closing).await, closing);
    assert_eq!(site.page.computed_status(), PublishingStatus::Published);
    assert_eq!(site.page.revision_rows().await.unwrap().len(), 2);
    assert_eq!(events().await, vec!["page.updated"]);

    saved(
        &mut site.page,
        &site.editor,
        json!([{ "action": "update", "block": site.hero, "content": { "align": null } }]),
    )
    .await;
    assert_eq!(content(site.hero).await["align"], Value::Null);
}

#[laravel::test]
async fn blocks_and_items_are_added_moved_and_removed_in_one_call(_app: Application) {
    let mut site = site().await;

    saved(
        &mut site.page,
        &site.editor,
        json!([
            { "action": "add", "type": "rich-text", "after": site.hero, "content": { "body": "<p>Intro</p>" } },
            { "action": "add", "type": "divider", "after": "new-1" },
            { "action": "add", "type": "spacer" },
            { "action": "move", "block": site.closing, "before": site.hero },
            { "action": "remove", "block": site.hero },
            { "action": "add-item", "block": site.cards, "before": "c-1", "content": { "media": "icon", "icon": "star", "title": "Loved" } },
            { "action": "add-item", "block": site.cards, "after": "c-1", "content": { "id": "c-mid", "title": "Middle" } },
            { "action": "add-item", "block": site.cards, "content": { "id": "c-end" } },
            { "action": "remove-item", "block": site.cards, "item": "c-2" },
        ]),
    )
    .await;

    assert_eq!(
        types(&site.page).await,
        vec!["rich-text", "rich-text", "divider", "feature-cards", "spacer"]
    );
    let rows = site.page.block_rows().await.unwrap();
    assert_eq!(rows[0].id, site.closing);
    assert_eq!(
        rows[1].content.as_ref().unwrap()["body"],
        json!({ "en": "<p>Intro</p>" })
    );
    assert!(Block::find(site.hero).await.unwrap().is_none());

    let items = content(site.cards).await["items"].clone();
    let ids: Vec<&str> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids[0].len(), 36);
    assert_eq!(ids[1..], ["c-1", "c-mid", "c-end"]);
    assert_eq!(items[0]["title"], json!({ "en": "Loved" }));
}

#[laravel::test]
async fn a_records_blocks_are_edited_and_it_stays_published(_app: Application) {
    let editor = user_with("editor").await;
    let mut record = product(&product_type(false).await, "Oak table").await;
    record
        .update_blocks(&[input("rich-text", json!({ "body": { "en": "<p>Old</p>" } }))])
        .await
        .unwrap();
    let block = record.block_rows().await.unwrap()[0].id;

    saved(
        &mut record,
        &editor,
        json!([{ "action": "update", "block": block, "content": { "body": { "en": "<p>New</p>" } } }]),
    )
    .await;

    assert_eq!(content(block).await["body"], json!({ "en": "<p>New</p>" }));
    assert_eq!(record.computed_status(), PublishingStatus::Published);
}

#[laravel::test]
async fn a_change_that_points_at_nothing_saves_none_of_the_call(_app: Application) {
    let mut site = site().await;
    let (hero, cards, closing) = (site.hero, site.cards, site.closing);
    let blocks = format!("The blocks are: {hero} (hero), {cards} (feature-cards), {closing} (rich-text).");
    let nowhere = format!("there is no block 999999. {blocks}");

    let cases = [
        (
            json!({ "action": "update", "block": 999_999 }),
            format!("(update): {nowhere}"),
        ),
        (
            json!({ "action": "update" }),
            "(update): pass \"block\" with the id of the block to change.".to_owned(),
        ),
        (
            json!({ "action": "add", "type": "carousel" }),
            "(add): pass \"type\", one of: hero,".to_owned(),
        ),
        (
            json!({ "action": "add", "type": "spacer", "after": 999_999 }),
            format!("(add): {nowhere}"),
        ),
        (
            json!({ "action": "remove", "block": 999_999 }),
            format!("(remove): {nowhere}"),
        ),
        (
            json!({ "action": "move", "block": cards }),
            "(move): pass \"after\" or \"before\"".to_owned(),
        ),
        (
            json!({ "action": "move", "block": 999_999, "after": hero }),
            format!("(move): {nowhere}"),
        ),
        (
            json!({ "action": "move", "block": cards, "after": 999_999 }),
            format!("(move): {nowhere}"),
        ),
        (
            json!({ "action": "move", "block": cards, "after": cards }),
            "(move): a block can’t be moved next to itself.".to_owned(),
        ),
        (
            json!({ "action": "update-item", "block": cards }),
            "(update-item): pass \"item\" with the id".to_owned(),
        ),
        (
            json!({ "action": "update-item", "block": cards, "item": "c-9" }),
            format!("(update-item): block {cards} has no item \"c-9\". Its items are: c-1, c-2."),
        ),
        (
            json!({ "action": "update-item", "block": 999_999, "item": "c-1" }),
            format!("(update-item): {nowhere}"),
        ),
        (
            json!({ "action": "remove-item", "block": closing, "item": "x" }),
            format!("(remove-item): block {closing} has no item \"x\". It has no items."),
        ),
        (
            json!({ "action": "add-item", "block": closing }),
            format!("(add-item): block {closing} is a rich-text block, which has no items."),
        ),
        (
            json!({ "action": "add-item", "block": cards, "after": "c-9" }),
            "has no item \"c-9\"".to_owned(),
        ),
        (
            json!({ "action": "add-item", "block": cards, "before": "c-9" }),
            "has no item \"c-9\"".to_owned(),
        ),
        (
            json!({ "action": "add-item", "block": 999_999 }),
            format!("(add-item): {nowhere}"),
        ),
    ];

    for (change, message) in cases {
        let first = json!({ "action": "update", "block": hero, "content": { "heading": "Changed" } });
        let problem = refusal(&mut site.page, &site.editor, json!([first, change])).await;

        assert!(problem.starts_with("Change 2 ("), "{problem}");
        assert!(problem.contains(&message), "{problem} / {message}");
        assert!(problem.ends_with(" Nothing was saved."), "{problem}");
    }
    assert_eq!(content(hero).await["heading"]["en"], "Welcome");

    let mut empty = live("Empty").await;
    let problem = refusal(&mut empty, &site.editor, json!([{ "action": "remove", "block": 1 }])).await;
    assert!(
        problem.contains("there is no block 1. There are no blocks."),
        "{problem}"
    );
}

#[laravel::test]
async fn items_need_known_icons_and_ids_of_their_own(_app: Application) {
    let mut site = site().await;
    let cards = site.cards;

    let problem = refusal(
        &mut site.page,
        &site.editor,
        json!([
            { "action": "update-item", "block": cards, "item": "c-1", "content": { "icon": "bug-ant" } },
            { "action": "add-item", "block": cards, "content": { "id": "c-2" } },
        ]),
    )
    .await;

    assert!(
        problem.contains(&format!(
            "Block {cards} (feature-cards), item \"c-1\": there is no icon called \"bug-ant\"."
        )),
        "{problem}"
    );
    assert!(problem.contains("Available icons: home, "), "{problem}");
    assert!(
        problem.contains(&format!(
            "Block {cards} (feature-cards) has two items with the id \"c-2\"."
        )),
        "{problem}"
    );
    assert_eq!(content(cards).await["items"][0]["icon"], "bolt");
}

#[laravel::test]
async fn a_buttons_block_takes_three_buttons(_app: Application) {
    let editor = user_with("editor").await;
    let (mut page, ids) = page_with("Buttons", &[input("buttons", json!({ "items": null }))]).await;
    let button = |text: &str| json!({ "action": "add-item", "block": ids[0], "content": { "text": text } });

    saved(
        &mut page,
        &editor,
        json!([button("One"), button("Two"), button("Three")]),
    )
    .await;
    assert_eq!(content(ids[0]).await["items"][2]["text"], json!({ "en": "Three" }));

    let problem = refusal(&mut page, &editor, json!([button("Four")])).await;
    assert!(
        problem.contains(&format!(
            "block {} already has 3 items, the most a buttons block takes.",
            ids[0]
        )),
        "{problem}"
    );
}

#[laravel::test]
async fn an_image_is_swapped_whole_and_must_be_in_the_library(_app: Application) {
    let editor = user_with("editor").await;
    let (old, new) = (image("old.jpg").await, image("new.jpg").await);
    let (mut page, ids) = page_with(
        "Photos",
        &[
            input(
                "photo",
                json!({ "image": { "id": old.id, "source": old.source, "metadata": { "alt": "An old photo" } } }),
            ),
            input(
                "photo",
                json!({ "image": { "id": 999_999, "source": "media/deleted.jpg" } }),
            ),
            input("gallery", json!({ "media": [] })),
        ],
    )
    .await;
    let update = |block: i64, content: Value| json!([{ "action": "update", "block": block, "content": content }]);

    saved(
        &mut page,
        &editor,
        update(ids[0], json!({ "image": { "source": new.source } })),
    )
    .await;
    let stored = &content(ids[0]).await["image"];
    assert_eq!(stored["id"], new.id);
    assert_eq!(stored["metadata"], json!({}));

    saved(
        &mut page,
        &editor,
        update(ids[0], json!({ "image": { "metadata": { "alt": "A new photo" } } })),
    )
    .await;
    let stored = &content(ids[0]).await["image"];
    assert_eq!(stored["id"], new.id);
    assert_eq!(stored["metadata"]["alt"], "A new photo");
    assert_eq!(content(ids[1]).await["image"]["id"], 999_999);

    for (wrong, message) in [
        (
            json!({ "id": 888_888 }),
            "image: there is no image {\"id\":888888} in the media library.",
        ),
        (
            json!({ "source": "media/none.jpg" }),
            "image: there is no image {\"source\":\"media/none.jpg\"} in the media library.",
        ),
        (
            json!("media/new.jpg"),
            "image: there is no image \"media/new.jpg\" in the media library.",
        ),
    ] {
        let problem = refusal(&mut page, &editor, update(ids[0], json!({ "image": wrong }))).await;
        assert!(
            problem.contains(&format!("Block {} (photo), {message}", ids[0])),
            "{problem}"
        );
    }
    assert_eq!(content(ids[0]).await["image"]["id"], new.id);

    saved(
        &mut page,
        &editor,
        update(ids[1], json!({ "heading": "Still editable" })),
    )
    .await;
    assert_eq!(content(ids[1]).await["heading"], json!({ "en": "Still editable" }));

    let many: Vec<Value> = (0..31).map(|_| json!({ "id": new.id })).collect();
    let problem = refusal(&mut page, &editor, update(ids[2], json!({ "media": many }))).await;
    assert!(
        problem.contains("(gallery), media: use at most 30 files, not 31."),
        "{problem}"
    );

    let document = Media::factory()
        .state(|media, _| media.r#type("document").source("media/plan.pdf").filename("plan.pdf"))
        .create()
        .await
        .unwrap();
    let problem = refusal(
        &mut page,
        &editor,
        json!([{ "action": "add", "type": "gallery", "content": { "media": [{ "id": document.id }] } }]),
    )
    .await;
    assert!(
        problem.starts_with("Block #4 (gallery), media: there is no image or video"),
        "{problem}"
    );
}

#[laravel::test]
async fn a_linked_block_is_changed_at_its_original(_app: Application) {
    let mut site = site().await;
    let (mut other, ids) = page_with(
        "Other",
        &[input("linked", json!({ "block": site.closing, "anchor": "" }))],
    )
    .await;
    let link = ids[0];

    for change in [
        json!({ "action": "update", "block": link, "content": { "body": "<p>New</p>" } }),
        json!({ "action": "update-item", "block": link, "item": "x" }),
        json!({ "action": "add-item", "block": link }),
    ] {
        let problem = refusal(&mut other, &site.editor, json!([change])).await;
        assert!(
            problem.contains(&format!(
                "block {link} shows block {0} from another page or record. Change block {0} there instead.",
                site.closing
            )),
            "{problem}"
        );
    }

    saved(
        &mut other,
        &site.editor,
        json!([
            { "action": "update", "block": link, "content": { "anchor": "Closing words" } },
            { "action": "add", "type": "linked", "content": { "block": site.cards } },
        ]),
    )
    .await;
    assert_eq!(
        content(link).await,
        json!({ "block": site.closing, "anchor": "closing-words" })
    );
    assert_eq!(types(&other).await, vec!["linked", "linked"]);

    let problem = refusal(
        &mut other,
        &site.editor,
        json!([{ "action": "add", "type": "linked", "content": { "block": 999_999 } }]),
    )
    .await;
    assert!(
        problem.starts_with("Block #3 (linked): This block can’t be shown here."),
        "{problem}"
    );

    saved(
        &mut site.page,
        &site.editor,
        json!([{ "action": "remove", "block": site.closing }]),
    )
    .await;
    assert_eq!(content(link).await["body"]["en"], "<p>Closing words.</p>");
}

#[laravel::test]
async fn a_new_anchor_never_renames_one_that_is_in_use(_app: Application) {
    let editor = user_with("editor").await;
    let (mut page, ids) = page_with(
        "Anchors",
        &[
            input("rich-text", json!({ "anchor": "", "body": { "en": "<p>One</p>" } })),
            input(
                "rich-text",
                json!({ "anchor": "prices", "body": { "en": "<p>Two</p>" } }),
            ),
        ],
    )
    .await;

    saved(
        &mut page,
        &editor,
        json!([{ "action": "update", "block": ids[0], "content": { "anchor": "Prices" } }]),
    )
    .await;

    assert_eq!(content(ids[0]).await["anchor"], "prices-2");
    assert_eq!(content(ids[1]).await["anchor"], "prices");
}

#[laravel::test]
async fn a_whole_list_of_blocks_is_prepared_the_same_way(_app: Application) {
    let access = Access::of(&user_with("editor").await).await.unwrap();
    let block = |block_type: &str, content: Value| EditedBlock {
        id: None,
        name: "new-1".to_owned(),
        r#type: block_type.to_owned(),
        content: content.as_object().cloned().unwrap(),
    };

    let problem = prepare(&access, &[], vec![block("carousel", json!({}))])
        .await
        .unwrap()
        .unwrap_err();
    assert!(
        problem.starts_with("Block #1 (carousel): there is no such block type. Use one of: hero,"),
        "{problem}"
    );

    let ready = prepare(
        &access,
        &[],
        vec![
            block(
                "accordion",
                json!({ "heading": "Questions", "items": [{ "title": "Why?", "note": "as sent", "body": "<p>So.</p>" }, "stray"] }),
            ),
            block(
                "contact-form",
                json!({ "fields": { "name": { "label": "Your name" } }, "customFields": [{ "id": "", "type": "text" }] }),
            ),
            block("search", json!({ "labels": "as sent", "sources": "as sent" })),
        ],
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(ready[0].content["heading"], json!({ "en": "Questions" }));
    let item = &ready[0].content["items"][0];
    assert_eq!(
        (&item["title"], &item["body"]),
        (&json!({ "en": "Why?" }), &json!({ "en": "<p>So.</p>" }))
    );
    assert_eq!(item["note"], "as sent");
    assert_eq!(item["id"].as_str().unwrap().len(), 36);
    assert_eq!(
        ready[1].content["fields"]["name"]["label"],
        json!({ "en": "Your name" })
    );
    assert_eq!(ready[1].content["customFields"][0]["id"].as_str().unwrap().len(), 36);
    assert_eq!(ready[2].content["labels"], "as sent");
}

#[test]
fn every_action_has_the_name_it_is_sent_with() {
    for action in Action::ALL {
        let change: BlockChange = serde_json::from_value(json!({ "action": action.value() })).unwrap();
        assert_eq!(change.action, action);
    }
}
