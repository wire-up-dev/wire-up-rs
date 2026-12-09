use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::http::{Next, middleware};
use laravel::model::update;
use laravel::prelude::ToSpan;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use serde_json::json;

use crate::localization;
use crate::models::{AccessToken, User};
use crate::services::access_tokens;
use crate::services::site_settings::SiteSettings;

pub const FAILURES_PER_MINUTE: u32 = 20;
pub const REQUESTS_PER_MINUTE: u32 = 120;
pub const INSECURE: &str = "Connect to this site over https://.";
pub const INVALID: &str = "This token isn’t valid. Make a new one under Account → Security.";
pub const TOO_MANY: &str = "Too many requests. Try again in :seconds seconds.";

const LAST_USED_EVERY_SECONDS: i64 = 60;

#[derive(Clone)]
pub struct McpCaller {
    pub token: AccessToken,
    pub user: User,
}

#[singleton]
pub struct McpTokens;

impl RequestGuard for McpTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        Ok(request.extension::<McpCaller>().map(|caller| caller.user.clone()))
    }
}

async fn refuse(message: &str, status: StatusCode) -> Response {
    let mut response = Json(json!({ "error": localization::t(message).await })).into_response();
    *response.status_mut() = status;
    response
}

async fn too_many_requests(seconds: u64) -> Response {
    let seconds = seconds.max(1).to_string();
    let message = localization::t(TOO_MANY).await.replace(":seconds", &seconds);
    let mut response = Json(json!({ "error": message })).into_response();
    *response.status_mut() = StatusCode::TOO_MANY_REQUESTS;
    if let Ok(value) = seconds.parse() {
        response.headers_mut().insert("retry-after", value);
    }
    response
}

async fn resolve(request: &Request) -> laravel::Result<Option<(AccessToken, User)>> {
    let Some(plain_text) = request.bearer_token() else {
        return Ok(None);
    };
    let Some(token) = access_tokens::find_by_plain_text(plain_text).await? else {
        return Ok(None);
    };

    if token.is_expired() {
        return Ok(None);
    }

    let Some(user) = User::find(token.user_id).await? else {
        return Ok(None);
    };

    if user.active && user.can_access_admin().await? && user.may("mcp.use").await? {
        return Ok(Some((token, user)));
    }

    Ok(None)
}

#[middleware]
pub async fn authenticate_mcp_token(mut request: Request, next: Next) -> laravel::Result<Response> {
    if !SiteSettings::current().await?.remote_mcp_enabled() {
        return Err(laravel::abort(404));
    }

    if laravel::config().app.env.is_production() && !request.is_secure() {
        return Ok(refuse(INSECURE, StatusCode::FORBIDDEN).await);
    }

    let failures = format!("mcp-auth-failures:{}", request.ip());
    let failure_limit = Limit::per_minute(FAILURES_PER_MINUTE);

    if let Err(limited) = rate_limit::check(&failures, failure_limit).await? {
        return Ok(too_many_requests(limited.retry_after().as_secs()).await);
    }

    let Some((mut token, user)) = resolve(&request).await? else {
        rate_limit::hit(&failures, failure_limit).await?;
        return Ok(refuse(INVALID, StatusCode::UNAUTHORIZED).await);
    };

    let requests = format!("mcp-token:{}", token.id);
    if let Err(limited) = rate_limit::attempt(&requests, Limit::per_minute(REQUESTS_PER_MINUTE)).await? {
        return Ok(too_many_requests(limited.retry_after().as_secs()).await);
    }

    let cutoff: Timestamp = (laravel::now() - LAST_USED_EVERY_SECONDS.seconds()).into();
    if token.last_used_at.is_none_or(|used| used < cutoff) {
        update!(token {
            last_used_at: Some(laravel::now())
        })
        .await?;
    }

    request.extensions_mut().insert(McpCaller { token, user });

    Ok(next.run(request).await)
}
