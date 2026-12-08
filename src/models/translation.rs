use laravel::model::{Faker, IntoCreate, MorphTo, MorphType, create, factory, model, morph};
use laravel::time::Timestamp;

use crate::models::{Category, Page, Record, RecordType};

#[morph]
pub enum Translatable {
    Page(Page),
    Record(Record),
    Category(Category),
    RecordType(RecordType),
}

#[model]
pub struct Translation {
    pub id: i64,
    pub key: String,
    pub body: Option<String>,
    pub locale: String,
    pub translatable_type: MorphType<Translatable>,
    pub translatable_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[morph_to]
    pub translatable: MorphTo<Translatable>,
}

#[factory(Translation)]
pub struct TranslationFactory;

impl TranslationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Translation> {
        create!(Translation {
            translatable: Page::factory(),
            key: "title",
            body: fake.sentence(),
            locale: "en",
        })
    }
}
