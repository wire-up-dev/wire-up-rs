use laravel::model::{
    BelongsTo, Changes, Column, Draft, Faker, Hooks, IntoCreate, MorphMany, MorphToMany, MorphType, create, factory,
    model,
};
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::localization;
use crate::models::behaviours::{
    self, Content, HasBlocks, HasCategories, HasMedia, HasPublishing, HasRevisions, HasSeo, HasSlugs, HasTranslations,
    userstamps,
};
use crate::models::{
    Block, Blockable, Categorizable, Categorizing, Category, ContentStatus, MediaOwner, Mediable, RecordType, Revision,
    Revisionable, Slug, Sluggable, Translatable, Translation, User,
};
use crate::services::{deleted_records, editor_media};

#[model(hooks)]
pub struct Record {
    pub id: i64,
    pub record_type_id: i64,
    pub data: Option<Value>,
    pub stock: Option<u32>,
    pub metadata: Option<Value>,
    #[default]
    pub status: ContentStatus,
    pub published_at: Option<Timestamp>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub record_type: BelongsTo<RecordType>,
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

impl Hooks for Record {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        userstamps::stamp_creating(draft, Record::created_by, Record::updated_by);

        Ok(())
    }

    async fn updating(&mut self, _: &Changes<Self>) -> laravel::Result<()> {
        userstamps::stamp_updating(&mut self.updated_by);

        Ok(())
    }

    async fn deleting(&self) -> laravel::Result<()> {
        if deleted_records::is_kept(self.id).await? {
            behaviours::delete_current(self).await
        } else {
            behaviours::delete_owned(self).await
        }
    }
}

impl Content for Record {
    fn key(&self) -> i64 {
        self.id
    }

    fn key_column() -> Column<Self, i64> {
        Record::id
    }

    fn status_column() -> Column<Self, ContentStatus> {
        Record::status
    }

    fn published_at_column() -> Column<Self, Option<Timestamp>> {
        Record::published_at
    }

    fn metadata_column() -> Column<Self, Option<Value>> {
        Record::metadata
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
        MorphType::of::<Record>()
    }

    fn sluggable() -> MorphType<Sluggable> {
        MorphType::of::<Record>()
    }

    fn blockable() -> MorphType<Blockable> {
        MorphType::of::<Record>()
    }

    fn revisionable() -> MorphType<Revisionable> {
        MorphType::of::<Record>()
    }

    fn media_owner() -> MorphType<MediaOwner> {
        MorphType::of::<Record>()
    }

    fn categorizable() -> MorphType<Categorizable> {
        MorphType::of::<Record>()
    }

    fn revision_data(&self) -> Option<Value> {
        Some(self.data.clone().unwrap_or_else(|| json!({})))
    }
}

impl HasTranslations for Record {
    const TRANSLATED_ATTRIBUTES: &'static [&'static str] = &["title", "description"];

    async fn translation_rows(&self) -> laravel::Result<Vec<Translation>> {
        match self.translations.try_loaded() {
            Some(rows) => Ok(rows.to_vec()),
            None => {
                Translation::query()
                    .filter(self.translation_owner())
                    .order_by(Translation::id)
                    .get()
                    .await
            }
        }
    }
}

impl HasSlugs for Record {
    async fn slug_base_path(&self) -> laravel::Result<String> {
        Ok(RecordType::query().find_or_fail(self.record_type_id).await?.slug_prefix)
    }
}

impl HasPublishing for Record {}

impl HasBlocks for Record {}

impl HasMedia for Record {
    async fn mediable_rows(&self) -> laravel::Result<Vec<Mediable>> {
        match editor_media::previewed_rows(self).await? {
            Some(rows) => Ok(rows),
            None => {
                Mediable::query()
                    .filter(self.mediable_owner())
                    .with(Mediable::media)
                    .order_by(Mediable::position)
                    .order_by(Mediable::created_at.desc())
                    .get()
                    .await
            }
        }
    }
}

impl HasCategories for Record {}

impl HasRevisions for Record {}

impl HasSeo for Record {
    fn lead_text(&self, locale: &str) -> String {
        match self
            .data
            .as_ref()
            .and_then(|data| data.get("overview"))
            .and_then(|overview| localization::text_or_default(overview, locale))
        {
            Some(serde_json::Value::String(overview)) => behaviours::strip_tags(overview),
            _ => String::new(),
        }
    }
}

#[factory(Record)]
pub struct RecordFactory;

impl RecordFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Record> {
        create!(Record {
            record_type: RecordType::factory(),
        })
    }

    pub fn published(self) -> Self {
        self.state(|record, _| record.status(ContentStatus::Published).published_at(laravel::now()))
    }
}
