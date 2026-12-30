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
use crate::models::behaviours::normalize_layout;
use crate::models::{Booking, BookingStatus, User};
use crate::services::account_emails;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::bookings::{self, BookingSettings, site_url};
use crate::services::site_forms::DomainEnding;
use crate::services::site_settings::SiteSettings;
use crate::services::site_view;
use crate::services::{impersonation, passkeys, stripe, subscriptions, two_factor};

pub const PATH: &str = "/account";
pub const NOT_WHILE_IMPERSONATING: &str = "This is not available while you view the site as someone else.";
pub const DETAILS_SAVED: &str = "Your details have been saved.";
pub const PASSWORD_UPDATED: &str = "Your password has been updated.";
pub const VERIFICATION_SENT: &str = "A new verification link has been sent to your email address.";
pub const ALREADY_VERIFIED: &str = "Your email address is already verified.";
pub const TWO_FACTOR_ON: &str = "Two-factor authentication is now on.";
pub const TWO_FACTOR_OFF: &str = "Two-factor authentication is now off.";
pub const CODES_REGENERATED: &str = "New recovery codes generated.";
pub const PASSWORD_INCORRECT: &str = "The password is incorrect.";
pub const CODE_INVALID: &str = "The provided two factor authentication code was invalid.";
pub const SHOW_CODES: &str = "account.show_recovery_codes";
const CODES_REVEALED_AT: &str = "account.recovery_codes_revealed_at";
const CODES_REVEAL_SECONDS: i64 = 15 * 60;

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

#[laravel::query]
pub struct AccountQuery {
    subscription_session: Option<String>,
}

async fn upcoming_bookings(user: &User) -> laravel::Result<Vec<Value>> {
    let locale = localization::current_locale();
    let mut rows = Vec::new();
    for booking in Booking::query()
        .filter(Booking::user_id.eq(Some(user.id)))
        .filter(Booking::status.eq(BookingStatus::Confirmed))
        .filter(Booking::ends_at.ge(laravel::now().timestamp()))
        .order_by(Booking::starts_at.asc())
        .get()
        .await?
    {
        rows.push(json!({
            "service": booking.service_name,
            "when": bookings::format_time(booking.starts_at, &booking.timezone, &locale).await,
            "url": bookings::manage_url(&booking, &[]).await,
        }));
    }

    Ok(rows)
}

pub async fn show(
    auth: Auth<User>,
    session: Session,
    Query(query): Query<AccountQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let user = signed_in(&auth).await?;
    let just_subscribed = query.subscription_session.as_deref().is_some_and(|id| !id.is_empty());
    if let Some(session_id) = query.subscription_session.as_deref().filter(|id| !id.is_empty())
        && let Err(error) = subscriptions::sync_from_checkout(&user, session_id).await
        && !stripe::is_stripe_error(&error)
    {
        return Err(error);
    }
    let current = site::current_request(&auth, &request).await?;
    let site = site_view::build(normalize_layout(&Value::Null), &BTreeMap::new(), &current).await?;
    let awaiting = user.two_factor_secret.is_some() && !user.has_enabled_two_factor();
    let show_codes = session.get::<bool>(SHOW_CODES).unwrap_or_default() && user.two_factor_secret.is_some();
    let timezone = BookingSettings(&SiteSettings::current().await?).timezone();
    let locale = localization::current_locale();
    let mut keys = Vec::new();

    for passkey in passkeys::of(&user).await? {
        let used = match passkey.last_used_at {
            Some(at) => Some(bookings::format_date(at, &timezone, &locale).await),
            None => None,
        };
        keys.push(json!({
            "id": passkey.id,
            "name": passkey.name,
            "added": bookings::format_date(passkey.created_at, &timezone, &locale).await,
            "used": used,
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
            bookings => upcoming_bookings(&user).await?,
            subscriptions => subscriptions::account_rows(&user).await?,
            just_subscribed => just_subscribed,
        },
    )
    .into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Details {
    #[validate(required.message("Enter your name."), max_length(255).message("Use :max characters or fewer."))]
    name: String,
    #[validate(required.message("Enter your email address."), email.message("Enter a valid email address, such as name@example.com."), DomainEnding.message("Enter a valid email address, such as name@example.com."), max_length(255).message("Use :max characters or fewer."))]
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
        invalid!(email => localization::t("This email address is already in use.").await);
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
    #[validate(required.message("Enter your current password."))]
    current_password: String,
    #[validate(required.message("Enter a new password."), password.message("Use at least :min characters."), confirmed.message("The passwords don’t match."))]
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
        return Ok(saved(ALREADY_VERIFIED).await);
    }

    account_emails::send_confirmation(&verification, &user).await?;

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
    #[validate(required.message("Enter the code."))]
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
    #[validate(required.message("Enter your password."))]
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
    session.put(CODES_REVEALED_AT, laravel::now().timestamp().as_second());

    Ok(Redirect::back().with(SHOW_CODES, true))
}

pub async fn regenerate_recovery_codes(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let mut user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal);
    }
    let revealed = session
        .get::<i64>(CODES_REVEALED_AT)
        .is_some_and(|at| laravel::now().timestamp().as_second() - at < CODES_REVEAL_SECONDS);
    if !user.has_enabled_two_factor() || !revealed {
        return Ok(Redirect::back());
    }

    two_factor::regenerate_recovery_codes(&mut user).await?;

    Ok(saved(CODES_REGENERATED).await.with(SHOW_CODES, true))
}

pub async fn manage_billing(auth: Auth<User>, session: Session) -> laravel::Result<Response> {
    let user = signed_in(&auth).await?;
    if let Some(refusal) = refused(&session).await {
        return Ok(refusal.into_response());
    }

    match subscriptions::billing_portal_url(&user, &localization::url(&format!("{}{PATH}", site_url())).await).await {
        Ok(url) => Ok(Redirect::to(url).into_response()),
        Err(error) if stripe::is_stripe_error(&error) => {
            laravel::report(error);
            invalid!("billing" => localization::t("Billing cannot be managed right now. Please try again later.").await);
        }
        Err(error) => Err(error),
    }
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
    if let Err(error) = subscriptions::cancel_running(&user).await {
        if !stripe::is_stripe_error(&error) {
            return Err(error);
        }
        laravel::report(error);
        invalid!("password" => localization::t("Your subscription could not be cancelled, so your account was kept. Please try again later.").await);
    }

    entry(ActivityEvent::UserDeleted).user_subject(&user).record().await;
    auth.logout().await?;
    User::query().filter(User::id.eq(user.id)).delete().await?;

    Ok(inertia::location(SiteSettings::current().await?.home_url().await?)?.into_response())
}
