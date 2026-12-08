use std::net::IpAddr;

use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, civil};

use crate::models::Role;

#[model]
#[derive(Authenticatable)]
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

impl User {
    pub async fn can_access_admin(&self) -> laravel::Result<bool> {
        let Some(role_id) = self.role_id else {
            return Ok(false);
        };

        Ok(Role::query()
            .filter(Role::id.eq(role_id))
            .first()
            .await?
            .is_some_and(|role| role.can_access_admin()))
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

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
