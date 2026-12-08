use laravel::db::Json;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::time::Timestamp;

use crate::models::User;
use crate::services::role_presets::{self, DEVELOPER, Preset};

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

    pub fn has_ability(&self, ability: &str) -> bool {
        self.bypass || self.abilities.0.iter().any(|granted| granted == ability)
    }

    pub fn is_developer(&self) -> bool {
        self.key == DEVELOPER
    }

    pub async fn is_in_use(&self) -> laravel::Result<bool> {
        User::query().filter(User::role_id.eq(self.id)).exists().await
    }

    pub async fn preset(key: &str) -> laravel::Result<Role> {
        let preset = role_presets::find(key)
            .await?
            .ok_or_else(|| laravel::Error::msg(format!("There is no {key} role preset.")))?;

        Self::sync_preset(&preset).await
    }

    pub async fn sync_preset(preset: &Preset) -> laravel::Result<Role> {
        match Role::query().filter(Role::key.eq(preset.key)).first().await? {
            Some(mut role) => {
                update!(role {
                    name: preset.name,
                    abilities: Json(preset.abilities.clone()),
                    bypass: preset.bypass,
                    is_protected: preset.is_protected,
                })
                .await?;

                Ok(role)
            }
            None => {
                create!(Role {
                    key: preset.key,
                    name: preset.name,
                    abilities: Json(preset.abilities.clone()),
                    bypass: preset.bypass,
                    is_protected: preset.is_protected,
                })
                .await
            }
        }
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
