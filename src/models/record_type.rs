use laravel::model::{Faker, HasMany, IntoCreate, MorphMany, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Record, Translation};

#[model]
pub struct RecordType {
    pub id: i64,
    pub key: String,
    pub slug_prefix: String,
    #[default]
    pub icon: String,
    pub name: String,
    pub fields: Option<serde_json::Value>,
    #[default]
    pub breadcrumbs: bool,
    #[default]
    pub has_detail_page: bool,
    #[default]
    pub has_index_page: bool,
    #[default]
    pub sellable: bool,
    #[default]
    pub bookable: bool,
    #[default]
    pub admin_only: bool,
    #[default]
    pub position: u32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub records: HasMany<Record>,
    #[morph_many(Translation::translatable)]
    pub translations: MorphMany<Translation>,
}

#[factory(RecordType)]
pub struct RecordTypeFactory;

impl RecordTypeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<RecordType> {
        let key = fake.unique().slug();
        let slug_prefix = key.clone();

        create!(RecordType {
            key,
            slug_prefix,
            name: fake.word(),
        })
    }
}
