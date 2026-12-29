use std::net::IpAddr;

use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, civil};

use crate::models::Role;
use crate::services::role_presets::DEVELOPER;

#[model]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub two_factor_secret: Option<String>,
    #[serde(skip)]
    pub two_factor_recovery_codes: Option<String>,
    pub two_factor_confirmed_at: Option<Timestamp>,
    pub photo: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub stripe_id: Option<String>,
    pub pm_type: Option<String>,
    pub pm_last_four: Option<String>,
    pub trial_ends_at: Option<Timestamp>,
    pub role_id: Option<i64>,
    #[default]
    pub active: bool,
    #[default]
    pub locale: String,
    pub last_seen_at: Option<civil::DateTime>,
    pub invited_at: Option<Timestamp>,
    pub user_agent: Option<String>,
    pub last_ip: Option<IpAddr>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub role: BelongsTo<Option<Role>>,
}

pub const APPEARANCES: [&str; 3] = ["light", "dark", "system"];

impl User {
    pub fn appearance(&self) -> &'static str {
        let stored = self
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("appearance"))
            .and_then(serde_json::Value::as_str);

        APPEARANCES
            .into_iter()
            .find(|value| Some(*value) == stored)
            .unwrap_or("system")
    }

    pub fn single_key_shortcuts(&self) -> bool {
        self.metadata
            .as_ref()
            .and_then(|metadata| metadata.get("single_key_shortcuts"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true)
    }

    pub async fn assigned_role(&self) -> laravel::Result<Option<Role>> {
        let Some(role_id) = self.role_id else {
            return Ok(None);
        };

        Role::query().filter(Role::id.eq(role_id)).first().await
    }

    pub async fn can_access_admin(&self) -> laravel::Result<bool> {
        Ok(self.assigned_role().await?.is_some_and(|role| role.can_access_admin()))
    }

    pub async fn is_developer(&self) -> laravel::Result<bool> {
        Ok(self.assigned_role().await?.is_some_and(|role| role.is_developer()))
    }

    pub fn has_enabled_two_factor(&self) -> bool {
        self.two_factor_secret.is_some() && self.two_factor_confirmed_at.is_some()
    }

    pub async fn may(&self, ability: &str) -> laravel::Result<bool> {
        let Some(role) = self.assigned_role().await? else {
            return Ok(false);
        };

        if ability == DEVELOPER {
            return Ok(role.is_developer());
        }

        Ok(role.bypass || (ability.contains('.') && role.has_ability(ability)))
    }

    pub async fn visible_name(&self, viewer: Option<&User>) -> laravel::Result<String> {
        if !self.is_developer().await? {
            return Ok(self.name.clone());
        }

        let viewer_is_developer = match viewer {
            Some(viewer) => viewer.is_developer().await?,
            None => false,
        };

        Ok(if viewer_is_developer {
            self.name.clone()
        } else {
            "Developer".to_string()
        })
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn role(self, role: &Role) -> Self {
        let role_id = role.id;

        self.state(move |user, _| user.role_id(role_id))
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
