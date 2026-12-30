use std::collections::BTreeMap;

use laravel::auth::{Auth, EmailVerification, Passwords};
use laravel::hash::Password;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::{dashboard, forms, site};
use crate::localization::{self, phrase};
use crate::models::behaviours::normalize_layout;
use crate::models::{Role, User};
use crate::services::account_emails;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::role_presets::MEMBER;
use crate::services::site_forms::DomainEnding;
use crate::services::site_settings::SiteSettings;
use crate::services::site_view;
use crate::services::{impersonation, invitations, quotes, turnstile, two_factor};

pub const FAILED: &str = "These credentials do not match our records.";
pub const THROTTLED: &str = "Too many attempts. Please try again in :seconds seconds.";
pub const RESET_LINK_SENT: &str = "A reset link will be sent if the account exists.";
pub const RESET_LINK_INVALID: &str = "This link has expired or is no longer valid. Request a new one.";
pub const TWO_FACTOR_CODE_INVALID: &str = "That code is not correct. Check your authenticator app and try again.";
pub const RECOVERY_CODE_INVALID: &str = "That recovery code is not valid.";
pub const INVITATION_EXPIRED: &str = "This invitation has expired. Ask the person who invited you to send a new one.";

const CHALLENGED_USER: &str = "login.id";
const CHALLENGE_REMEMBER: &str = "login.remember";

const LOGIN_ATTEMPTS: Limit = Limit::per_minute(5);

fn reset_attempts() -> Limit {
    Limit::per(5, 5.minutes())
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required.message("Enter your email address."), email.message("Enter a valid email address, such as name@example.com."))]
    email: String,
    #[validate(required.message("Enter your password."))]
    password: Password,
    #[serde(default)]
    remember: bool,
    #[serde(rename = "cf-turnstile-response", default)]
    turnstile: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required.message("Enter your name."), max_length(255).message("Use :max characters or fewer."))]
    name: String,
    #[transform(lowercase)]
    #[validate(required.message("Enter your email address."), email.message("Enter a valid email address, such as name@example.com."), DomainEnding.message("Enter a valid email address, such as name@example.com."), max_length(255).message("Use :max characters or fewer."), unique(User::email).message("This email address is already in use."))]
    email: String,
    #[validate(required.message("Enter a password."), password.message("Use at least :min characters."), confirmed.message("The passwords don’t match."))]
    password: Password,
    #[serde(rename = "cf-turnstile-response", default)]
    turnstile: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required.message("Enter your email address."), email.message("Enter a valid email address, such as name@example.com."))]
    email: String,
    #[serde(rename = "cf-turnstile-response", default)]
    turnstile: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required.message("Enter your email address."), email.message("Enter a valid email address, such as name@example.com."))]
    email: String,
    #[validate(required.message("Enter a new password."), password.message("Use at least :min characters."), confirmed.message("The passwords don’t match."))]
    password: Password,
}

#[laravel::input]
#[validate(anyone)]
pub struct TwoFactorChallenge {
    #[serde(default)]
    code: String,
    #[serde(default)]
    recovery_code: String,
}

#[laravel::query]
pub struct ChallengeMode {
    #[default]
    mode: String,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

fn throttle_key(action: &str, email: &str, request: &Request) -> String {
    format!("{action}:{}|{}", email.to_lowercase(), request.ip_network())
}

async fn ensure_not_limited(key: &str, limit: Limit) -> laravel::Result<()> {
    ensure_field_not_limited(key, limit, "email").await
}

async fn ensure_human(token: &str, request: &Request) -> laravel::Result<()> {
    let settings = SiteSettings::current().await?;

    if !turnstile::verify(&settings, token, &request.ip().to_string()).await {
        invalid!("turnstile" => localization::t(forms::NOT_HUMAN).await);
    }

    Ok(())
}

pub(crate) async fn ensure_field_not_limited(key: &str, limit: Limit, field: &str) -> laravel::Result<()> {
    if let Err(limited) = rate_limit::check(key, limit).await? {
        let seconds = limited.retry_after().as_secs().max(1).to_string();
        let message = localization::t(THROTTLED).await.replace(":seconds", &seconds);

        invalid!(field.to_owned() => message);
    }

    Ok(())
}

async fn intended_or_home(session: &Session) -> laravel::Result<Redirect> {
    let url = match session.pull::<String>("url.intended") {
        Some(url) => url,
        None => SiteSettings::current().await?.home_url().await?,
    };

    Ok(Redirect::to(url))
}

pub(crate) async fn signed_in_redirect(user: &User, session: &Session) -> laravel::Result<Redirect> {
    if user.can_access_admin().await? {
        return Ok(Redirect::intended(dashboard::show, ()));
    }

    intended_or_home(session).await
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
    site.theme.custom_css.clear();
    let (quote, author) = quotes::pick();

    data.insert("allows_registration", settings.allows_registration().into());
    data.insert(
        "turnstile",
        turnstile::enabled(&settings)
            .then(|| turnstile::site_key(&settings))
            .into(),
    );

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
    auth_page(&auth, &request, "auth.login", phrase("Log In"), BTreeMap::new()).await
}

pub async fn preview_login(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let data = BTreeMap::from([("preview", true.into())]);

    auth_page(&auth, &request, "auth.login", phrase("Log In"), data).await
}

pub async fn login(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let key = throttle_key("login", &login.email, login.request());

    ensure_not_limited(&key, LOGIN_ATTEMPTS).await?;
    ensure_human(&login.turnstile, login.request()).await?;

    let user = auth
        .validate(&login.email, &login.password)
        .await?
        .filter(|user| user.active);

    let Some(user) = user else {
        rate_limit::hit(&key, LOGIN_ATTEMPTS).await?;

        let known = User::query()
            .filter(User::email.eq(login.email.clone()))
            .first()
            .await?;
        entry(ActivityEvent::SignInFailed)
            .label(&login.email)
            .by(known.map(|user| user.id))
            .record()
            .await;

        if rate_limit::check(&key, LOGIN_ATTEMPTS).await?.is_err() {
            entry(ActivityEvent::LockedOut).label(&login.email).record().await;
        }

        invalid!(email => localization::t(FAILED).await);
    };

    rate_limit::clear(&key).await?;

    if user.has_enabled_two_factor() {
        let session = login.request().session()?;
        session.put(CHALLENGED_USER, user.id);
        session.put(CHALLENGE_REMEMBER, login.remember);

        return Ok(Redirect::to(localization::url("/two-factor-challenge").await));
    }

    auth.login(&user).remember(login.remember).await?;
    entry(ActivityEvent::SignedIn).by(Some(user.id)).record().await;

    signed_in_redirect(&user, login.request().session()?).await
}

pub async fn logout(auth: Auth<User>, session: Session) -> laravel::Result<Response> {
    let user = auth.user().await?.ok_or_else(|| laravel::abort(401))?;

    if impersonation::active(&session) {
        return Ok(inertia::location(impersonation::stop(&auth, &session, &user).await?)?.into_response());
    }

    entry(ActivityEvent::SignedOut).by(Some(user.id)).record().await;
    let returns_to_login = user.can_access_admin().await?;

    auth.logout().await?;

    let url = if returns_to_login {
        localization::url("/login").await
    } else {
        SiteSettings::current().await?.home_url().await?
    };

    Ok(inertia::location(url)?.into_response())
}

pub async fn show_forgot_password(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    auth_page(
        &auth,
        &request,
        "auth.forgot-password",
        "Forgot password",
        BTreeMap::from([(
            "can_send_email",
            SiteSettings::current().await?.mail_configured().into(),
        )]),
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
    ensure_human(&form.turnstile, form.request()).await?;

    if !SiteSettings::current().await?.mail_configured() {
        return Ok(Redirect::back());
    }

    if let Err(error) = account_emails::send_reset_link(&passwords, &form.email).await {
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

    auth_page(&auth, &request, "auth.reset-password", phrase("Reset Password"), data).await
}

pub async fn reset_password(
    passwords: Passwords<User>,
    form: ValidRequest<ResetPassword>,
) -> laravel::Result<Redirect> {
    let key = throttle_key("reset", &form.email, form.request());

    ensure_not_limited(&key, reset_attempts()).await?;
    rate_limit::hit(&key, reset_attempts()).await?;

    let pending_invitee = invitations::is_pending_invitee(&form.email).await?;

    if pending_invitee
        && invitations::accept(&form.email, &form.token, &form.password)
            .await?
            .is_some()
    {
        rate_limit::clear(&key).await?;

        return Ok(Redirect::to("/login"));
    }

    if passwords.validate(&form.email, &form.token).await?.is_none() {
        let message = if pending_invitee {
            INVITATION_EXPIRED
        } else {
            RESET_LINK_INVALID
        };

        invalid!(email => localization::t(message).await);
    }

    passwords.reset(&form.email, &form.token, &form.password).await?;
    rate_limit::clear(&key).await?;

    Ok(Redirect::to("/login"))
}

pub async fn show_register(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    if !SiteSettings::current().await?.allows_registration() {
        return Ok(Redirect::to("/login").into_response());
    }

    auth_page(&auth, &request, "auth.register", phrase("Register"), BTreeMap::new()).await
}

#[laravel::http::middleware]
pub async fn throttle_sign_ups(request: Request, next: laravel::http::Next) -> laravel::Result<Response> {
    let key = format!("register:{}", request.ip_network());

    ensure_not_limited(&key, reset_attempts()).await?;
    rate_limit::hit(&key, reset_attempts()).await?;

    Ok(next.run(request).await)
}

pub async fn register(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    form: ValidRequest<Register>,
) -> laravel::Result<Redirect> {
    let settings = SiteSettings::current().await?;

    if !settings.allows_registration() {
        return Err(laravel::abort(403));
    }
    ensure_human(&form.turnstile, form.request()).await?;

    let member_role = Role::query().filter(Role::key.eq(MEMBER)).first().await?;
    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
        role_id: member_role.map(|role| role.id),
        active: true,
    })
    .await?;

    auth.login(&user).await?;
    entry(ActivityEvent::SignedIn).by(Some(user.id)).record().await;

    if settings.mail_configured() {
        account_emails::send_confirmation(&verification, &user).await?;
    }

    intended_or_home(form.request().session()?).await
}

#[laravel::auth::page(verify_email)]
pub async fn verify_email(verification: EmailVerification<User>, session: Session) -> laravel::Result<Redirect> {
    let user = verification.verify().await?;
    let fallback = if user.can_access_admin().await? {
        "/admin?verified=1".to_owned()
    } else {
        format!("{}?verified=1", SiteSettings::current().await?.home_url().await?)
    };
    let intended = session.pull::<String>("url.intended");

    Ok(Redirect::to(intended.unwrap_or(fallback)))
}

async fn challenged_user(session: &Session) -> laravel::Result<Option<User>> {
    let Some(id) = session.get::<i64>(CHALLENGED_USER) else {
        return Ok(None);
    };

    Ok(User::find(id).await?.filter(User::has_enabled_two_factor))
}

pub async fn show_two_factor_challenge(
    auth: Auth<User>,
    session: Session,
    Query(ChallengeMode { mode }): Query<ChallengeMode>,
    request: Request,
) -> laravel::Result<Response> {
    if challenged_user(&session).await?.is_none() {
        return Ok(Redirect::to("/login").into_response());
    }

    let data = BTreeMap::from([("recovery", (mode == "recovery").into())]);

    auth_page(
        &auth,
        &request,
        "auth.two-factor-challenge",
        "Two-factor authentication",
        data,
    )
    .await
}

pub async fn two_factor_challenge(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<TwoFactorChallenge>,
) -> laravel::Result<Redirect> {
    let Some(mut user) = challenged_user(&session).await? else {
        return Ok(Redirect::to("/login"));
    };
    let key = format!("two-factor:{}", user.id);

    ensure_field_not_limited(&key, LOGIN_ATTEMPTS, "code").await?;

    if !two_factor::verify(&mut user, &form.code, &form.recovery_code).await? {
        rate_limit::hit(&key, LOGIN_ATTEMPTS).await?;
        entry(ActivityEvent::TwoFactorFailed).by(Some(user.id)).record().await;

        if form.recovery_code.is_empty() {
            invalid!(code => localization::t(TWO_FACTOR_CODE_INVALID).await);
        }

        invalid!(recovery_code => localization::t(RECOVERY_CODE_INVALID).await);
    }

    rate_limit::clear(&key).await?;
    let remember = session.pull::<bool>(CHALLENGE_REMEMBER).unwrap_or(false);
    session.forget(CHALLENGED_USER);
    auth.login(&user).remember(remember).await?;
    entry(ActivityEvent::SignedIn).by(Some(user.id)).record().await;

    signed_in_redirect(&user, &session).await
}

pub async fn stop_impersonating(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    match auth.user().await? {
        Some(member) if impersonation::active(&session) => {
            Ok(Redirect::to(impersonation::stop(&auth, &session, &member).await?))
        }
        _ => Ok(Redirect::to(localization::url("/account").await)),
    }
}
