use crate::models::{Role, User};
use crate::services::role_presets::DEVELOPER;

pub const SELF_LOCK: &str = "You cannot lock yourself out.";
pub const LAST_FULL_ACCESS: &str = "The site must keep one full-access user who can sign in.";

pub struct UserGuard {
    actor_id: Option<i64>,
    actor_role: Option<Role>,
}

impl UserGuard {
    pub async fn for_actor(actor: Option<&User>) -> laravel::Result<Self> {
        let actor_role = match actor {
            Some(actor) => actor.assigned_role().await?,
            None => None,
        };

        Ok(Self {
            actor_id: actor.map(|actor| actor.id),
            actor_role,
        })
    }

    pub async fn can_manage(&self, target: &User) -> laravel::Result<bool> {
        let target_role = target.assigned_role().await?;

        if target_role.as_ref().is_some_and(Role::is_developer) {
            return Ok(self.actor_is_developer());
        }

        Ok(self.has_all_access_of(target_role.as_ref()))
    }

    pub fn can_assign(&self, role: &Role) -> bool {
        !role.is_developer() && self.has_all_access_of(Some(role))
    }

    pub fn can_grant(&self, abilities: &[String]) -> bool {
        if self.actor_bypasses() {
            return true;
        }

        let granted = self
            .actor_role
            .as_ref()
            .map(|role| role.abilities.0.as_slice())
            .unwrap_or_default();

        abilities.iter().all(|ability| granted.contains(ability))
    }

    pub async fn login_lock_reason(&self, target: &User) -> laravel::Result<Option<&'static str>> {
        if self.actor_id == Some(target.id) {
            return Ok(Some(SELF_LOCK));
        }

        let target_bypasses = target.assigned_role().await?.is_some_and(|role| role.bypass);

        if target.active && target_bypasses && Self::is_last_full_access_user(target).await? {
            return Ok(Some(LAST_FULL_ACCESS));
        }

        Ok(None)
    }

    pub async fn is_last_full_access_user(user: &User) -> laravel::Result<bool> {
        let bypass_roles: Vec<i64> = Role::query()
            .filter(Role::bypass.eq(true))
            .get()
            .await?
            .into_iter()
            .map(|role| role.id)
            .collect();

        if bypass_roles.is_empty() {
            return Ok(true);
        }

        Ok(!User::query()
            .filter(User::id.ne(user.id) & User::active.eq(true) & User::role_id.is_in(bypass_roles))
            .exists()
            .await?)
    }

    pub async fn developer_ids() -> laravel::Result<Vec<i64>> {
        let roles: Vec<i64> = Role::query()
            .filter(Role::key.eq(DEVELOPER))
            .get()
            .await?
            .into_iter()
            .map(|role| role.id)
            .collect();

        Ok(User::query()
            .filter(User::role_id.is_in(roles))
            .get()
            .await?
            .into_iter()
            .map(|user| user.id)
            .collect())
    }

    fn actor_bypasses(&self) -> bool {
        self.actor_role.as_ref().is_some_and(|role| role.bypass)
    }

    fn actor_is_developer(&self) -> bool {
        self.actor_role.as_ref().is_some_and(Role::is_developer)
    }

    fn has_all_access_of(&self, role: Option<&Role>) -> bool {
        if self.actor_bypasses() {
            return true;
        }

        let Some(role) = role else {
            return true;
        };

        !role.bypass && self.can_grant(&role.abilities.0)
    }
}
