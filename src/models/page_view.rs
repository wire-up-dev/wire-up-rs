use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::civil;

#[model]
pub struct PageView {
    pub id: i64,
    pub day: civil::Date,
    pub path: String,
    #[default]
    pub views: u32,
}

#[factory(PageView)]
pub struct PageViewFactory;

impl PageViewFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PageView> {
        create!(PageView {
            day: laravel::now().date(),
            path: format!("/{}", fake.unique().slug()),
            views: 1,
        })
    }
}
