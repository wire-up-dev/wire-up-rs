use laravel::auth::Auth;
use laravel::hash;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::passkeys::PASSWORD_INCORRECT;
use crate::localization;
use crate::models::User;
use crate::services::access_tokens::{self, EXPIRY_DAYS, TokenAccess};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::impersonation;
use crate::services::site_settings::SiteSettings;
use crate::services::text_slug;

#[laravel::input]
#[validate(anyone)]
pub struct NewAccessToken {
    #[validate(required.message("Enter a name."), max_length(255).message("Use :max characters or fewer."))]
    name: String,
    #[validate(required)]
    access: String,
    #[validate(required)]
    days: i64,
    #[validate(required.message("Enter your password."))]
    password: String,
}

async fn current_user(auth: &Auth<User>) -> laravel::Result<User> {
    auth.user().await?.ok_or_else(|| laravel::abort(401))
}

pub async fn setup_command(plain_text: &str) -> laravel::Result<String> {
    let server = match text_slug::slug(&SiteSettings::current().await?.brand_name()) {
        slug if slug.is_empty() => "wire-up".to_owned(),
        slug => slug,
    };
    let url = format!("{}/mcp", laravel::config().app.url.trim_end_matches('/'));

    Ok(format!(
        "claude mcp add --transport http {server} {url} --header \"Authorization: Bearer {plain_text}\""
    ))
}

pub async fn store(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<NewAccessToken>,
) -> laravel::Result<Response> {
    let user = current_user(&auth).await?;

    if !user.may("mcp.use").await? || impersonation::active(&session) {
        return Err(laravel::abort(403));
    }

    let name = form.name.trim();
    let Some(access) = TokenAccess::parse(&form.access) else {
        invalid!(access => localization::t("Choose an option from the list.").await);
    };
    if !EXPIRY_DAYS.contains(&form.days) {
        invalid!(days => localization::t("Choose an option from the list.").await);
    }
    if !hash::check(&form.password, user.password.as_str()).await {
        invalid!(password => localization::t(PASSWORD_INCORRECT).await);
    }

    let (token, plain_text) = access_tokens::create(&user, name, access, form.days).await?;
    entry(ActivityEvent::AccessTokenCreated)
        .label(&token.name)
        .properties(json!({ "access": access.as_str() }))
        .record()
        .await;
    let body: Value = json!({
        "id": token.id,
        "name": token.name,
        "access": access.as_str(),
        "expires_at": token.expires_at,
        "token": plain_text,
        "command": setup_command(&plain_text).await?,
    });
    let mut response = Json(body).into_response();
    *response.status_mut() = StatusCode::CREATED;

    Ok(response)
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let user = current_user(&auth).await?;

    let Some(token) = access_tokens::revoke(&user, id).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    entry(ActivityEvent::AccessTokenRevoked)
        .label(&token.name)
        .record()
        .await;

    Ok(Redirect::back()
        .with("status", localization::t("Token revoked.").await)
        .into_response())
}
