use std::collections::BTreeMap;

use app::localization;
use app::models::behaviours::{RESERVED_PAGE_SLUGS, crop_string, userstamps};
use app::models::{
    Block, BlockInput, Category, ContentStatus, HasBlocks, HasMedia, HasPublishing, HasRevisions, HasSeo, HasSlugs,
    HasTranslations, Locale, Media, MediaItemInput, Mediable, Page, PublishingStatus, Record, RecordType, Revision,
    RevisionSource, Slug, TranslatedTexts, Translation, User,
};
use app::services::{block_html_sanitizer, page_cache, text_slug};
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Map, Value, json};

async fn activate(codes: &[&str]) {
    update!(Locale::query().filter(Locale::code.is_in(codes.iter().copied())) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
}

fn texts(entries: &[(&str, &[(&str, &str)])]) -> TranslatedTexts {
    entries
        .iter()
        .map(|(attribute, bodies)| {
            let bodies = bodies
                .iter()
                .map(|(locale, body)| ((*locale).to_owned(), (*body).to_owned()))
                .collect::<BTreeMap<_, _>>();

            ((*attribute).to_owned(), bodies)
        })
        .collect()
}

async fn titled(title: &[(&str, &str)]) -> Page {
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&texts(&[("title", title)])).await.unwrap();

    page
}

async fn image() -> Media {
    Media::factory()
        .state(|media, _| media.r#type("image"))
        .create()
        .await
        .unwrap()
}

fn object(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

#[laravel::test]
async fn translations_are_stored_for_every_active_locale(_: Application) {
    activate(&["fr"]).await;
    let page = Page::factory().create().await.unwrap();

    page.store_translations(&texts(&[(
        "title",
        &[("en", "Test Title"), ("fr", "Titre de test"), ("de", "Testtitel")],
    )]))
    .await
    .unwrap();

    let rows = page.translation_rows().await.unwrap();

    assert_eq!(rows.len(), 4);
    assert_eq!(page.translation_in("title", "fr").await.unwrap(), "Titre de test");
    assert_eq!(
        page.translations_for("description").await.unwrap(),
        BTreeMap::from([("en".to_owned(), String::new()), ("fr".to_owned(), String::new())])
    );
}

#[laravel::test]
async fn updating_translations_touches_only_the_given_attributes(_: Application) {
    activate(&["fr"]).await;
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&texts(&[
        ("title", &[("en", "Initial Title"), ("fr", "Titre Initial")]),
        ("description", &[("en", "Kept"), ("fr", "Gardée")]),
    ]))
    .await
    .unwrap();

    page.update_translations(&texts(&[("title", &[("en", "Updated Title")])]))
        .await
        .unwrap();

    assert_eq!(page.translation_rows().await.unwrap().len(), 4);
    assert_eq!(page.translation_in("title", "en").await.unwrap(), "Updated Title");
    assert_eq!(page.translation_in("title", "fr").await.unwrap(), "Updated Title");
    assert_eq!(page.translation_in("description", "fr").await.unwrap(), "Gardée");
}

#[laravel::test]
async fn a_translation_falls_back_to_any_filled_locale(_: Application) {
    activate(&["fr"]).await;
    let page = titled(&[("en", "English Title")]).await;
    let empty = Page::factory().create().await.unwrap();

    let french = localization::with_locale("fr", page.translation("title"))
        .await
        .unwrap();

    assert_eq!(french, "English Title");
    assert_eq!(page.translation("title").await.unwrap(), "English Title");
    assert_eq!(empty.translation("title").await.unwrap(), "");
}

#[laravel::test]
async fn pages_order_and_filter_by_the_translated_title(_: Application) {
    activate(&["fr"]).await;
    let banana = titled(&[("en", "Banana"), ("fr", "Citron")]).await;
    let apple = titled(&[("en", "Apple"), ("fr", "Banane")]).await;
    let cherry = titled(&[("en", "Cherry"), ("fr", "Abricot")]).await;

    let ids = |pages: Vec<Page>| pages.into_iter().map(|page| page.id).collect::<Vec<_>>();
    let english = Page::order_by_translation(Page::query(), "title", false)
        .get()
        .await
        .unwrap();
    let french = localization::with_locale("fr", async {
        Page::order_by_translation(Page::query(), "title", false).get().await
    })
    .await
    .unwrap();
    let matching = Page::query()
        .filter(Page::translation_like("title", "app") | Page::translation_like("title", "cherry"))
        .order_by(Page::id)
        .get()
        .await
        .unwrap();

    assert_eq!(ids(english), vec![apple.id, banana.id, cherry.id]);
    assert_eq!(ids(french), vec![cherry.id, apple.id, banana.id]);
    assert_eq!(ids(matching), vec![apple.id, cherry.id]);
}

#[laravel::test]
async fn slugs_are_set_for_every_active_locale_from_the_title(_: Application) {
    activate(&["es"]).await;
    let page = titled(&[
        ("en", "Sample Post 🔥"),
        ("es", "Publicación de muestra"),
        ("fr", "Article Exemple"),
    ])
    .await;

    page.set_slugs().await.unwrap();

    assert_eq!(
        page.slugs_array().await.unwrap(),
        BTreeMap::from([
            ("en".to_owned(), "sample-post".to_owned()),
            ("es".to_owned(), "publicacion-de-muestra".to_owned()),
        ])
    );
    assert_eq!(page.slug().await.unwrap(), "sample-post");
    assert_eq!(
        localization::with_locale("es", page.slug()).await.unwrap(),
        "publicacion-de-muestra"
    );
}

#[test]
fn slugs_spell_letters_in_ascii_and_drop_emoji_and_symbols() {
    for (text, slug) in [
        ("Café au lait", "cafe-au-lait"),
        ("Straße über Äpfel", "strasse-uber-apfel"),
        ("Hot deals 🔥", "hot-deals"),
        ("I ❤️ NY", "i-ny"),
        ("x × y ÷ z", "x-y-z"),
        ("™ ® ©", ""),
        ("№ 5", "5"),
        ("AT&T @ home", "att-at-home"),
        ("a\u{200B}b zero width", "a-b-zero-width"),
        ("Don’t stop – believing", "dont-stop-believing"),
        ("中文标题", "zhong-wen-biao-ti"),
        ("€5 price", "eur5-price"),
        ("£10 off", "ps10-off"),
        ("₹ rupee", "rs-rupee"),
    ] {
        assert_eq!(text_slug::slug(text), slug, "{text}");
    }
    assert_eq!(text_slug::slug_with("Crème brûlée", "_"), "creme_brulee");
}

#[laravel::test]
async fn slug_conflicts_and_reserved_names_get_a_counter(_: Application) {
    let first = titled(&[("en", "Test Page")]).await;
    let second = titled(&[("en", "Test Page")]).await;
    let third = titled(&[("en", "Test Page")]).await;
    let admin = titled(&[("en", "Admin")]).await;

    for page in [&first, &second, &third, &admin] {
        page.set_slugs().await.unwrap();
    }

    assert_eq!(first.slug().await.unwrap(), "test-page");
    assert_eq!(second.slug().await.unwrap(), "test-page-1");
    assert_eq!(third.slug().await.unwrap(), "test-page-2");
    assert!(RESERVED_PAGE_SLUGS.contains(&"admin"));
    assert_eq!(admin.slug().await.unwrap(), "admin-1");

    first.set_slugs().await.unwrap();

    assert_eq!(first.slug().await.unwrap(), "test-page");
}

#[laravel::test]
async fn records_namespace_slugs_by_their_type_prefix(_: Application) {
    let page = titled(&[("en", "Shoes")]).await;
    let products = RecordType::factory()
        .state(|record_type, _| record_type.slug_prefix("products"))
        .create()
        .await
        .unwrap();
    let record = Record::factory()
        .for_(Record::record_type, &products)
        .create()
        .await
        .unwrap();
    record
        .store_translations(&texts(&[("title", &[("en", "Shoes")])]))
        .await
        .unwrap();

    page.set_slugs().await.unwrap();
    record.set_slugs().await.unwrap();

    assert_eq!(page.slug().await.unwrap(), "shoes");
    assert_eq!(record.slug().await.unwrap(), "shoes");

    let found_page = Page::query()
        .filter(Page::for_slug("shoes", None, ""))
        .sole()
        .await
        .unwrap();
    let found_record = Record::query()
        .filter(Record::for_slug("shoes", Some("en"), "products"))
        .sole()
        .await
        .unwrap();

    assert_eq!(found_page.id, page.id);
    assert_eq!(found_record.id, record.id);
    assert!(
        Page::query()
            .filter(Page::for_slug("shoes", Some("fr"), ""))
            .first()
            .await
            .unwrap()
            .is_none()
    );
}

#[laravel::test]
async fn slugs_can_be_updated_and_still_avoid_other_pages(_: Application) {
    let page = titled(&[("en", "Original Title")]).await;
    let other = titled(&[("en", "Taken")]).await;
    page.set_slugs().await.unwrap();
    other.set_slugs().await.unwrap();

    page.update_slugs(&BTreeMap::from([("en".to_owned(), "taken".to_owned())]))
        .await
        .unwrap();

    assert_eq!(page.slug().await.unwrap(), "taken-1");
    assert_eq!(Slug::query().filter(page.slug_owner()).count().await.unwrap(), 1);
}

#[laravel::test]
async fn deleting_a_page_removes_everything_it_owns(_: Application) {
    let page = titled(&[("en", "Deletable")]).await;
    let category = Category::factory().create().await.unwrap();
    let media = image().await;
    page.set_slugs().await.unwrap();
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "text".into(),
        content: Map::new(),
    }])
    .await
    .unwrap();
    page.sync_media_for_role(
        "cover",
        "en",
        &[MediaItemInput {
            id: media.id,
            crop: None,
            metadata: None,
        }],
    )
    .await
    .unwrap();
    page.categories().attach(&category).await.unwrap();
    page.record_revision().await.unwrap();
    let id = page.id;

    page.delete().await.unwrap();

    assert_eq!(
        Translation::query()
            .filter(Translation::translatable_id.eq(id))
            .count()
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        Slug::query().filter(Slug::sluggable_id.eq(id)).count().await.unwrap(),
        0
    );
    assert_eq!(
        Block::query().filter(Block::blockable_id.eq(id)).count().await.unwrap(),
        0
    );
    assert_eq!(
        Mediable::query()
            .filter(Mediable::mediable_id.eq(id))
            .count()
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        Revision::query()
            .filter(Revision::revisionable_id.eq(id))
            .count()
            .await
            .unwrap(),
        0
    );
    assert_eq!(category.pages().count().await.unwrap(), 0);
    assert!(Media::find(media.id).await.unwrap().is_some());
}

#[laravel::test]
async fn a_future_publish_date_reads_as_scheduled(_: Application) {
    let scheduled = Page::factory()
        .state(|page, _| {
            page.status(ContentStatus::Published)
                .published_at(laravel::now() + 1.hour())
        })
        .create()
        .await
        .unwrap();
    let published = Page::factory().published().create().await.unwrap();
    let private = Page::factory()
        .state(|page, _| page.status(ContentStatus::Private))
        .create()
        .await
        .unwrap();

    assert_eq!(scheduled.computed_status(), PublishingStatus::Scheduled);
    assert_eq!(scheduled.status, ContentStatus::Published);
    assert_eq!(published.computed_status(), PublishingStatus::Published);
    assert_eq!(private.computed_status(), PublishingStatus::Private);
    assert_eq!(
        Page::factory().create().await.unwrap().computed_status(),
        PublishingStatus::Draft
    );

    let live = Page::query().filter(Page::published()).get().await.unwrap();

    assert_eq!(live.iter().map(|page| page.id).collect::<Vec<_>>(), vec![published.id]);
}

#[laravel::test]
async fn publication_attributes_map_the_requested_status(_: Application) {
    let published = Page::factory().published().create().await.unwrap();
    let draft = Page::factory().create().await.unwrap();
    let later = laravel::now().timestamp() + 24.hours();

    let (status, kept) = published.publication_attributes(PublishingStatus::Published, None);
    assert_eq!(status, ContentStatus::Published);
    assert_eq!(kept, published.published_at);

    let (status, now) = draft.publication_attributes(PublishingStatus::Published, None);
    assert_eq!(status, ContentStatus::Published);
    assert!(now.is_some_and(|at| at <= laravel::now().timestamp()));

    assert_eq!(
        draft.publication_attributes(PublishingStatus::Scheduled, Some(later)),
        (ContentStatus::Published, Some(later))
    );
    assert_eq!(
        published.publication_attributes(PublishingStatus::Private, None),
        (ContentStatus::Private, None)
    );
    assert_eq!(
        published.publication_attributes(PublishingStatus::Draft, None),
        (ContentStatus::Draft, None)
    );
}

#[laravel::test]
async fn content_is_live_per_locale_only_on_multilingual_sites(_: Application) {
    let page = Page::factory()
        .published()
        .state(|page, _| page.metadata(json!({ "published_locales": ["fr"] })))
        .create()
        .await
        .unwrap();

    assert!(page.is_live_in_locale(Some("en")).await.unwrap());

    activate(&["fr"]).await;

    assert!(!page.is_live_in_locale(Some("en")).await.unwrap());
    assert!(page.is_live_in_locale(Some("fr")).await.unwrap());
    assert!(
        !Page::factory()
            .create()
            .await
            .unwrap()
            .is_live_in_locale(Some("fr"))
            .await
            .unwrap()
    );

    let french = Page::query()
        .filter(Page::published_in_locale(Some("fr")).await.unwrap())
        .get()
        .await
        .unwrap();
    let english = Page::query()
        .filter(Page::published_in_locale(Some("en")).await.unwrap())
        .count()
        .await
        .unwrap();

    assert_eq!(french.iter().map(|page| page.id).collect::<Vec<_>>(), vec![page.id]);
    assert_eq!(english, 0);
    assert_eq!(page.published_locales(), vec!["fr".to_owned()]);
}

#[laravel::test]
async fn blocks_are_replaced_in_order_and_sanitised(_: Application) {
    let page = Page::factory().create().await.unwrap();

    page.update_blocks(&[
        BlockInput {
            id: None,
            r#type: "text".into(),
            content: object(json!({ "body": "<p onclick=\"x()\">Hi</p>" })),
        },
        BlockInput {
            id: None,
            r#type: "code".into(),
            content: object(json!({ "code": "<script>1</script>" })),
        },
    ])
    .await
    .unwrap();

    let entries = page.block_entries().await.unwrap();

    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].position, 0);
    assert_eq!(entries[0].content, json!({ "body": "<p>Hi</p>" }));
    assert_eq!(entries[1].r#type, "code");
    assert_eq!(entries[1].content, json!({ "code": "<script>1</script>" }));

    let kept = entries[1].id;
    page.update_blocks(&[
        BlockInput {
            id: Some(kept),
            r#type: "code".into(),
            content: object(json!({ "code": "2" })),
        },
        BlockInput {
            id: None,
            r#type: "hero".into(),
            content: Map::new(),
        },
    ])
    .await
    .unwrap();

    let entries = page.block_entries().await.unwrap();

    assert_eq!(entries.len(), 2);
    assert_eq!((entries[0].id, entries[0].position), (kept, 0));
    assert_eq!(entries[0].content, json!({ "code": "2" }));
    assert_eq!((entries[1].r#type.as_str(), entries[1].position), ("hero", 1));
    assert!(Block::find(entries[0].id).await.unwrap().is_some());
}

#[laravel::test]
fn block_html_is_cleaned_without_touching_safe_markup() {
    assert_eq!(block_html_sanitizer::value("plain text"), "plain text");
    assert_eq!(
        block_html_sanitizer::value("<p class=\"a\">Hi &amp; bye</p>"),
        "<p class=\"a\">Hi &amp; bye</p>"
    );
    assert_eq!(
        block_html_sanitizer::value("<p>Hi</p><script>alert(1)</script>"),
        "<p>Hi</p>"
    );
    assert_eq!(
        block_html_sanitizer::value("<div onclick=\"x()\" x-data=\"{}\" wire:click=\"y\">Hi</div>"),
        "<div>Hi</div>"
    );
    assert_eq!(
        block_html_sanitizer::value("<a href=\"JavaScript:alert(1)\">x</a>"),
        "<a>x</a>"
    );
    assert_eq!(
        block_html_sanitizer::value("<img src=\"data:image/png;base64,AA\">"),
        "<img src=\"data:image/png;base64,AA\">"
    );
    assert_eq!(block_html_sanitizer::value(" javascript:alert(1)"), "");
    assert_eq!(
        block_html_sanitizer::value("<svg><a><animate attributeName=\"xlink:href\" /></a></svg>"),
        "<svg><a></a></svg>"
    );
    assert_eq!(
        block_html_sanitizer::value("<select><xmp><script>x</script></xmp></select>"),
        ""
    );
    assert_eq!(block_html_sanitizer::safe_url("vbscript:x"), "");
    assert_eq!(block_html_sanitizer::safe_url("/about"), "/about");
    assert_eq!(
        block_html_sanitizer::for_block("text", object(json!({ "items": [{ "url": "javascript:1", "n": 2 }] }))),
        object(json!({ "items": [{ "url": "", "n": 2 }] }))
    );
}

#[laravel::test]
async fn media_syncs_per_role_with_order_crop_and_metadata(_: Application) {
    let page = Page::factory().create().await.unwrap();
    let first = image().await;
    let second = image().await;

    page.sync_media_for_role(
        "og_image",
        "en",
        &[
            MediaItemInput {
                id: first.id,
                crop: Some(json!({ "default": { "crop_w": 1200, "crop_h": 630, "crop_x": 0, "crop_y": 0 } })),
                metadata: Some(json!({ "caption": "A caption" })),
            },
            MediaItemInput {
                id: second.id,
                crop: Some(json!({})),
                metadata: Some(json!([])),
            },
        ],
    )
    .await
    .unwrap();

    let items = page.all_media("image", "og_image").await.unwrap();

    assert_eq!(items.len(), 2);
    assert_eq!((items[0].media_id, items[0].position), (first.id, 0));
    assert_eq!(
        items[0].crop,
        Some(json!({ "default": { "crop_w": 1200, "crop_h": 630, "crop_x": 0, "crop_y": 0 } }))
    );
    assert_eq!((items[1].media_id, items[1].position), (second.id, 1));
    assert_eq!(items[1].crop, None);
    assert_eq!(items[1].metadata, None);
    assert_eq!(
        page.first_media("image", "og_image").await.unwrap().unwrap().media_id,
        first.id
    );
    assert!(page.first_media("video", "og_image").await.unwrap().is_none());
    assert_eq!(page.image_caption("og_image").await.unwrap(), "A caption");
    assert!(page.has_image("og_image", "default").await.unwrap());
    assert!(!page.has_image("og_image", "thumb").await.unwrap());
    assert_eq!(page.images("og_image", "default", &Map::new()).await.unwrap().len(), 1);

    let request = page
        .image("og_image", "default", &object(json!({ "w": 600 })))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(request.source, first.source);
    assert_eq!(request.options, "w=600,h=800,crop=1200-630-0-0,q=80,fm=jpg");

    page.sync_media_for_role(
        "og_image",
        "en",
        &[MediaItemInput {
            id: second.id,
            crop: None,
            metadata: None,
        }],
    )
    .await
    .unwrap();

    assert_eq!(page.mediable_rows().await.unwrap().len(), 1);

    page.sync_media_for_role(
        "og_image",
        "en",
        &[MediaItemInput {
            id: first.id,
            crop: Some(json!("square")),
            metadata: Some(json!({ "caption": "Kept" })),
        }],
    )
    .await
    .unwrap();

    let rows = page.mediable_rows().await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].crop, None);
    assert_eq!(rows[0].metadata, Some(json!({ "caption": "Kept" })));
    assert_eq!(
        crop_string(None, &Map::new()),
        "w=1200,h=800,crop=1200-800-0-0,q=80,fm=jpg"
    );
}

#[laravel::test]
async fn revisions_snapshot_content_and_skip_unchanged_saves(_: Application) {
    activate(&["fr"]).await;
    let user = User::factory().create().await.unwrap();
    userstamps::act_as(Some(user.id));
    let page = Page::factory()
        .state(|page, _| page.metadata(json!({ "layout": "wide", "published_locales": ["en"] })))
        .create()
        .await
        .unwrap();
    let category = Category::factory().create().await.unwrap();
    page.store_translations(&texts(&[("title", &[("en", "Home"), ("fr", "Accueil")])]))
        .await
        .unwrap();
    page.set_slugs().await.unwrap();
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "text".into(),
        content: object(json!({ "z": 1, "a": 2 })),
    }])
    .await
    .unwrap();
    page.categories().attach(&category).await.unwrap();

    assert!(page.record_revision().await.unwrap());
    assert!(!page.record_revision().await.unwrap());

    let revision = page.revision_rows().await.unwrap().remove(0);
    let block = page.block_entries().await.unwrap().remove(0);

    assert_eq!(revision.user_id, Some(user.id));
    assert_eq!(revision.source, "editor");
    assert_eq!(revision.hash.len(), 64);
    assert_eq!(
        revision.content,
        json!({
            "blocks": [{ "content": { "a": 2, "z": 1 }, "id": block.id, "type": "text" }],
            "categories": [category.id],
            "description": { "en": "", "fr": "" },
            "media": [],
            "metadata": { "layout": "wide" },
            "slugs": { "en": "home", "fr": "accueil" },
            "title": { "en": "Home", "fr": "Accueil" },
        })
    );
    if !matches!(
        laravel::db::default_connection().unwrap().driver(),
        laravel::db::Driver::MySql | laravel::db::Driver::MariaDb
    ) {
        assert_eq!(
            serde_json::to_string(&revision.content).unwrap().find("\"blocks\""),
            Some(1)
        );
    }

    page.update_translations(&texts(&[("title", &[("en", "Start")])]))
        .await
        .unwrap();
    RevisionSource::Agent.set_current();

    assert!(page.record_revision().await.unwrap());
    assert_eq!(page.revision_rows().await.unwrap()[0].source, "agent");
}

#[laravel::test]
async fn only_the_newest_fifty_revisions_are_kept(_: Application) {
    let page = Page::factory().create().await.unwrap();
    Revision::factory()
        .for_(Revision::revisionable, &page)
        .count(52)
        .create()
        .await
        .unwrap();

    assert!(page.record_revision().await.unwrap());

    let rows = page.revision_rows().await.unwrap();

    assert_eq!(rows.len(), 50);
    assert_eq!(rows[0].source, "editor");
    assert!(rows.iter().all(|row| row.id > 2));
}

#[laravel::test]
async fn a_baseline_revision_is_recorded_once_before_the_first_edit(_: Application) {
    let user = User::factory().create().await.unwrap();
    let user_id = user.id;
    let page = Page::factory()
        .state(move |page, _| page.updated_by(Some(user_id)))
        .create()
        .await
        .unwrap();

    page.record_baseline_revision().await.unwrap();
    page.record_baseline_revision().await.unwrap();

    let rows = page.revision_rows().await.unwrap();

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].user_id, Some(user.id));
    assert_eq!(rows[0].created_at, Some(page.updated_at));

    let record = Record::factory()
        .state(|record, _| record.data(json!({ "overview": { "en": "Hello" } })))
        .create()
        .await
        .unwrap();

    assert_eq!(
        record.revision_snapshot().await.unwrap()["data"],
        json!({ "overview": { "en": "Hello" } })
    );
}

#[laravel::test]
async fn the_acting_user_is_stamped_on_create_and_update(_: Application) {
    let creator = User::factory().create().await.unwrap();
    let editor = User::factory().create().await.unwrap();
    let unstamped = Record::factory().create().await.unwrap();

    userstamps::act_as(Some(creator.id));
    let mut record = Record::factory().create().await.unwrap();
    let page = Page::factory().create().await.unwrap();

    assert_eq!(
        (record.created_by, record.updated_by),
        (Some(creator.id), Some(creator.id))
    );
    assert_eq!((page.created_by, page.updated_by), (Some(creator.id), Some(creator.id)));
    assert_eq!((unstamped.created_by, unstamped.updated_by), (None, None));

    userstamps::act_as(Some(editor.id));
    update!(record {
        data: Some(json!({ "x": 1 }))
    })
    .await
    .unwrap();

    let fresh = Record::find_or_fail(record.id).await.unwrap();

    assert_eq!(
        (fresh.created_by, fresh.updated_by),
        (Some(creator.id), Some(editor.id))
    );
    assert_eq!(
        fresh.creator().first().await.unwrap().map(|user| user.id),
        Some(creator.id)
    );
    assert_eq!(
        fresh.editor().first().await.unwrap().map(|user| user.id),
        Some(editor.id)
    );

    let paused = userstamps::without_userstamps(Page::factory().create()).await.unwrap();

    assert_eq!((paused.created_by, paused.updated_by), (None, None));
    assert!(userstamps::stamping());

    userstamps::act_as(None);
    let mut quiet = Record::find_or_fail(record.id).await.unwrap();
    update!(quiet {
        data: Some(json!({ "x": 2 }))
    })
    .await
    .unwrap();

    assert_eq!(quiet.updated_by, Some(editor.id));
}

#[laravel::test]
async fn seo_flags_and_excerpts_come_from_metadata_and_blocks(_: Application) {
    let page = Page::factory()
        .state(|page, _| page.metadata(json!({ "noindex": true, "members_only": "1" })))
        .create()
        .await
        .unwrap();
    let open = Page::factory()
        .state(|page, _| page.metadata(json!({ "members_only": false })))
        .create()
        .await
        .unwrap();
    let plain = Page::factory().create().await.unwrap();
    plain
        .update_blocks(&[BlockInput {
            id: None,
            r#type: "text".into(),
            content: object(json!({ "body": { "en": "<p>Hello   <b>world</b></p>", "fr": "<p>Bonjour</p>" } })),
        }])
        .await
        .unwrap();

    assert!(page.is_noindex() && page.is_members_only());
    assert!(!open.is_noindex() && !open.is_members_only());
    assert_eq!(plain.plain_text(None).await.unwrap(), "Hello world");
    assert_eq!(plain.plain_text(Some("fr")).await.unwrap(), "Bonjour");
    assert_eq!(plain.text_excerpt(7, None).await.unwrap(), "Hello w");

    let guests = Page::visible_to_visitor(Page::query(), true)
        .order_by(Page::id)
        .get()
        .await
        .unwrap();
    let members = Page::visible_to_visitor(Page::query(), false).count().await.unwrap();

    assert_eq!(
        guests.iter().map(|page| page.id).collect::<Vec<_>>(),
        vec![open.id, plain.id]
    );
    assert_eq!(members, 3);
}

#[laravel::test]
async fn saving_content_bumps_the_page_cache_version(_: Application) {
    let before = page_cache::version().await.unwrap();

    let page = Page::factory().create().await.unwrap();
    let after_create = page_cache::version().await.unwrap();
    page.delete().await.unwrap();

    assert!(after_create > before);
    assert!(page_cache::version().await.unwrap() > after_create);
}

#[laravel::test]
async fn deleting_a_record_removes_its_slugs_translations_and_blocks(_: Application) {
    let record = Record::factory().create().await.unwrap();
    record
        .store_translations(&texts(&[("title", &[("en", "Deletable")])]))
        .await
        .unwrap();
    record.set_slugs().await.unwrap();
    record
        .update_blocks(&[BlockInput {
            id: None,
            r#type: "text".into(),
            content: Map::new(),
        }])
        .await
        .unwrap();
    let id = record.id;
    assert_eq!(
        Slug::query().filter(Slug::sluggable_id.eq(id)).count().await.unwrap(),
        1
    );

    record.delete().await.unwrap();

    assert_eq!(
        Translation::query()
            .filter(Translation::translatable_id.eq(id))
            .count()
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        Slug::query().filter(Slug::sluggable_id.eq(id)).count().await.unwrap(),
        0
    );
    assert_eq!(
        Block::query().filter(Block::blockable_id.eq(id)).count().await.unwrap(),
        0
    );
}

#[laravel::test]
fn script_links_written_with_html_entities_are_removed() {
    for link in [
        "&#106;avascript:alert(1)",
        "&#x6A;avascript&colon;alert(1)",
        "&nbsp;javascript:alert(1)",
        "&#xFEFF;javascript:alert(1)",
        "java&Tab;script:alert(1)",
        "&#0000106avascript:alert(1)",
    ] {
        assert_eq!(
            block_html_sanitizer::value(&format!("<a href=\"{link}\">x</a>")),
            "<a>x</a>",
            "{link}"
        );
    }

    for safe in [
        "<a href=\"https://wire-up.dev/?a=1&amp;b=2\">x</a>",
        "<a href=\"&amp;nbsp;javascript:alert(1)\">x</a>",
        "<a href=\"/search?q=&#128512;\">x</a>",
    ] {
        assert_eq!(block_html_sanitizer::value(safe), safe);
    }
}

#[laravel::test]
fn every_kind_of_executable_markup_is_removed() {
    for (input, expected) in [
        (r#"<p>a</p><script>bad()</script>"#, r#"<p>a</p>"#),
        (r#"<SCRIPT>bad()</SCRIPT>"#, r#""#),
        (r#"<svg><script>bad()</script></svg>"#, r#"<svg></svg>"#),
        (r#"<iframe src="//evil.test"></iframe>"#, r#""#),
        (r#"<object data="//evil.test"></object>"#, r#""#),
        (r#"<p>a</p><embed src="//evil.test">"#, r#"<p>a</p>"#),
        (r#"<applet code="x"></applet>"#, r#""#),
        (r#"<link rel="stylesheet" href="//evil.test">"#, r#""#),
        (r#"<meta http-equiv="refresh" content="0;url=//evil.test">"#, r#""#),
        (r#"<base href="//evil.test/">"#, r#""#),
        (r#"<noscript><p>x</p></noscript>"#, r#""#),
        (r#"<style>body{display:none}</style><p>a</p>"#, r#"<p>a</p>"#),
        (r#"<img src="x" onerror="alert(1)">"#, r#"<img src="x">"#),
        (r#"<p OnMouseOver="alert(1)">a</p>"#, r#"<p>a</p>"#),
        (r#"<a href="javascript:alert(1)">x</a>"#, r#"<a>x</a>"#),
        (r#"<a href="vbscript:msgbox(1)">x</a>"#, r#"<a>x</a>"#),
        (r#"<img src="data:text/html;base64,PHN2Zz4=">"#, r#"<img>"#),
        (r#"<img src="x"onerror="alert(1)">"#, r#"<img src="x">"#),
        (r#"<a href="&#106;avascript:alert(1)">x</a>"#, r#"<a>x</a>"#),
        (r#"<a href="&#x6A;avascript&colon;alert(1)">x</a>"#, r#"<a>x</a>"#),
        ("<a href=\"java\tscript:alert(1)\">x</a>", r#"<a>x</a>"#),
        ("<a href=\" \n javascript:alert(1)\">x</a>", r#"<a>x</a>"#),
        (r#"<a href="&nbsp;javascript:alert(1)">x</a>"#, r#"<a>x</a>"#),
        (
            r#"<div><template shadowrootmode="open"><img src=x onerror=alert(1)></template></div>"#,
            r#"<div></div>"#,
        ),
        (
            r#"<template data-consent="body"><script>bad()</script></template><p>a</p>"#,
            r#"<p>a</p>"#,
        ),
        (r#"<p x-data x-init="fetch(1)">a</p>"#, r#"<p>a</p>"#),
        (r#"<p @click="bad()" :class="bad()">a</p>"#, r#"<p>a</p>"#),
        (r#"<button wire:click="delete">x</button>"#, r#"<button>x</button>"#),
        (
            r#"<svg><a xlink:href="javascript:alert(1)"><text>x</text></a></svg>"#,
            r#"<svg><a><text>x</text></a></svg>"#,
        ),
        (
            r#"<svg><a><animate attributeName="href" values="javascript:alert(1)"/><text>x</text></a></svg>"#,
            r#"<svg><a><text>x</text></a></svg>"#,
        ),
        (
            r#"<svg><set attributeName="xlink:href" to="0;javascript:alert(1)"/></svg>"#,
            r#"<svg></svg>"#,
        ),
        (
            r#"<svg><animateMotion attributeName="href" values="javascript:alert(1)"/></svg>"#,
            r#"<svg></svg>"#,
        ),
        (
            r#"<svg><animateTransform attributeName="href" values="javascript:alert(1)"/></svg>"#,
            r#"<svg></svg>"#,
        ),
        (
            r#"<script>bad()</script><img src="x" onerror="alert(1)">"#,
            r#"<img src="x">"#,
        ),
        (
            r#"<form><input name="q"></form><img src="x" onerror="alert(1)">"#,
            r#"<img src="x">"#,
        ),
        ("\n<p onclick=\"x\">Hi</p>", "\n<p>Hi</p>"),
        (
            r#"<p>ok</p></div><img src=x onerror=alert(1)>"#,
            r#"<p>ok</p></div><img src=x>"#,
        ),
        (r#"<body onload=alert(1)><p>x</p>"#, r#"<body><p>x</p>"#),
        (
            r#"<p>a</p><form action="//evil.test"><input name="password" onfocus="alert(1)"></form>"#,
            r#"<p>a</p>"#,
        ),
    ] {
        assert_eq!(block_html_sanitizer::value(input), expected, "{input}");
    }

    assert_eq!(block_html_sanitizer::value("\u{a0}javascript:alert(1)"), "");
    assert_eq!(block_html_sanitizer::safe_url("\u{feff}javascript:alert(1)"), "");
    assert_eq!(
        block_html_sanitizer::safe_url("https://wire-up.dev"),
        "https://wire-up.dev"
    );
}

#[laravel::test]
fn a_code_block_keeps_its_code_but_cleans_its_heading_and_intro() {
    let cleaned = block_html_sanitizer::for_block(
        "code",
        json!({
            "code": "<script>kept()</script>",
            "heading": { "en": "Install<script>bad()</script>" },
            "intro": { "en": "<p>Run it.</p><iframe src=//evil.test></iframe>" },
        })
        .as_object()
        .cloned()
        .unwrap(),
    );

    assert_eq!(cleaned["code"], "<script>kept()</script>");
    assert_eq!(cleaned["heading"]["en"], "Install");
    assert_eq!(cleaned["intro"]["en"], "<p>Run it.</p>");
}

#[test]
fn harmless_block_html_is_left_byte_for_byte() {
    for value in [
        "<p>Tips &amp; Tricks</p>",
        r#"<div class="wu-prose wu-h2" id="v0-1-1"><p>hi</p></div>"#,
        "Tips & Tricks",
        "#ffffff",
        r#"<a href="https://wire-up.dev" class="wu-link">docs</a>"#,
        r#"<img src="/media/shot.png" alt="a shot">"#,
        "<p>Learn javascript: the good parts</p>",
        "",
        "<p class=lead>Fish<br/>chips</p>",
        "<P>Upper</P>",
        r#"<svg><animate attributeName="opacity" values="0;1" dur="1s"/></svg>"#,
        r#"<svg><animate dur="1s"/></svg>"#,
    ] {
        assert_eq!(block_html_sanitizer::value(value), value);
    }
}

#[test]
fn sanitizing_block_html_twice_changes_nothing_more() {
    let once = block_html_sanitizer::value("<p>Tips & Tricks</p><script>bad()</script>");

    assert_eq!(block_html_sanitizer::value(&once), once);
}

#[laravel::test]
async fn publishing_a_scheduled_page_now_stamps_the_current_time(_: Application) {
    let scheduled = Page::factory()
        .published()
        .state(|page, _| page.published_at(laravel::now() + 7.days()))
        .create()
        .await
        .unwrap();

    let (status, at) = scheduled.publication_attributes(PublishingStatus::Published, None);

    assert_eq!(status, ContentStatus::Published);
    assert!(at.is_some_and(|at| at <= laravel::now().timestamp()));
}

#[laravel::test]
async fn syncing_one_media_slot_leaves_the_others_alone(_: Application) {
    let page = Page::factory().create().await.unwrap();
    let banner = image().await;
    let share = image().await;
    let item = |id: i64| MediaItemInput {
        id,
        crop: None,
        metadata: None,
    };

    page.sync_media_for_role("banner", "en", &[item(banner.id)])
        .await
        .unwrap();
    page.sync_media_for_role("og_image", "fr", &[item(banner.id)])
        .await
        .unwrap();
    page.sync_media_for_role("og_image", "en", &[item(share.id)])
        .await
        .unwrap();

    let mut rows: Vec<(String, String, i64)> = page
        .mediable_rows()
        .await
        .unwrap()
        .into_iter()
        .map(|row| (row.role.unwrap_or_default(), row.locale, row.media_id))
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        [
            ("banner".to_owned(), "en".to_owned(), banner.id),
            ("og_image".to_owned(), "en".to_owned(), share.id),
            ("og_image".to_owned(), "fr".to_owned(), banner.id),
        ]
    );
}
