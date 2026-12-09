use laravel::auth::Auth;
use laravel::prelude::Session;

use crate::models::User;

pub const SESSION_KEY: &str = "impersonator_id";

pub fn impersonator_id(session: &Session) -> Option<i64> {
    session.get::<i64>(SESSION_KEY)
}

pub fn active(session: &Session) -> bool {
    impersonator_id(session).is_some()
}

pub async fn can_start(actor: &User, target: &User, session: &Session) -> laravel::Result<bool> {
    Ok(!active(session)
        && actor.id != target.id
        && target.active
        && actor.may("users.edit").await?
        && !target.can_access_admin().await?)
}

pub async fn start(auth: &Auth<User>, session: &Session, actor: &User, target: &User) -> laravel::Result<()> {
    if !can_start(actor, target, session).await? {
        return Err(laravel::abort(403));
    }

    auth.login(target).await?;
    session.put(SESSION_KEY, actor.id);

    Ok(())
}

pub async fn stop(auth: &Auth<User>, session: &Session, member: &User) -> laravel::Result<String> {
    let impersonator = match impersonator_id(session) {
        Some(id) => User::find(id).await?,
        None => None,
    };

    match impersonator {
        Some(impersonator) if impersonator.active && impersonator.can_access_admin().await? => {
            auth.login(&impersonator).await?;
            session.forget(SESSION_KEY);

            Ok(format!("/admin/users/{}", member.id))
        }
        _ => {
            auth.logout().await?;

            Ok("/login".to_owned())
        }
    }
}
