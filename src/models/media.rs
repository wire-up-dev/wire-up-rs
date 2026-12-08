use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Mediable;

#[model(table = "media")]
pub struct Media {
    pub id: i64,
    pub r#type: String,
    pub source: String,
    pub etag: Option<String>,
    pub filename: Option<String>,
    pub alt_text: Option<String>,
    pub mime_type: Option<String>,
    pub thumbnail: Option<String>,
    pub size: Option<u64>,
    pub duration: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub metadata: Option<serde_json::Value>,
    #[default]
    pub is_private: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub mediables: HasMany<Mediable>,
}

#[factory(Media)]
pub struct MediaFactory;

impl MediaFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Media> {
        let name = fake.unique().slug();

        create!(Media {
            r#type: "photo",
            source: format!("media/{name}.jpg"),
            filename: format!("{name}.jpg"),
            mime_type: "image/jpeg",
            width: 1600u32,
            height: 900u32,
        })
    }
}
