use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct NotFoundPath {
    pub id: i64,
    pub path: String,
    #[default]
    pub hits: u32,
    pub referrer: Option<String>,
    pub last_seen_at: Timestamp,
}

#[factory(NotFoundPath)]
pub struct NotFoundPathFactory;

impl NotFoundPathFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<NotFoundPath> {
        create!(NotFoundPath {
            path: format!("/{}", fake.unique().slug()),
            last_seen_at: laravel::now(),
        })
    }
}
