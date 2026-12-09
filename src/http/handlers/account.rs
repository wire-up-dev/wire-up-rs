use std::collections::BTreeMap;

use laravel::auth::{Auth, EmailVerification, MustVerifyEmail};
use laravel::hash::{self, Password};
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::site;
use crate::localization;
use crate::models::User;
use crate::models::behaviours::normalize_layout;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::site_view;
use crate::services::{impersonation, passkeys, two_factor};

pub const PATH: &str = "/account";
pub const NOT_WHILE_IMPERSONATING: &str = "This is not available while you view the site as someone else.";
pub const DETAILS_SAVED: &str = "Your details have been saved.";
pub const PASSWORD_UPDATED: &str = "Your password has been updated.";
pub const VERIFICATION_SENT: &str = "A new verification link has been sent to your email address.";
pub const TWO_FACTOR_ON: &str = "Two-factor authentication is now on.";
pub const TWO_FACTOR_OFF: &str = "Two-factor authentication is now off.";
pub const CODES_REGENERATED: &str = "New recovery codes generated.";
pub const PASSWORD_INCORRECT: &str = "The password is incorrect.";
pub const CODE_INVALID: &str = "The provided two factor authentication code was invalid.";
pub const SHOW_CODES: &str = "account.show_recovery_codes";

pub async fn signed_in(auth: &Auth<User>) -> laravel::Result<User> {
    auth.user().await?.ok_or_else(|| laravel::abort(401))
}

pub async fn refused(session: &Session) -> Option<Redirect> {
    if impersonation::active(session) {
        return Some(Redirect::back().with("warning", localization::t(NOT_WHILE_IMPERSONATING).await));
    }

    None
}

async fn saved(message: &str) -> Redirect {
    Redirect::back().with("status", localization::t(message).await)
}

pub async fn check_password(user: &User, field: &str, password: &str) -> laravel::Result<()> {
    if !hash::check(password, user.password.as_str()).await {
        invalid!(field.to_owned() => localization::t(PASSWORD_INCORRECT).await);
    }

    Ok(())
}

pub async fn show(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Response> {
    let user = signed_in(&auth).await?;
    let current = site::current_request(&auth, &request).await?;
    let site = site_view::build(normalize_layout(&Value::Null), &BTreeMap::new(), &current).await?;
    let awaiting = user.two_factor_secret.is_some() && !user.has_enabled_two_factor();
    let show_codes = session.get::<bool>(SHOW_CODES).unwrap_or_default() && user.two_factor_secret.is_some();
    let mut keys = Vec::new();

    for passkey in passkeys::of(&user).await? {
        keys.push(json!({
            "id": passkey.id,
            "name": passkey.name,
            "added": passkey.created_at.strftime("%B %-d, %Y").to_string(),
            "used": passkey.last_used_at.map(|at| at.strftime("%B %-d, %Y").to_string()),
        }));
    }

    Ok(view(
        "site.account",
        data! {
            site => site,
            title => localization::t("My account").await,
            description => localization::t("Manage your account details and password.").await,
            user => json!({
                "name": user.name,
                "email": user.email,
                "verified": user.has_verified_email(),
            }),
            two_factor => json!({
                "confirmed": user.has_enabled_two_factor(),
                "awaiting": awaiting,
                "qr_code": if awaiting { two_factor::qr_code_svg(&user)? } else { None },
                "setup_key": if awaiting { two_factor::secret(&user)? } else { None },
                "recovery_codes": if show_codes { two_factor::recovery_codes(&user)? } else { Vec::new() },
            }),
            passkeys => keys,
        },
    )
    .into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Details {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, email, max_length(255))]
    email: String,
}

pub async fn update_details(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<Details>,
) -> laravel::Result<Redirect> {
    let mut user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal);
    }

    let email = form.email.trim().to_lowercase();
    if User::query()
        .filter(User::email.eq(email.clone()) & User::id.ne(user.id))
        .exists()
        .await?
    {
        invalid!(email => localization::t("The email address has already been taken.").await);
    }

    let email_changed = user.email != email;
    update!(user {
        name: form.name.trim().to_owned(),
        email: email
    })
    .await?;
    if email_changed {
        update!(user {
            email_verified_at: None::<laravel::time::Timestamp>
        })
        .await?;
    }

    Ok(saved(DETAILS_SAVED).await)
}

#[laravel::input]
#[validate(anyone)]
pub struct NewPassword {
    #[validate(required)]
    current_password: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn update_password(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<NewPassword>,
) -> laravel::Result<Redirect> {
    let mut user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal);
    }

    check_password(&user, "current_password", &form.current_password).await?;
    let hash = hash::make(&form.password).await?;
    update!(user { password: hash }).await?;

    Ok(saved(PASSWORD_UPDATED).await)
}

pub async fn send_verification(auth: Auth<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    let user = signed_in(&auth).await?;

    if user.has_verified_email() {
        return Ok(Redirect::back());
    }

    verification.send_link(&user).await?;

    Ok(saved(VERIFICATION_SENT).await)
}

pub async fn enable_two_factor(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let mut user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal);
    }

    two_factor::enable(&mut user, true).await?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(anyone)]
pub struct TwoFactorCode {
    #[validate(required)]
    code: String,
}

pub async fn confirm_two_factor(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<TwoFactorCode>,
) -> laravel::Result<Redirect> {
    let mut user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal);
    }

    if !two_factor::confirm(&mut user, form.code.trim()).await? {
        invalid!(code => localization::t(CODE_INVALID).await);
    }

    Ok(saved(TWO_FACTOR_ON).await.with(SHOW_CODES, true))
}

pub async fn cancel_two_factor(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let mut user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal);
    }

    if !user.has_enabled_two_factor() {
        two_factor::disable(&mut user).await?;
    }

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(anyone)]
pub struct ConfirmPassword {
    #[validate(required)]
    password: String,
}

pub async fn disable_two_factor(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    let mut user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal);
    }

    check_password(&user, "password", &form.password).await?;
    two_factor::disable(&mut user).await?;

    Ok(saved(TWO_FACTOR_OFF).await)
}

pub async fn show_recovery_codes(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    let user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal);
    }

    check_password(&user, "password", &form.password).await?;

    Ok(Redirect::back().with(SHOW_CODES, true))
}

pub async fn regenerate_recovery_codes(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let mut user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal);
    }
    if !user.has_enabled_two_factor() {
        return Ok(Redirect::back());
    }

    two_factor::regenerate_recovery_codes(&mut user).await?;

    Ok(saved(CODES_REGENERATED).await.with(SHOW_CODES, true))
}

pub async fn destroy(
    auth: Auth<User>,
    session: Session,
    form: ValidRequest<ConfirmPassword>,
) -> laravel::Result<Response> {
    let user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal.into_response());
    }

    check_password(&user, "password", &form.password).await?;

    entry(ActivityEvent::UserDeleted).user_subject(&user).record().await;
    auth.logout().await?;
    User::query().filter(User::id.eq(user.id)).delete().await?;

    Ok(inertia::location("/")?.into_response())
}
