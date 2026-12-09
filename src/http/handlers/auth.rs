use std::collections::BTreeMap;

use laravel::auth::{Auth, Passwords};
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::{admin, site};
use crate::localization;
use crate::models::User;
use crate::models::behaviours::normalize_layout;
use crate::services::quotes;
use crate::services::site_settings::SiteSettings;
use crate::services::site_view;

pub const FAILED: &str = "These credentials do not match our records.";
pub const THROTTLED: &str = "Too many attempts. Please try again in :seconds seconds.";
pub const RESET_LINK_SENT: &str = "A reset link will be sent if the account exists.";
pub const RESET_LINK_INVALID: &str = "This link has expired or is no longer valid. Request a new one.";

const LOGIN_ATTEMPTS: Limit = Limit::per_minute(5);

fn reset_attempts() -> Limit {
    Limit::per(5, 5.minutes())
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

fn throttle_key(action: &str, email: &str, request: &Request) -> String {
    format!("{action}:{}|{}", email.to_lowercase(), request.ip())
}

async fn ensure_not_limited(key: &str, limit: Limit) -> laravel::Result<()> {
    if let Err(limited) = rate_limit::check(key, limit).await? {
        let seconds = limited.retry_after().as_secs().max(1).to_string();
        let message = localization::t(THROTTLED).await.replace(":seconds", &seconds);

        invalid!(email => message);
    }

    Ok(())
}

async fn auth_page(
    auth: &Auth<User>,
    request: &Request,
    template: &str,
    title: &str,
    mut data: BTreeMap<&'static str, serde_json::Value>,
) -> laravel::Result<Response> {
    let settings = SiteSettings::current().await?;
    let current = site::current_request(auth, request).await?;
    let mut site = site_view::build(normalize_layout(&serde_json::Value::Null), &BTreeMap::new(), &current).await?;
    site.header = None;
    site.footer = None;
    site.left_sidebars.clear();
    site.right_sidebars.clear();
    let (quote, author) = quotes::pick();

    data.insert("allows_registration", settings.allows_registration().into());

    Ok(view(
        template,
        data! {
            site => site,
            title => localization::t(title).await,
            layout => settings.auth_layout(),
            auth_image => settings.auth_image_url("default").map(|image| image.url()),
            auth_image_side => settings.auth_image_side(),
            quote => quote,
            quote_author => author,
            page => data,
        },
    )
    .into_response())
}

#[laravel::auth::page(login)]
pub async fn show_login(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    auth_page(&auth, &request, "auth.login", "Log In", BTreeMap::new()).await
}

pub async fn login(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let key = throttle_key("login", &login.email, login.request());

    ensure_not_limited(&key, LOGIN_ATTEMPTS).await?;

    let user = auth
        .validate(&login.email, &login.password)
        .await?
        .filter(|user| user.active);

    let Some(user) = user else {
        rate_limit::hit(&key, LOGIN_ATTEMPTS).await?;

        invalid!(email => localization::t(FAILED).await);
    };

    rate_limit::clear(&key).await?;
    auth.login(&user).remember(login.remember).await?;

    if user.can_access_admin().await? {
        return Ok(Redirect::intended(admin::show, ()));
    }

    Ok(Redirect::intended(site::home, ()))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    let returns_to_login = match auth.user().await? {
        Some(user) => user.can_access_admin().await?,
        None => false,
    };

    auth.logout().await?;

    Ok(Redirect::to(if returns_to_login { "/login" } else { "/" }))
}

pub async fn show_forgot_password(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    auth_page(
        &auth,
        &request,
        "auth.forgot-password",
        "Forgot password",
        BTreeMap::new(),
    )
    .await
}

pub async fn send_reset_link(
    passwords: Passwords<User>,
    form: ValidRequest<ForgotPassword>,
) -> laravel::Result<Redirect> {
    let key = throttle_key("forgot", &form.email, form.request());

    ensure_not_limited(&key, reset_attempts()).await?;
    rate_limit::hit(&key, reset_attempts()).await?;

    if let Err(error) = passwords.send_reset_link(&form.email).await {
        tracing::error!(%error, "unable to send a password reset link");
    }

    Ok(Redirect::back().with("status", localization::t(RESET_LINK_SENT).await))
}

#[laravel::auth::page(reset_password)]
pub async fn show_reset_password(
    auth: Auth<User>,
    Params(token): Params<String>,
    Query(ResetLink { email }): Query<ResetLink>,
    request: Request,
) -> laravel::Result<Response> {
    let data = BTreeMap::from([("token", token.into()), ("email", email.into())]);

    auth_page(&auth, &request, "auth.reset-password", "Reset Password", data).await
}

pub async fn reset_password(
    passwords: Passwords<User>,
    form: ValidRequest<ResetPassword>,
) -> laravel::Result<Redirect> {
    let key = throttle_key("reset", &form.email, form.request());

    ensure_not_limited(&key, reset_attempts()).await?;
    rate_limit::hit(&key, reset_attempts()).await?;

    if passwords.validate(&form.email, &form.token).await?.is_none() {
        invalid!(email => localization::t(RESET_LINK_INVALID).await);
    }

    passwords.reset(&form.email, &form.token, &form.password).await?;
    rate_limit::clear(&key).await?;

    Ok(Redirect::to("/login"))
}
