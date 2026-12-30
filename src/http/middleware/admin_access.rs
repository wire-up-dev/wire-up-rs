use laravel::auth::Auth;
use laravel::http::{Next, StatusCode, middleware};
use laravel::prelude::*;

use crate::localization;
use crate::models::User;
use crate::services::settings;
use crate::services::site_settings::SiteSettings;
use crate::services::two_factor::PASSKEY_SESSION_KEY;

pub const SECURITY_PATH: &str = "/admin/account/security";

async fn two_factor_required() -> laravel::Result<bool> {
    if settings::read_failure().await?.is_none() {
        return Ok(SiteSettings::current().await?.requires_two_factor());
    }

    Ok(settings::stored("require_two_factor")
        .await
        .map_or(true, |stored| SiteSettings::from_map(stored).requires_two_factor()))
}

pub async fn two_factor_satisfied(user: &User, session: &Session) -> laravel::Result<bool> {
    Ok(!two_factor_required().await?
        || user.has_enabled_two_factor()
        || session.get::<bool>(PASSKEY_SESSION_KEY) == Some(true))
}

pub fn signed_out(request: &Request) -> Response {
    if request.header("x-inertia").is_some() {
        StatusCode::UNAUTHORIZED.into_response()
    } else {
        Redirect::to("/login").into_response()
    }
}

#[middleware]
pub async fn redirect_signed_in(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(next.run(request).await);
    };

    if user.can_access_admin().await? {
        return Ok(Redirect::to("/admin").into_response());
    }

    Ok(Redirect::to(localization::url("/").await).into_response())
}

#[middleware]
pub async fn only_admins(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(signed_out(&request));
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
