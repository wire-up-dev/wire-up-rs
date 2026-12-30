use laravel::auth::Auth;
use laravel::hash;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use serde_json::Value;

use crate::http::handlers::auth::{self, ensure_field_not_limited, signed_in_redirect};
use crate::localization;
use crate::models::User;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::passkeys::{self, FAILED};
use crate::services::two_factor::PASSKEY_SESSION_KEY;

pub const PASSWORD_INCORRECT: &str = "The password is incorrect.";

const SIGN_IN_ATTEMPTS: Limit = Limit::per_minute(10);

#[laravel::input]
#[validate(anyone)]
pub struct PasskeySignIn {
    #[validate(required)]
    credential: String,
    #[serde(default)]
    remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct CurrentPassword {
    #[validate(required.message("Enter your password."))]
    password: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewPasskey {
    #[validate(max_length(255).message("Use :max characters or fewer."))]
    name: Option<String>,
    #[validate(required)]
    credential: String,
}

async fn failed() -> String {
    localization::t(FAILED).await
}

async fn ensure_current_password(user: &User, password: &str) -> laravel::Result<()> {
    if !hash::check(password, user.password.as_str()).await {
        invalid!(password => localization::t(PASSWORD_INCORRECT).await);
    }

    Ok(())
}

async fn current_user(auth: &Auth<User>) -> laravel::Result<User> {
    auth.user()
        .await?
        .ok_or_else(|| laravel::Error::msg("The passkey routes need a signed-in user."))
}

pub async fn sign_in_options(session: Session) -> laravel::Result<Json<Value>> {
    Ok(Json(passkeys::sign_in_options(&session).await?))
}

pub async fn sign_in(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<PasskeySignIn>,
) -> laravel::Result<Redirect> {
    let key = format!("passkey:{}", form.request().ip_network());

    ensure_field_not_limited(&key, SIGN_IN_ATTEMPTS, "credential").await?;

    let Some(user) = passkeys::verify(&session, &form.credential).await? else {
        rate_limit::hit(&key, SIGN_IN_ATTEMPTS).await?;
        invalid!(credential => failed().await);
    };

    if !user.active {
        rate_limit::hit(&key, SIGN_IN_ATTEMPTS).await?;
        invalid!(credential => localization::t(auth::FAILED).await);
    }

    rate_limit::clear(&key).await?;
    auth.login(&user).remember(form.remember).await?;
    session.put(PASSKEY_SESSION_KEY, true);
    entry(ActivityEvent::SignedIn).by(Some(user.id)).record().await;

    signed_in_redirect(&user, &session).await
}

pub async fn registration_options(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<CurrentPassword>,
) -> laravel::Result<Json<Value>> {
    let user = current_user(&auth).await?;

    ensure_current_password(&user, &form.password).await?;

    Ok(Json(passkeys::registration_options(&user, &session).await?))
}

pub async fn store(auth: Auth<User>, session: Session, form: ValidRequest<NewPasskey>) -> laravel::Result<Redirect> {
    let user = current_user(&auth).await?;
    let name = form.name.as_deref().unwrap_or_default();

    let Some(passkey) = passkeys::register(&user, &session, name, &form.credential).await? else {
        invalid!(credential => failed().await);
    };

    entry(ActivityEvent::PasskeyAdded).label(&passkey.name).record().await;

    Ok(Redirect::back().with("status", localization::t("Passkey added.").await))
}

pub async fn destroy(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<CurrentPassword>,
) -> laravel::Result<Response> {
    let user = current_user(&auth).await?;

    ensure_current_password(&user, &form.password).await?;

    let Some(passkey) = passkeys::remove(&user, id).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    entry(ActivityEvent::PasskeyRemoved).label(&passkey.name).record().await;

    Ok(Redirect::back()
        .with("status", localization::t("Passkey removed.").await)
        .into_response())
}
