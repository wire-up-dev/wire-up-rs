use laravel::auth::policy;

use crate::models::User;

pub struct AbilityPolicy;

#[policy]
impl AbilityPolicy {
    pub async fn allows(user: &User, ability: &str) -> laravel::Result<bool> {
        user.may(ability).await
    }
}
