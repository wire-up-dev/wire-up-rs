use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct Locale {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub endonym: Option<String>,
    pub script: Option<String>,
    pub regional: Option<String>,
    #[default]
    pub rtl: bool,
    #[default]
    pub active: bool,
    #[default]
    pub published: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Locale)]
pub struct LocaleFactory;

impl LocaleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Locale> {
        create!(Locale {
            code: fake.unique().alphanumeric(5).to_lowercase(),
            name: fake.word(),
            script: "Latn",
            active: true,
            published: true,
        })
    }
}
