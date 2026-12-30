use std::collections::BTreeMap;

use app::models::behaviours::{BlockInput, PublishingStatus};
use app::models::{
    ContentStatus, HasBlocks, HasPublishing, HasRevisions, HasSlugs, HasTranslations, Locale, Page, Record, RecordType,
};
use app::services::content_search::{Query, SearchResults, count, replace, replace_text, search};
use app::services::settings;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::drafts::{events, live, page, titles};

struct Site {
    page: Page,
    other: Page,
    record: Record,
}

fn block(kind: &str, content: Value) -> BlockInput {
    BlockInput {
        id: None,
        r#type: kind.to_owned(),
        content: content.as_object().cloned().unwrap(),
    }
}

pub async fn set_dutch(active: bool) {
    update!(Locale::query().filter(Locale::code.eq("nl")) { active })
        .await
        .unwrap();
    app::localization::flush_locales().await;
}

async fn site() -> Site {
    set_dutch(true).await;

    let about = live("About Acme-Co").await;
    about
        .update_translations(&BTreeMap::from([
            (
                "title".to_owned(),
                BTreeMap::from([
                    ("en".to_owned(), "About Acme-Co".to_owned()),
                    ("nl".to_owned(), "Over Acme-Co".to_owned()),
                ]),
            ),
            (
                "description".to_owned(),
                BTreeMap::from([("en".to_owned(), "Acme-Co builds sites.".to_owned())]),
            ),
        ]))
        .await
        .unwrap();
    about
        .update_blocks(&[
            block(
                "rich-text",
                json!({ "body": {
                    "en": "<p>Acme-Co is great. <a href=\"https://acme-co.test/acme-co\">Visit Acme-Co</a></p>",
                    "nl": "<p>Acme-Co is geweldig.</p>",
                } }),
            ),
            block(
                "feature-cards",
                json!({ "items": [{ "id": "c-1", "title": { "en": "Acme-Co cards" } }] }),
            ),
        ])
        .await
        .unwrap();

    let guides = RecordType::factory()
        .state(|record_type, _| {
            record_type.key("guide").slug_prefix("guides").fields(Some(json!([
                { "key": "summary", "type": "textarea", "label": { "en": "Summary" }, "translatable": true },
                { "key": "tagline", "type": "text", "label": { "en": "Tagline" }, "translatable": false },
                { "key": "price", "type": "number", "label": { "en": "Price" }, "translatable": false },
            ])))
        })
        .create()
        .await
        .unwrap();
    let record = Record::factory()
        .for_(Record::record_type, &guides)
        .state(|record, _| {
            record
                .status(ContentStatus::Published)
                .published_at(laravel::now())
                .data(Some(json!({
                    "summary": { "en": "Learn Acme-Co" },
                    "tagline": "Made by Acme-Co",
                    "price": 5,
                })))
        })
        .create()
        .await
        .unwrap();
    record.store_translations(&titles("Acme-Co guide")).await.unwrap();
    record.set_slugs().await.unwrap();

    Site {
        page: about,
        other: live("Contact").await,
        record,
    }
}

fn find(text: &str) -> Query {
    Query {
        find: text.to_owned(),
        ..Query::default()
    }
}

fn keys(found: &SearchResults) -> Vec<(String, String, usize)> {
    found
        .results
        .iter()
        .flat_map(|found| &found.hits)
        .map(|hit| (hit.key.clone(), hit.locale.clone(), hit.count))
        .collect()
}

async fn blocks(page: &Page) -> Vec<Value> {
    page.block_entries()
        .await
        .unwrap()
        .into_iter()
        .map(|block| block.content)
        .collect()
}

#[laravel::test]
async fn text_is_found_in_every_language_but_never_inside_tags(_app: Application) {
    let site = site().await;
    let body = site.page.block_rows().await.unwrap()[0].id;

    let found = search(&find("Acme-Co"), 50).await.unwrap();

    assert_eq!((found.matches, found.places), (10, 9));
    let keys = keys(&found);
    assert!(keys.contains(&(format!("blocks.{body}.body"), "en".to_owned(), 2)));
    assert!(keys.contains(&("title".to_owned(), "nl".to_owned(), 1)));
    assert!(keys.contains(&("data.tagline".to_owned(), "en".to_owned(), 1)));
    assert!(keys.contains(&("data.summary".to_owned(), "en".to_owned(), 1)));
    let hit = found.results[0].hits.iter().find(|hit| hit.count == 2).unwrap();
    assert_eq!(hit.excerpt, "Acme-Co is great. Visit Acme-Co");

    let items: Vec<Value> = found.results.iter().map(|found| json!(found.item)).collect();
    assert_eq!(items[0]["type"], "page");
    assert_eq!(items[0]["title"], "About Acme-Co");
    assert!(items[0]["url"].as_str().unwrap().ends_with("/about-acme-co"));
    assert_eq!(items[1]["type"], "record");
    assert!(items[1]["url"].as_str().unwrap().ends_with("/guides/acme-co-guide"));

    assert_eq!(search(&find("acme-co"), 50).await.unwrap().matches, 0);
    let any_case = Query {
        ignore_case: true,
        ..find("acme-CO")
    };
    assert_eq!(search(&any_case, 50).await.unwrap().matches, 10);
}

#[laravel::test]
async fn a_search_is_narrowed_by_language_items_and_places(_app: Application) {
    let site = site().await;
    let matches = async |query: Query| search(&query, 50).await.unwrap().matches;

    assert_eq!(
        matches(Query {
            locale: Some("nl".to_owned()),
            ..find("Acme-Co")
        })
        .await,
        2
    );
    assert_eq!(
        matches(Query {
            records: Some(vec![site.record.id]),
            ..find("Acme-Co")
        })
        .await,
        3
    );
    assert_eq!(
        matches(Query {
            pages: Some(vec![site.other.id]),
            ..find("Acme-Co")
        })
        .await,
        0
    );

    let first = search(&find("Acme-Co"), 1).await.unwrap();
    assert_eq!((first.matches, first.places), (10, 9));
    assert_eq!(keys(&first), vec![("title".to_owned(), "en".to_owned(), 1)]);
}

#[laravel::test]
async fn text_is_replaced_everywhere_while_links_and_publication_stay(_app: Application) {
    let site = site().await;
    let ids: Vec<i64> = site
        .page
        .block_rows()
        .await
        .unwrap()
        .iter()
        .map(|block| block.id)
        .collect();

    let done = replace(&find("Acme-Co"), "Wire Up").await.unwrap();

    assert_eq!(done.replaced, 10);
    assert!(done.refused.is_empty());
    let counts: Vec<(&str, usize)> = done
        .changed
        .iter()
        .map(|changed| (changed.item.title.as_str(), changed.replacements))
        .collect();
    assert_eq!(counts, vec![("About Wire Up", 7), ("Wire Up guide", 3)]);

    let page = Page::find(site.page.id).await.unwrap().unwrap();
    let title = page.translations_for("title").await.unwrap();
    assert_eq!(
        (title["en"].as_str(), title["nl"].as_str()),
        ("About Wire Up", "Over Wire Up")
    );
    assert_eq!(page.translation("description").await.unwrap(), "Wire Up builds sites.");
    assert_eq!(page.slug().await.unwrap(), "about-acme-co");
    assert_eq!(
        blocks(&page).await,
        vec![
            json!({ "body": {
                "en": "<p>Wire Up is great. <a href=\"https://acme-co.test/acme-co\">Visit Wire Up</a></p>",
                "nl": "<p>Wire Up is geweldig.</p>",
            } }),
            json!({ "items": [{ "id": "c-1", "title": { "en": "Wire Up cards" } }] }),
        ]
    );
    let kept: Vec<i64> = page.block_rows().await.unwrap().iter().map(|block| block.id).collect();
    assert_eq!(kept, ids);
    assert_eq!(page.computed_status(), PublishingStatus::Published);
    assert_eq!(page.revision_rows().await.unwrap().len(), 2);

    let record = Record::find(site.record.id).await.unwrap().unwrap();
    assert_eq!(
        record.data,
        Some(json!({ "summary": { "en": "Learn Wire Up" }, "tagline": "Made by Wire Up", "price": 5 }))
    );
    assert_eq!(record.computed_status(), PublishingStatus::Published);
    assert!(site.other.revision_rows().await.unwrap().is_empty());
    assert_eq!(events().await, vec!["page.updated", "record.updated"]);

    let again = replace(&find("Acme-Co"), "Wire Up").await.unwrap();
    assert_eq!(again.replaced, 0);
    assert!(again.changed.is_empty());
}

#[laravel::test]
async fn text_is_replaced_only_in_the_language_and_pages_given(_app: Application) {
    let site = site().await;

    let done = replace(
        &Query {
            locale: Some("nl".to_owned()),
            pages: Some(vec![site.page.id]),
            ..find("Acme-Co")
        },
        "Wire Up",
    )
    .await
    .unwrap();

    assert_eq!(done.replaced, 2);
    let title = site.page.translations_for("title").await.unwrap();
    assert_eq!(
        (title["en"].as_str(), title["nl"].as_str()),
        ("About Acme-Co", "Over Wire Up")
    );
    assert_eq!(blocks(&site.page).await[0]["body"]["nl"], "<p>Wire Up is geweldig.</p>");
    assert_eq!(site.record.translation("title").await.unwrap(), "Acme-Co guide");
}

#[laravel::test]
async fn text_in_a_language_that_is_off_is_left_alone(_app: Application) {
    let site = site().await;
    set_dutch(false).await;

    let found = search(&find("Acme-Co"), 50).await.unwrap();
    assert_eq!(found.matches, 8);
    assert!(keys(&found).iter().all(|(_, locale, _)| locale == "en"));

    assert_eq!(replace(&find("Acme-Co"), "Wire Up").await.unwrap().replaced, 8);
    let body = &blocks(&site.page).await[0]["body"];
    assert!(body["en"].as_str().unwrap().starts_with("<p>Wire Up"));
    assert_eq!(body["nl"], "<p>Acme-Co is geweldig.</p>");
    assert_eq!(site.page.translations_for("title").await.unwrap()["nl"], "Over Acme-Co");
}

#[laravel::test]
async fn a_page_whose_title_would_break_is_refused_and_the_rest_still_change(_app: Application) {
    let whole = live("Acme-Co").await;
    whole
        .update_blocks(&[block("rich-text", json!({ "body": { "en": "<p>Acme-Co</p>" } }))])
        .await
        .unwrap();
    let draft = page("Acme-Co plans", ContentStatus::Draft).await;
    draft
        .update_translations(&BTreeMap::from([(
            "description".to_owned(),
            BTreeMap::from([("en".to_owned(), "Acme-Co".to_owned())]),
        )]))
        .await
        .unwrap();
    let other = live("About Acme-Co").await;

    let done = replace(&find("Acme-Co"), "").await.unwrap();

    assert_eq!(done.refused.len(), 1);
    assert_eq!(done.refused[0].item.id, whole.id);
    assert_eq!(done.refused[0].reason, "title.en: Enter a title.");
    assert_eq!(whole.translation("title").await.unwrap(), "Acme-Co");
    assert_eq!(blocks(&whole).await[0]["body"]["en"], "<p>Acme-Co</p>");
    assert_eq!(
        done.changed.iter().map(|item| item.item.id).collect::<Vec<_>>(),
        vec![draft.id, other.id]
    );

    let long = Query {
        pages: Some(vec![whole.id]),
        ..find("Acme-Co")
    };
    let done = replace(&long, &"a".repeat(256)).await.unwrap();
    assert_eq!(done.refused[0].reason, "title.en: Use 255 characters or fewer.");
}

#[laravel::test]
async fn a_changed_page_with_a_draft_is_pointed_out(_app: Application) {
    let page = live("Acme-Co prices").await;
    page.store_draft(json!({ "title": { "en": "Acme-Co prices 2027" } }))
        .await
        .unwrap();

    let done = replace(&find("Acme-Co"), "Wire Up").await.unwrap();

    assert!(done.changed[0].has_draft);
    assert_eq!(done.replaced, 1);
    assert_eq!(
        page.draft_row().await.unwrap().unwrap().content["title"]["en"],
        "Acme-Co prices 2027"
    );
}

#[laravel::test]
async fn found_items_give_the_address_visitors_use(_app: Application) {
    let site = site().await;
    settings::set([("home_page_id".to_owned(), json!(site.page.id))])
        .await
        .unwrap();
    site.other
        .update_blocks(&[
            block("rich-text", json!({})),
            block("rich-text", json!({ "body": { "en": "<p>Call Acme-Co</p>" } })),
        ])
        .await
        .unwrap();
    site.other.delete_slugs().await.unwrap();
    update!(RecordType::query().filter(RecordType::key.eq("guide")) { has_detail_page: false })
        .await
        .unwrap();

    let found = search(&find("Acme-Co"), 50).await.unwrap();

    let home = found.results[0].item.url.clone().unwrap();
    assert!(!home.contains("about-acme-co"), "{home}");
    assert_eq!(found.results[1].item.id, site.other.id);
    assert_eq!(found.results[1].item.url, None);
    assert_eq!(found.results[2].item.id, site.record.id);
    assert_eq!(found.results[2].item.url, None);
}

#[laravel::test]
async fn long_text_is_shown_around_the_match(_app: Application) {
    let page = live("Story").await;
    let text = format!("<p>{}</p><p>needle {}</p>", "before ".repeat(20), "after ".repeat(40));
    page.update_blocks(&[block("rich-text", json!({ "body": { "en": text } }))])
        .await
        .unwrap();

    let found = search(&find("needle"), 50).await.unwrap();

    let excerpt = &found.results[0].hits[0].excerpt;
    assert!(excerpt.starts_with('…'), "{excerpt}");
    assert!(excerpt.contains("before needle after"), "{excerpt}");
    assert!(excerpt.ends_with("..."), "{excerpt}");
    assert!(excerpt.chars().count() <= 131, "{excerpt}");
}

#[test]
fn matches_respect_html_and_letter_case() {
    let html = "<p title=\"R&amp;D\">R&amp;D team</p>";
    assert_eq!(count(html, "R&D", false), 1);
    assert_eq!(
        replace_text(html, "R&D", "Research", false),
        "<p title=\"R&amp;D\">Research team</p>"
    );
    assert_eq!(count(html, "amp", false), 0);
    assert_eq!(count(html, "R&", false), 1);
    assert_eq!(count(html, "R&am", false), 0);
    assert_eq!(count("<p>Tom & Jerry</p>", "Tom & Jerry", false), 1);
    assert_eq!(count("Salt &amp; amp", "amp", false), 2);

    assert_eq!(replace_text("Été ÉTÉ été", "été", "hiver", true), "hiver hiver hiver");
    assert_eq!(count("Été ÉTÉ été", "été", false), 1);
    assert_eq!(count("aaaa", "aa", false), 2);
    assert_eq!(count("1 < 2 and more", "and", false), 1);
    assert_eq!(count("ab", "abc", true), 0);
}
