use std::collections::BTreeMap;

use app::models::behaviours::{BlockInput, PublishingStatus};
use app::models::{
    ContentStatus, HasBlocks, HasPublishing, HasRevisions, HasSlugs, HasTranslations, Page, Record, RecordType,
};
use app::services::content_search::Searchable;
use app::services::content_strings::{Outcome, Translated, strings, target_locales, translate};
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::content_search::set_dutch;
use crate::drafts::{events, live, page, titles};

fn texts(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, text)| ((*key).to_owned(), (*text).to_owned()))
        .collect()
}

async fn add_blocks(page: &Page) -> i64 {
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "feature-cards".to_owned(),
        content: json!({
            "heading": { "en": "Welcome" },
            "intro": [],
            "layout": "grid",
            "button": { "enabled": true, "text": { "en": "Learn more" }, "link": { "type": "url", "value": "#x", "newTab": false } },
            "items": [{ "id": "a", "title": { "en": "First" } }, { "id": "b", "title": { "nl": "Alleen hier" } }],
        })
        .as_object()
        .cloned()
        .unwrap(),
    }])
    .await
    .unwrap();

    page.block_rows().await.unwrap()[0].id
}

async fn about(status: ContentStatus) -> (Page, i64) {
    set_dutch(true).await;
    let page = page("About Us", status).await;
    page.update_translations(&BTreeMap::from([(
        "description".to_owned(),
        texts(&[("en", "Who we are.")]),
    )]))
    .await
    .unwrap();
    let block = add_blocks(&page).await;

    (page, block)
}

async fn saved<C: Searchable>(content: &mut C, pairs: &[(&str, &str)]) -> Translated {
    match translate(content, "nl", &texts(pairs)).await.unwrap() {
        Outcome::Saved(translated) => translated,
        Outcome::Refused(reason) => panic!("{reason}"),
    }
}

async fn refused<C: Searchable>(content: &mut C, pairs: &[(&str, &str)]) -> String {
    match translate(content, "nl", &texts(pairs)).await.unwrap() {
        Outcome::Saved(_) => panic!("the translation was saved"),
        Outcome::Refused(reason) => reason,
    }
}

async fn block_content(page: &Page) -> Value {
    page.block_entries().await.unwrap().remove(0).content
}

#[laravel::test]
async fn every_text_with_a_source_is_listed_with_its_translation(_app: Application) {
    let (page, block) = about(ContentStatus::Published).await;
    page.update_translations(&BTreeMap::from([(
        "title".to_owned(),
        texts(&[("en", "About Us"), ("nl", "Over ons")]),
    )]))
    .await
    .unwrap();

    let listed = strings(&page, "nl").await.unwrap();

    let mut found: Vec<(&str, &str, &str)> = listed
        .iter()
        .map(|string| (string.key.as_str(), string.source.as_str(), string.current.as_str()))
        .collect();
    assert_eq!(
        found[..2],
        [("title", "About Us", "Over ons"), ("description", "Who we are.", "")]
    );
    found.sort_unstable();
    let keys = ["button.text", "heading", "items.0.title"].map(|field| format!("blocks.{block}.{field}"));
    assert_eq!(
        found[..3],
        [
            (keys[0].as_str(), "Learn more", ""),
            (keys[1].as_str(), "Welcome", ""),
            (keys[2].as_str(), "First", ""),
        ]
    );
    assert_eq!(found.len(), 5);

    assert_eq!(target_locales().await.unwrap(), vec!["nl"]);
    set_dutch(false).await;
    assert!(target_locales().await.unwrap().is_empty());
}

#[laravel::test]
async fn translations_are_saved_beside_the_source_and_publish_the_language(_app: Application) {
    let (mut page, block) = about(ContentStatus::Published).await;
    let heading = format!("blocks.{block}.heading");
    let item = format!("blocks.{block}.items.0.title");

    let done = saved(
        &mut page,
        &[
            ("title", " Over ons "),
            ("description", "Wie we zijn."),
            (&heading, "Welkom"),
            (&item, "Eerste"),
            ("made.up.key", "x"),
        ],
    )
    .await;

    assert_eq!(
        done,
        Translated {
            applied: 4,
            unknown: vec!["made.up.key".to_owned()],
            published: true,
            remaining: 1,
            has_draft: false,
        }
    );
    let page = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(
        page.translations_for("title").await.unwrap(),
        texts(&[("en", "About Us"), ("nl", "Over ons")])
    );
    assert_eq!(
        page.translations_for("description").await.unwrap(),
        texts(&[("en", "Who we are."), ("nl", "Wie we zijn.")])
    );
    assert_eq!(
        page.slugs_array().await.unwrap(),
        texts(&[("en", "about-us"), ("nl", "over-ons")])
    );
    assert_eq!(page.published_locales(), vec!["en", "nl"]);

    let content = block_content(&page).await;
    assert_eq!(content["heading"], json!({ "en": "Welcome", "nl": "Welkom" }));
    assert_eq!(content["items"][0]["title"], json!({ "en": "First", "nl": "Eerste" }));
    assert_eq!(content["items"][1]["title"], json!({ "nl": "Alleen hier" }));
    assert_eq!(content["layout"], "grid");
    assert_eq!(page.revision_rows().await.unwrap().len(), 2);
    assert_eq!(events().await, vec!["page.updated"]);
}

#[laravel::test]
async fn translating_keeps_drafts_and_scheduled_pages_as_they_are(_app: Application) {
    let (mut draft, _) = about(ContentStatus::Draft).await;
    saved(&mut draft, &[("title", "Over ons")]).await;
    let draft = Page::find(draft.id).await.unwrap().unwrap();
    assert_eq!(draft.computed_status(), PublishingStatus::Draft);

    let mut scheduled = page("Next week", ContentStatus::Published).await;
    let at = laravel::now().timestamp() + (24 * 7).hours();
    update!(scheduled { published_at: at }).await.unwrap();
    saved(&mut scheduled, &[("title", "Volgende week")]).await;
    let scheduled = Page::find(scheduled.id).await.unwrap().unwrap();
    assert_eq!(scheduled.computed_status(), PublishingStatus::Scheduled);
}

#[laravel::test]
async fn a_language_is_published_only_when_its_title_is_translated(_app: Application) {
    let (mut page, block) = about(ContentStatus::Published).await;
    let heading = format!("blocks.{block}.heading");

    let done = saved(&mut page, &[(&heading, "Welkom")]).await;
    assert_eq!((done.applied, done.published), (1, false));
    assert_eq!(page.published_locales(), vec!["en"]);
    assert_eq!(page.slug_in("nl").await.unwrap(), "about-us");

    let done = saved(&mut page, &[("nonsense", "x")]).await;
    assert_eq!((done.applied, done.published), (0, false));
    assert_eq!(page.revision_rows().await.unwrap().len(), 2);

    page.store_draft(json!({ "title": { "en": "About us, soon" } }))
        .await
        .unwrap();
    let done = saved(&mut page, &[("title", "Over ons")]).await;
    assert!(done.published && done.has_draft);

    let done = saved(&mut page, &[("title", "Wie zijn wij")]).await;
    assert!(done.published);
    assert_eq!(page.published_locales(), vec!["en", "nl"]);
    assert_eq!(page.slug_in("nl").await.unwrap(), "over-ons");
}

#[laravel::test]
async fn a_translation_that_breaks_the_page_is_refused(_app: Application) {
    let (mut page, block) = about(ContentStatus::Published).await;
    let heading = format!("blocks.{block}.heading");
    let long = "a".repeat(161);

    let reason = refused(&mut page, &[("description", &long), (&heading, "Welkom")]).await;
    assert_eq!(reason, "description.nl: Use 160 characters or fewer.");
    assert_eq!(block_content(&page).await["heading"], json!({ "en": "Welcome" }));
    assert_eq!(
        refused(&mut page, &[("title", "Wy")]).await,
        "title.nl: Use at least 3 characters."
    );

    saved(&mut page, &[("title", "Over ons")]).await;
    assert_eq!(refused(&mut page, &[("title", " ")]).await, "title.nl: Enter a title.");
    assert_eq!(page.translations_for("title").await.unwrap()["nl"], "Over ons");
}

#[laravel::test]
async fn an_address_is_kept_when_chosen_and_borrowed_when_the_title_gives_none(_app: Application) {
    let (mut page, _) = about(ContentStatus::Published).await;
    saved(&mut page, &[("title", "!!!")]).await;
    assert_eq!(page.slug_in("nl").await.unwrap(), "about-us");

    let mut chosen = live("Pricing").await;
    chosen.update_slugs(&texts(&[("nl", "tarieven")])).await.unwrap();
    saved(&mut chosen, &[("title", "Prijzen")]).await;
    assert_eq!(chosen.slug_in("nl").await.unwrap(), "tarieven");

    let mut bare = live("Contact").await;
    bare.delete_slugs().await.unwrap();
    saved(&mut bare, &[("title", "???")]).await;
    assert_eq!(bare.slug_in("nl").await.unwrap(), format!("page-{}", bare.id));
}

#[laravel::test]
async fn a_records_title_and_fields_are_translated(_app: Application) {
    set_dutch(true).await;
    let guides = RecordType::factory()
        .state(|record_type, _| {
            record_type.key("guide").slug_prefix("guides").fields(Some(json!([
                { "key": "overview", "type": "rich-text", "label": { "en": "Overview" }, "translatable": true },
                { "key": "code", "type": "text", "label": { "en": "Code" }, "translatable": false },
            ])))
        })
        .create()
        .await
        .unwrap();
    let mut record = Record::factory()
        .for_(Record::record_type, &guides)
        .state(|record, _| {
            record
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .metadata(Some(json!({ "published_locales": ["en"] })))
                .data(Some(
                    json!({ "overview": { "en": "The overview." }, "code": "G-1", "gone": { "en": "Old" } }),
                ))
        })
        .create()
        .await
        .unwrap();
    record.store_translations(&titles("Guide")).await.unwrap();
    record.set_slugs().await.unwrap();

    let keys: Vec<String> = strings(&record, "nl")
        .await
        .unwrap()
        .into_iter()
        .map(|string| string.key)
        .collect();
    assert_eq!(keys, vec!["title", "data.overview"]);

    let done = saved(
        &mut record,
        &[
            ("title", "Gids"),
            ("data.overview", "Het overzicht."),
            ("data.code", "G-2"),
        ],
    )
    .await;

    assert_eq!((done.applied, done.published, done.remaining), (2, true, 0));
    assert_eq!(done.unknown, vec!["data.code"]);
    let record = Record::find(record.id).await.unwrap().unwrap();
    assert_eq!(
        record.data.as_ref().unwrap()["overview"],
        json!({ "en": "The overview.", "nl": "Het overzicht." })
    );
    assert_eq!(record.data.as_ref().unwrap()["code"], "G-1");
    assert_eq!(record.slug_in("nl").await.unwrap(), "gids");
    assert_eq!(record.published_locales(), vec!["en", "nl"]);
}
