use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::model::update;
use laravel::prelude::*;

use crate::http::middleware::admin_access::signed_out;
use crate::models::User;
use crate::models::behaviours::userstamps;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::{activity_log, error_reports, impersonation, viewer_clock};

const STALE_AFTER_SECONDS: i64 = 60;

#[middleware]
pub async fn log_out_inactive_users(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && !user.active
    {
        auth.logout().await?;
        entry(ActivityEvent::SignedOut).by(Some(user.id)).record().await;

        if request.expects_json() {
            return Err(laravel::abort(401));
        }

        return Ok(signed_out(&request));
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn remember_error_address(request: Request, next: Next) -> laravel::Result<Response> {
    error_reports::remember_address(request.method().as_str(), request.url().as_str());

    Ok(next.run(request).await)
}

#[middleware]
pub async fn remember_activity_context(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let user_id = auth.user().await?.map(|user| user.id);
    userstamps::act_as(user_id);
    viewer_clock::remember(request.headers());
    activity_log::remember_request(
        Some(request.ip().to_string()),
        user_id,
        impersonation::impersonator_id(&session),
    );

    if user_id.is_some() && !impersonation::active(&session) && auth.via_remember().await? {
        entry(ActivityEvent::SignedIn).by(user_id).record().await;
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn track_user_access(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let user = match impersonation::active(&session) {
        true => None,
        false => auth.user().await?,
    };
    let user_agent = request.header("user-agent").map(str::to_owned);
    let ip = request.ip();
    let response = next.run(request).await;

    if let Some(mut user) = user {
        let now = laravel::now();
        let stale = user
            .last_seen_at
            .is_none_or(|seen| now.datetime().duration_since(seen).as_secs() > STALE_AFTER_SECONDS);

        if stale {
            update!(user {
                last_seen_at: now.datetime(),
                last_ip: ip,
                user_agent: user_agent,
            })
            .await?;
        }
    }

    Ok(response)
}
