use app::localization;
use app::models::behaviours::{block_plain_text, crop_string, normalize_layout, userstamps};
use app::models::{
    Block, Blockable, Booking, BookingStatus, Category, Field, HasSeo, Locale, Mediable, OrderStatus, Page, Record,
    RecordType, RevisionSource, Role, Slug, Subscription, Translation, User, field_key, field_type,
};
use app::theme::is_dark_surface;
use laravel::model::{MorphType, create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Map, Value, json};

#[laravel::test]
async fn the_locales_are_seeded_by_the_migration(_: Application) {
    let locales = Locale::all().await.unwrap();

    assert_eq!(locales.len(), 62);

    let english = locales.iter().find(|locale| locale.code == "en").unwrap();
    let arabic = locales.iter().find(|locale| locale.code == "ar").unwrap();

    assert!(english.active && english.published && !english.rtl);
    assert!(!arabic.active && arabic.published && arabic.rtl);
    assert_eq!(locales.iter().filter(|locale| locale.active).count(), 1);
}

#[laravel::test]
async fn a_page_owns_blocks_translations_slugs_and_media(_: Application) {
    let page = Page::factory().published().create().await.unwrap();

    create!(page.blocks() { r#type: "hero", position: 1u32 }).await.unwrap();
    create!(page.blocks() { r#type: "text" }).await.unwrap();
    create!(page.translations() { key: "title", body: "Home", locale: "en" })
        .await
        .unwrap();
    create!(page.slugs() { slug: "home", locale: "en" }).await.unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &page)
        .create()
        .await
        .unwrap();

    let page = Page::query()
        .with((Page::blocks, Page::translations, Page::slugs, Page::mediables))
        .find_or_fail(page.id)
        .await
        .unwrap();

    assert_eq!(page.blocks.len(), 2);
    assert_eq!(page.translations[0].body.as_deref(), Some("Home"));
    assert_eq!(page.slugs[0].slug, "home");
    assert_eq!(page.mediables.len(), 1);

    let block = Block::query()
        .filter(Block::blockable_type.eq(MorphType::of::<Page>()))
        .with(Block::blockable)
        .first()
        .await
        .unwrap()
        .unwrap();

    assert!(matches!(&*block.blockable, Blockable::Page(parent) if parent.id == page.id));
}

#[laravel::test]
async fn a_slug_is_unique_per_locale_and_path(_: Application) {
    let page = Page::factory().create().await.unwrap();
    let other = Page::factory().create().await.unwrap();

    create!(page.slugs() { slug: "about", locale: "en" }).await.unwrap();

    assert!(create!(other.slugs() { slug: "about", locale: "en" }).await.is_err());
}

#[laravel::test]
async fn a_translation_is_unique_per_key_locale_and_owner(_: Application) {
    let page = Page::factory().create().await.unwrap();

    create!(page.translations() { key: "title", body: "One", locale: "en" })
        .await
        .unwrap();

    assert!(
        create!(page.translations() { key: "title", body: "Two", locale: "en" })
            .await
            .is_err()
    );
    assert!(
        create!(page.translations() { key: "title", body: "Un", locale: "fr" })
            .await
            .is_ok()
    );
}

#[laravel::test]
async fn a_record_type_in_use_cannot_be_deleted(_: Application) {
    let record = Record::factory().create().await.unwrap();
    let record_type = RecordType::find(record.record_type_id).await.unwrap().unwrap();

    assert!(record_type.delete().await.is_err());

    let empty = RecordType::factory().create().await.unwrap();

    assert!(empty.delete().await.is_ok());
}

#[laravel::test]
async fn categories_attach_to_pages_and_records(_: Application) {
    let category = Category::factory().create().await.unwrap();
    let page = Page::factory().create().await.unwrap();
    let record = Record::factory().create().await.unwrap();

    page.categories().attach(&category).await.unwrap();
    record.categories().attach(&category).await.unwrap();

    let category = Category::query()
        .with((Category::pages, Category::records))
        .find_or_fail(category.id)
        .await
        .unwrap();

    assert_eq!(category.pages.len(), 1);
    assert_eq!(category.records.len(), 1);

    page.categories().sync([] as [i64; 0]).await.unwrap();

    assert_eq!(page.categories().count().await.unwrap(), 0);
    assert_eq!(record.categories().count().await.unwrap(), 1);
}

#[laravel::test]
async fn the_morph_names_match_the_php_app(_: Application) {
    let slug = Slug::factory().create().await.unwrap();
    let translation = Translation::factory()
        .state(|translation, _| translation.translatable(RecordType::factory()))
        .create()
        .await
        .unwrap();

    assert_eq!(slug.sluggable_type.name(), "page");
    assert_eq!(translation.translatable_type.name(), "record_type");
}

#[laravel::test]
async fn booking_and_order_statuses_have_colours_and_bookings_fall_back_to_the_service_name(_: Application) {
    assert_eq!(BookingStatus::PendingPayment.color(), "amber");
    assert_eq!(OrderStatus::Cancelled.color(), "zinc");
    assert_eq!(OrderStatus::Refunded.color(), "red");

    let unnamed = Booking::factory()
        .state(|booking, _| booking.name(Some(String::new())).status(BookingStatus::PendingPayment))
        .create()
        .await
        .unwrap();

    assert_eq!(unnamed.label(), "Coaching session");
    assert!(unnamed.may_still_be_paid().await);
}

#[laravel::test]
async fn a_subscription_on_trial_stays_valid_while_its_payment_is_incomplete(_: Application) {
    let member_id = User::factory().create().await.unwrap().id;
    let trialing = Subscription::factory()
        .state(move |subscription, _| {
            subscription
                .user_id(member_id)
                .stripe_status("incomplete")
                .trial_ends_at(Some(laravel::now().timestamp() + 72.hours()))
        })
        .create()
        .await
        .unwrap();
    let lapsed = Subscription::factory()
        .state(move |subscription, _| {
            subscription
                .user_id(member_id)
                .stripe_status("incomplete")
                .trial_ends_at(Some(laravel::now().timestamp() - 1.hours()))
        })
        .create()
        .await
        .unwrap();

    assert!(trialing.is_valid());
    assert!(!lapsed.is_valid());
}

#[laravel::test]
async fn a_deleted_role_preset_is_created_again(_: Application) {
    Role::query().filter(Role::key.eq("editor")).delete().await.unwrap();

    let editor = Role::preset("editor").await.unwrap();
    let preset = app::services::role_presets::find("editor").await.unwrap().unwrap();

    assert_eq!(editor.name, preset.name);
    assert_eq!(editor.abilities.0, preset.abilities);
    assert_eq!(editor.is_protected, preset.is_protected);
    assert_eq!(Role::query().filter(Role::key.eq("editor")).count().await.unwrap(), 1);
}

#[laravel::test]
async fn record_type_names_and_record_excerpts_prefer_the_current_language(_: Application) {
    let record_type = RecordType::factory()
        .state(|record_type, _| record_type.name("Projects"))
        .create()
        .await
        .unwrap();
    assert_eq!(record_type.display_name().await.unwrap(), "Projects");
    assert_eq!(record_type.item_name().await.unwrap(), "project");

    create!(record_type.translations() { key: "name", body: "Projets", locale: "en" })
        .await
        .unwrap();
    assert_eq!(record_type.display_name().await.unwrap(), "Projets");

    let record = Record::factory()
        .for_(Record::record_type, &record_type)
        .state(|record, _| record.data(Some(json!({ "overview": { "en": "<p>An   overview</p>" } }))))
        .create()
        .await
        .unwrap();
    assert_eq!(record.display_excerpt(50).await.unwrap(), "An overview");

    let journal = RecordType::factory()
        .state(|record_type, _| record_type.name("Journal"))
        .create()
        .await
        .unwrap();
    assert_eq!(journal.item_name().await.unwrap(), "journal entry");

    let entities = Record::factory()
        .for_(Record::record_type, &record_type)
        .state(|record, _| {
            record.data(Some(
                json!({ "overview": { "en": "<p>A shop&rsquo;s catalogue &mdash; caf&eacute;&nbsp;menu &amp;rarr;</p>" } }),
            ))
        })
        .create()
        .await
        .unwrap();
    assert_eq!(
        entities.display_excerpt(50).await.unwrap(),
        "A shop’s catalogue — café menu &rarr;"
    );
    assert_eq!(entities.display_excerpt(15).await.unwrap(), "A shop’s catalo...");
}

#[laravel::test]
async fn linked_ids_read_numbers_text_and_flags(_: Application) {
    let record = Record::factory()
        .state(|record, _| record.data(Some(json!({ "related": [4, 5.9, " 6 ", true, false, null, "x"] }))))
        .create()
        .await
        .unwrap();
    let field: Field = serde_json::from_value(json!({ "key": "related", "type": "records" })).unwrap();

    assert_eq!(record.linked_ids(&field), [4, 5, 6, 1]);
}

#[test]
fn field_settings_accept_numbers_and_flags() {
    let numbered: Field = serde_json::from_value(json!({ "key": 7, "type": false })).unwrap();
    let flagged: Field = serde_json::from_value(json!({ "key": true, "type": null })).unwrap();

    assert_eq!(field_key(&numbered), "7");
    assert_eq!(field_key(&flagged), "1");
    assert_eq!(field_type(&numbered), None);
}

#[laravel::test]
async fn layouts_read_numbers_and_flags_as_text(_: Application) {
    let layout = normalize_layout(&json!({
        "backgroundColor": 123,
        "backgroundImage": { "source": true },
    }));

    assert_eq!(layout.background_color.as_deref(), Some("123"));
    assert!(layout.background_image.is_some_and(|url| url.contains('1')));
}

#[test]
fn revision_sources_round_trip_through_their_names() {
    for source in [
        RevisionSource::Editor,
        RevisionSource::Assistant,
        RevisionSource::Agent,
        RevisionSource::System,
    ] {
        assert_eq!(RevisionSource::parse(source.as_str()), Some(source));
    }
    assert_eq!(RevisionSource::parse("robot"), None);
}

#[laravel::test]
async fn crop_strings_ignore_unknown_keys_and_read_text_and_flags(_: Application) {
    let params = serde_json::from_value::<Map<String, Value>>(json!({
        "w": "640.7",
        "h": true,
        "q": ["high"],
        "blur": 5,
    }))
    .unwrap();

    assert_eq!(
        crop_string(Some(&json!({ "crop_w": 300.5 })), &params),
        "w=640,h=1,crop=300-800-0-0,q=0,fm=jpg"
    );
}

#[laravel::test]
async fn plain_text_skips_scalars_and_empty_blocks(_: Application) {
    assert_eq!(block_plain_text(&json!("loose"), "en"), "");

    let page = Page::factory().create().await.unwrap();
    create!(page.blocks() { r#type: "text" }).await.unwrap();
    create!(page.blocks() { r#type: "text", content: json!({ "body": { "en": "<p>Kept</p>" } }) })
        .await
        .unwrap();

    assert_eq!(page.plain_text(Some("en")).await.unwrap(), "Kept");
}

#[laravel::test]
async fn paused_userstamps_leave_the_last_editor_on_updates(_: Application) {
    let author = User::factory().create().await.unwrap();
    let robot = User::factory().create().await.unwrap();
    userstamps::act_as(Some(author.id));
    let mut page = Page::factory().create().await.unwrap();

    userstamps::act_as(Some(robot.id));
    userstamps::without_userstamps(update!(page {
        metadata: Some(json!({ "noindex": true }))
    }))
    .await
    .unwrap();
    userstamps::act_as(None);

    assert_eq!(Page::find_or_fail(page.id).await.unwrap().updated_by, Some(author.id));
}

#[laravel::test]
async fn deleting_a_language_drops_it_from_the_active_list(_: Application) {
    let mut french = Locale::query()
        .filter(Locale::code.eq("fr"))
        .first()
        .await
        .unwrap()
        .unwrap();
    update!(french { active: true }).await.unwrap();
    assert!(
        localization::active_locale_codes()
            .await
            .unwrap()
            .contains(&"fr".to_owned())
    );

    Locale::query()
        .filter(Locale::code.eq("fr"))
        .first()
        .await
        .unwrap()
        .unwrap()
        .delete()
        .await
        .unwrap();

    assert!(
        !localization::active_locale_codes()
            .await
            .unwrap()
            .contains(&"fr".to_owned())
    );
}

#[test]
fn short_or_odd_colours_are_never_dark_surfaces() {
    let palette = vec![
        ("short".to_owned(), "#000".to_owned()),
        ("odd".to_owned(), "#zz0000".to_owned()),
        ("dark".to_owned(), "#101010".to_owned()),
    ];

    assert!(!is_dark_surface(&palette, "short"));
    assert!(!is_dark_surface(&palette, "odd"));
    assert!(!is_dark_surface(&palette, "missing"));
    assert!(is_dark_surface(&palette, "dark"));
}

#[laravel::test]
async fn a_language_still_used_by_content_cannot_be_deleted(_: Application) {
    let locale = async |code: &str| {
        Locale::query()
            .filter(Locale::code.eq(code))
            .first()
            .await
            .unwrap()
            .unwrap()
    };
    let page = Page::factory().create().await.unwrap();
    create!(Translation {
        translatable_type: MorphType::of::<Page>(),
        translatable_id: page.id,
        locale: "fr",
        key: "title",
        body: "Bonjour",
    })
    .await
    .unwrap();
    create!(Slug::factory() {
        locale: "de",
        sluggable_type: MorphType::of::<Page>(),
        sluggable_id: page.id,
    })
    .await
    .unwrap();
    create!(Mediable::factory() {
        locale: "es",
        mediable_type: MorphType::of::<Page>(),
        mediable_id: page.id,
    })
    .await
    .unwrap();

    for code in ["fr", "de", "es"] {
        assert!(locale(code).await.delete().await.is_err(), "{code}");
    }

    assert_eq!(
        Translation::query()
            .filter(Translation::locale.eq("fr"))
            .count()
            .await
            .unwrap(),
        1
    );
    assert_eq!(Slug::query().filter(Slug::locale.eq("de")).count().await.unwrap(), 1);
    assert_eq!(
        Mediable::query()
            .filter(Mediable::locale.eq("es"))
            .count()
            .await
            .unwrap(),
        1
    );
    assert!(locale("it").await.delete().await.is_ok());
}
