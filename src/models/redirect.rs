use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct Redirect {
    pub id: i64,
    pub from: String,
    pub to: String,
    #[default]
    pub status_code: u16,
    #[default]
    pub origin: String,
    #[default]
    pub hits: u32,
    pub last_hit_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Redirect)]
pub struct RedirectFactory;

impl RedirectFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Redirect> {
        create!(Redirect {
            from: format!("/{}", fake.unique().slug()),
            to: format!("/{}", fake.slug()),
        })
    }
}
