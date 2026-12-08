use laravel::model::{BelongsTo, Faker, IntoCreate, MorphMany, MorphToMany, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Block, Categorizing, Category, ContentStatus, Mediable, Revision, Slug, Translation, User};

#[model]
pub struct Page {
    pub id: i64,
    pub metadata: Option<serde_json::Value>,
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
