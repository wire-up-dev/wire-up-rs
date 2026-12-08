use laravel::model::{BelongsTo, Faker, IntoCreate, MorphTo, MorphType, create, factory, model, morph};
use laravel::time::Timestamp;

use crate::models::{Page, Record, User};

#[morph]
pub enum Revisionable {
    Page(Page),
    Record(Record),
}

#[model]
pub struct Revision {
    pub id: i64,
    pub revisionable_type: MorphType<Revisionable>,
    pub revisionable_id: i64,
    pub user_id: Option<i64>,
    pub source: String,
    pub hash: String,
    pub content: serde_json::Value,
    pub created_at: Option<Timestamp>,

    #[morph_to]
    pub revisionable: MorphTo<Revisionable>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

#[factory(Revision)]
pub struct RevisionFactory;

impl RevisionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Revision> {
        let content = serde_json::json!({});

        create!(Revision {
            revisionable: Page::factory(),
            source: "editor",
            hash: fake.unique().alphanumeric(64),
            content,
            created_at: laravel::now(),
        })
    }
}
