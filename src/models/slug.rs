use laravel::model::{Faker, IntoCreate, MorphTo, MorphType, create, factory, model, morph};
use laravel::time::Timestamp;

use crate::models::{Page, Record};

#[morph]
pub enum Sluggable {
    Page(Page),
    Record(Record),
}

#[model]
pub struct Slug {
    pub id: i64,
    pub slug: String,
    #[default]
    pub base_path: String,
    pub locale: String,
    pub sluggable_type: MorphType<Sluggable>,
    pub sluggable_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[morph_to]
    pub sluggable: MorphTo<Sluggable>,
}

#[factory(Slug)]
pub struct SlugFactory;

impl SlugFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Slug> {
        create!(Slug {
            sluggable: Page::factory(),
            slug: fake.unique().slug(),
            locale: "en",
        })
    }
}
