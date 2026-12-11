use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::civil;

#[model]
pub struct ElementStat {
    pub id: i64,
    pub day: civil::Date,
    pub path: String,
    pub name: String,
    #[default]
    pub impressions: u32,
    #[default]
    pub hovers: u32,
    #[default]
    pub clicks: u32,
}

#[factory(ElementStat)]
pub struct ElementStatFactory;

impl ElementStatFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ElementStat> {
        create!(ElementStat {
            day: laravel::now().date(),
            path: "/".to_owned(),
            name: fake.unique().slug(),
        })
    }
}
