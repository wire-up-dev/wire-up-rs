use laravel::model::{BelongsTo, Faker, IntoCreate, MorphTo, MorphType, create, factory, model, morph};
use laravel::time::Timestamp;

use crate::models::{Media, Page, Record};

#[morph]
pub enum MediaOwner {
    Page(Page),
    Record(Record),
}

#[model]
pub struct Mediable {
    pub id: i64,
    pub media_id: i64,
    pub mediable_type: MorphType<MediaOwner>,
    pub mediable_id: i64,
    pub locale: String,
    pub role: Option<String>,
    pub crop: Option<serde_json::Value>,
    pub metadata: Option<serde_json::Value>,
    #[default]
    pub position: u16,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub media: BelongsTo<Media>,
    #[morph_to]
    pub mediable: MorphTo<MediaOwner>,
}

#[factory(Mediable)]
pub struct MediableFactory;

impl MediableFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Mediable> {
        create!(Mediable {
            media: Media::factory(),
            mediable: Page::factory(),
            locale: "en",
            role: "cover",
        })
    }
}
