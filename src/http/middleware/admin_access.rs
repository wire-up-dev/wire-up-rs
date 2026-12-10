use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::User;
use crate::services::site_settings::SiteSettings;
use crate::services::two_factor::PASSKEY_SESSION_KEY;

pub const SECURITY_PATH: &str = "/admin/account/security";

pub async fn two_factor_satisfied(user: &User, session: &Session) -> laravel::Result<bool> {
    Ok(!SiteSettings::current().await?.requires_two_factor()
        || user.has_enabled_two_factor()
        || session.get::<bool>(PASSKEY_SESSION_KEY) == Some(true))
}

#[middleware]
pub async fn redirect_signed_in(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(next.run(request).await);
    };

    Ok(Redirect::to(if user.can_access_admin().await? { "/admin" } else { "/" }).into_response())
}

#[middleware]
pub async fn only_admins(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(Redirect::to("/login").into_response());
    };

    if !user.can_access_admin().await? {
        return Ok(Redirect::to("/").into_response());
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn require_two_factor(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if request.path() != SECURITY_PATH
        && let Some(user) = auth.user().await?
        && user.can_access_admin().await?
        && !two_factor_satisfied(&user, &session).await?
    {
        return Ok(Redirect::to(SECURITY_PATH).into_response());
    }

    Ok(next.run(request).await)
}
