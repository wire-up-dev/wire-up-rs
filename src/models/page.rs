use laravel::model::{
    BelongsTo, Changes, Column, Draft, Faker, Hooks, IntoCreate, MorphMany, MorphToMany, MorphType, create, factory,
    model,
};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::behaviours::{
    self, Content, HasBlocks, HasCategories, HasMedia, HasPublishing, HasRevisions, HasSeo, HasSlugs, HasTranslations,
    userstamps,
};
use crate::models::{
    Block, Blockable, Categorizable, Categorizing, Category, ContentStatus, MediaOwner, Mediable, Revision,
    Revisionable, Slug, Sluggable, Translatable, Translation, User,
};

#[model(hooks)]
pub struct Page {
    pub id: i64,
    pub metadata: Option<Value>,
    #[default]
    pub status: ContentStatus,
    pub published_at: Option<Timestamp>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[morph_many(Block::blockable)]
    pub blocks: MorphMany<Block>,
    #[morph_many(Translation::translatable)]
    pub translations: MorphMany<Translation>,
    #[morph_many(Slug::sluggable)]
    pub slugs: MorphMany<Slug>,
    #[morph_many(Mediable::mediable)]
    pub mediables: MorphMany<Mediable>,
    #[morph_many(Revision::revisionable)]
    pub revisions: MorphMany<Revision>,
    #[morph_to_many(Categorizing::categorizable)]
    pub categories: MorphToMany<Category>,
    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to(foreign_key = "updated_by")]
    pub editor: BelongsTo<Option<User>>,
}

impl Hooks for Page {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        userstamps::stamp_creating(draft, Page::created_by, Page::updated_by);

        Ok(())
    }

    async fn updating(&mut self, _: &Changes<Self>) -> laravel::Result<()> {
        userstamps::stamp_updating(&mut self.updated_by);

        Ok(())
    }

    async fn deleting(&self) -> laravel::Result<()> {
        behaviours::delete_owned(self).await
    }
}

impl Content for Page {
    fn key(&self) -> i64 {
        self.id
    }

    fn key_column() -> Column<Self, i64> {
        Page::id
    }

    fn status_column() -> Column<Self, ContentStatus> {
        Page::status
    }

    fn published_at_column() -> Column<Self, Option<Timestamp>> {
        Page::published_at
    }

    fn metadata_column() -> Column<Self, Option<Value>> {
        Page::metadata
    }

    fn metadata(&self) -> Option<&Value> {
        self.metadata.as_ref()
    }

    fn status(&self) -> ContentStatus {
        self.status
    }

    fn published_at(&self) -> Option<Timestamp> {
        self.published_at
    }

    fn created_by(&self) -> Option<i64> {
        self.created_by
    }

    fn updated_by(&self) -> Option<i64> {
        self.updated_by
    }

    fn updated_at(&self) -> Timestamp {
        self.updated_at
    }

    fn translatable() -> MorphType<Translatable> {
        MorphType::of::<Page>()
    }

    fn sluggable() -> MorphType<Sluggable> {
        MorphType::of::<Page>()
    }

    fn blockable() -> MorphType<Blockable> {
        MorphType::of::<Page>()
    }

    fn revisionable() -> MorphType<Revisionable> {
        MorphType::of::<Page>()
    }

    fn media_owner() -> MorphType<MediaOwner> {
        MorphType::of::<Page>()
    }

    fn categorizable() -> MorphType<Categorizable> {
        MorphType::of::<Page>()
    }
}

impl HasTranslations for Page {
    const TRANSLATED_ATTRIBUTES: &'static [&'static str] = &["title", "description"];
}

impl HasSlugs for Page {}

impl HasPublishing for Page {}

impl HasBlocks for Page {}

impl HasMedia for Page {}

impl HasCategories for Page {}

impl HasRevisions for Page {}

impl HasSeo for Page {}

#[factory(Page)]
pub struct PageFactory;

impl PageFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Page> {
        create!(Page {})
    }

    pub fn published(self) -> Self {
        self.state(|page, _| page.status(ContentStatus::Published).published_at(laravel::now()))
    }
}
