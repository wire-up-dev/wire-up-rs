use laravel::model::{Faker, IntoCreate, MorphKey, MorphMany, MorphedByMany, create, factory, join_row, model, morph};
use laravel::time::Timestamp;

use crate::models::{Page, Record, Translation};

#[morph]
pub enum Categorizable {
    Page(Page),
    Record(Record),
}

#[join_row(table = "categorizables")]
pub struct Categorizing {
    pub categorizable: MorphKey<Categorizable>,
}

#[model]
pub struct Category {
    pub id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[morph_many(Translation::translatable)]
    pub translations: MorphMany<Translation>,
    #[morphed_by_many(Categorizing::categorizable)]
    pub pages: MorphedByMany<Page>,
    #[morphed_by_many(Categorizing::categorizable)]
    pub records: MorphedByMany<Record>,
}

#[factory(Category)]
pub struct CategoryFactory;

impl CategoryFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Category> {
        create!(Category {})
    }
}
