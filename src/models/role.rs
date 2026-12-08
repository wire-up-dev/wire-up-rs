use laravel::db::Json;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct Role {
    pub id: i64,
    pub key: String,
    pub name: String,
    pub abilities: Json<Vec<String>>,
    #[default]
    pub bypass: bool,
    #[default]
    pub is_protected: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub users: HasMany<User>,
}

impl Role {
    pub fn can_access_admin(&self) -> bool {
        self.bypass || !self.abilities.0.is_empty()
    }
}

#[factory(Role)]
pub struct RoleFactory;

impl RoleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Role> {
        let abilities = Json(vec![]);

        create!(Role {
            key: fake.unique().slug(),
            name: fake.word(),
            abilities,
        })
    }

    pub fn bypass(self) -> Self {
        self.state(|role, _| role.bypass(true))
    }
}
