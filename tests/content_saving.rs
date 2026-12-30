use std::collections::BTreeMap;

use app::models::behaviours::{BlockInput, PublishingStatus};
use app::models::{
    ContentStatus, HasBlocks, HasCategories, HasPublishing, HasRevisions, HasTranslations, Locale, Media,
    MediaItemInput, Page, Record, Redirect,
};
use app::services::content_saving::{ChosenCategories, ContentChanges, Publication, save};
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::drafts::{events, form, live, page, product, product_type, put, text_block, titles, user_with};

fn blocks(body: &str) -> Vec<BlockInput> {
    vec![BlockInput {
        id: None,
        r#type: "rich-text".to_owned(),
        content: json!({ "body": { "en": body } }).as_object().cloned().unwrap(),
    }]
}

async fn stored(page: &Page) -> Page {
    Page::find(page.id).await.unwrap().unwrap()
}

#[laravel::test]
async fn changing_one_field_leaves_the_rest_of_the_page_alone(_app: Application) {
    let mut page = live("About").await;
    page.update_blocks(&blocks("<p>Words</p>")).await.unwrap();
    let before = page.revision_snapshot().await.unwrap();

    let saved = save(
        &mut page,
        ContentChanges {
            texts: titles("About us"),
            ..ContentChanges::default()
        },
    )
    .await
    .unwrap();

    assert_eq!(saved.before, PublishingStatus::Published);
    assert!(saved.changed);
    let mut after = stored(&page).await.revision_snapshot().await.unwrap();
    assert_eq!(after["title"]["en"], "About us");
    after["title"] = before["title"].clone();
    assert_eq!(after, before);
    assert_eq!(stored(&page).await.published_at, page.published_at);
    assert_eq!(page.revision_rows().await.unwrap().len(), 2);
    assert_eq!(events().await, vec!["page.updated"]);
}

#[laravel::test]
async fn a_new_title_in_one_language_keeps_the_others(_app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    let mut page = live("Team").await;
    page.update_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([
            ("en".to_owned(), "Team".to_owned()),
            ("fr".to_owned(), "Equipe".to_owned()),
        ]),
    )]))
    .await
    .unwrap();

    save(
        &mut page,
        ContentChanges {
            texts: titles("People"),
            ..ContentChanges::default()
        },
    )
    .await
    .unwrap();

    assert_eq!(
        page.translations_for("title").await.unwrap(),
        BTreeMap::from([
            ("en".to_owned(), "People".to_owned()),
            ("fr".to_owned(), "Equipe".to_owned()),
        ])
    );
}

#[laravel::test]
async fn saving_without_a_change_records_nothing(_app: Application) {
    let mut page = live("About").await;

    let saved = save(&mut page, ContentChanges::default()).await.unwrap();

    assert!(!saved.changed);
    assert!(events().await.is_empty());
}

#[laravel::test]
async fn a_partial_save_keeps_the_draft_someone_is_working_on(app: Application) {
    let editor = user_with("editor").await;
    let mut page = live("About").await;
    let draft = form(&page, json!({ "blocks": text_block("Unfinished") })).await;
    put(&app, &editor, &format!("/admin/pages/{}/draft", page.id), draft)
        .await
        .assert_valid(&[]);

    save(
        &mut page,
        ContentChanges {
            blocks: Some(blocks("<p>From a tool</p>")),
            ..ContentChanges::default()
        },
    )
    .await
    .unwrap();

    app.get("/about").await.assert_ok().assert_see("From a tool");
    let draft = page.draft_row().await.unwrap().unwrap();
    assert_eq!(draft.content["blocks"][0]["content"]["body"]["en"], "<p>Unfinished</p>");

    save(
        &mut page,
        ContentChanges {
            replaces_draft: true,
            ..ContentChanges::default()
        },
    )
    .await
    .unwrap();
    assert!(page.draft_row().await.unwrap().is_none());
}

#[laravel::test]
async fn a_new_address_redirects_the_old_one_and_a_status_publishes(app: Application) {
    let mut live = live("About").await;
    let mut hidden = page("Hidden", ContentStatus::Draft).await;

    save(
        &mut live,
        ContentChanges {
            slugs: BTreeMap::from([("en".to_owned(), "about-us".to_owned())]),
            ..ContentChanges::default()
        },
    )
    .await
    .unwrap();
    app.get("/about").await.assert_redirect_to("/about-us");
    assert_eq!(Redirect::query().count().await.unwrap(), 1);

    app.get("/hidden").await.assert_not_found();
    let saved = save(
        &mut hidden,
        ContentChanges {
            publication: Some(Publication {
                status: PublishingStatus::Published,
                published_at: None,
            }),
            ..ContentChanges::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(saved.before, PublishingStatus::Draft);
    assert_eq!(hidden.computed_status(), PublishingStatus::Published);
    app.get("/hidden").await.assert_ok();
}

#[laravel::test]
async fn a_record_keeps_its_stock_and_fields_until_they_are_sent(_app: Application) {
    let products = product_type(false).await;
    let mut lamp = product(&products, "Lamp").await;
    let opened = lamp.clone();
    update!(lamp { stock: Some(2) }).await.unwrap();
    let mut lamp = opened;

    save(
        &mut lamp,
        ContentChanges {
            data: json!({ "material": "Pine" }).as_object().cloned(),
            ..ContentChanges::default()
        },
    )
    .await
    .unwrap();
    let stored = Record::find(lamp.id).await.unwrap().unwrap();
    assert_eq!(stored.data, Some(json!({ "material": "Pine" })));
    assert_eq!(stored.stock, Some(2));

    let saved = save(
        &mut lamp,
        ContentChanges {
            stock: Some(None),
            categories: Some(ChosenCategories {
                ids: Vec::new(),
                new_names: vec!["Lighting".to_owned()],
                locale: "en".to_owned(),
            }),
            ..ContentChanges::default()
        },
    )
    .await
    .unwrap();
    assert!(saved.changed);
    let stored = Record::find(lamp.id).await.unwrap().unwrap();
    assert_eq!(stored.data, Some(json!({ "material": "Pine" })));
    assert_eq!(stored.stock, None);
    assert_eq!(stored.category_ids().await.unwrap().len(), 1);
}

#[laravel::test]
async fn documents_on_an_admin_only_record_become_private(_app: Application) {
    let clients = product_type(true).await;
    let mut client = product(&clients, "Lamp").await;
    let contract = Media::factory()
        .state(|media, _| {
            media
                .r#type("document".to_owned())
                .source("media/contract.pdf".to_owned())
                .filename("contract.pdf".to_owned())
        })
        .create()
        .await
        .unwrap();
    let item = MediaItemInput {
        id: contract.id,
        crop: None,
        metadata: None,
    };

    save(
        &mut client,
        ContentChanges {
            media: BTreeMap::from([("files".to_owned(), BTreeMap::from([("en".to_owned(), vec![item])]))]),
            ..ContentChanges::default()
        },
    )
    .await
    .unwrap();

    assert!(Media::find(contract.id).await.unwrap().unwrap().is_private);
}
