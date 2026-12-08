use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct Setting {
    pub id: i64,
    pub key: String,
    pub value: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Setting)]
pub struct SettingFactory;

impl SettingFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Setting> {
        let value = serde_json::Value::String(fake.word());

        create!(Setting {
            key: fake.unique().slug(),
            value,
        })
    }
}
