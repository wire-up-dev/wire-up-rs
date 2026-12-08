use app::models::{Block, Blockable, Category, Locale, Mediable, Page, Record, RecordType, Slug, Translation};
use laravel::model::{MorphType, create};
use laravel::testing::prelude::*;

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
