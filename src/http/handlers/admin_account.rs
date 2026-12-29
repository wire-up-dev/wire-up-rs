use laravel::auth::{Auth, MustVerifyEmail};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::account::{SHOW_CODES, signed_in};
use crate::http::handlers::users::{photo_url, toast};
use crate::http::middleware::two_factor_satisfied;
use crate::localization;
use crate::models::{APPEARANCES, User};
use crate::services::access_tokens::{self, EXPIRY_DAYS, TokenAccess};
use crate::services::impersonation;
use crate::services::site_bundle::MEDIA_DISK;
use crate::services::site_forms::DomainEnding;
use crate::services::site_settings::SiteSettings;
use crate::services::{passkeys, two_factor};

pub const PROFILE_SAVED: &str = "Your changes have been saved.";

pub async fn profile(auth: Auth<User>) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;

    Ok(inertia::render(
        "Account/Profile",
        props! {
            user => json!({
                "name": user.name,
                "email": user.email,
                "verified": user.has_verified_email(),
                "photo_url": photo_url(&user).await?,
            }),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Profile {
    #[validate(required.message("Enter your name."), max_length(255).message("Use :max characters or fewer."))]
    name: String,
    #[validate(required.message("Enter your email address."), email.message("Enter a valid email address, such as name@example.com."), DomainEnding.message("Enter a valid email address, such as name@example.com."), max_length(255).message("Use :max characters or fewer."), unique(User::email, ignore = user).message("This email address is already in use."), label = "email address")]
    email: String,
    #[validate(image.message("Choose an image file."), max_kilobytes(10240).message("Choose an image of 10 MB or less."))]
    photo: Option<UploadedFile>,
    #[serde(default)]
    remove_photo: bool,
}

pub async fn update_profile(auth: Auth<User>, form: ValidRequest<Profile>) -> laravel::Result<Redirect> {
    let mut user = signed_in(&auth).await?;
    let email = form.email.trim().to_lowercase();

    if User::query()
        .filter(User::email.eq(email.clone()) & User::id.ne(user.id))
        .exists()
        .await?
    {
        invalid!(email => localization::t("This email address is already in use.").await);
    }

    if (form.photo.is_some() || form.remove_photo)
        && let Some(photo) = user.photo.clone()
    {
        storage::disk(MEDIA_DISK)?.delete(&photo).await?;
        update!(user { photo: None::<String> }).await?;
    }
    if let Some(photo) = &form.photo {
        let name = format!(
            "{}_{}.{}",
            user.id,
            laravel::str::random(16),
            photo.extension().unwrap_or("jpg")
        );
        let path = photo.store_as("users", name).disk(MEDIA_DISK).await?;
        update!(user { photo: Some(path) }).await?;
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

    Ok(Redirect::back().with("toast", toast(localization::t(PROFILE_SAVED).await, "success", None)))
}

pub async fn password() -> Page {
    inertia::render("Account/Password", props! {})
}

pub async fn security(auth: Auth<User>, session: Session) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;
    let awaiting = user.two_factor_secret.is_some() && !user.has_enabled_two_factor();
    let show_codes = session.get::<bool>(SHOW_CODES).unwrap_or_default() && user.two_factor_secret.is_some();
    let mut keys = Vec::new();

    for passkey in passkeys::of(&user).await? {
        keys.push(json!({
            "id": passkey.id,
            "name": passkey.name,
            "created_at": passkey.created_at,
            "last_used_at": passkey.last_used_at,
        }));
    }

    let tokens = if SiteSettings::current().await?.remote_mcp_enabled() && user.may("mcp.use").await? {
        let mut access = Vec::new();
        for level in TokenAccess::ALL {
            access.push(json!({
                "value": level.as_str(),
                "label": localization::t(level.label()).await,
                "description": localization::t(level.description()).await,
            }));
        }
        let mut list = Vec::new();
        for token in access_tokens::of(&user).await? {
            list.push(json!({
                "id": token.id,
                "name": token.name,
                "access": token.level().as_str(),
                "access_label": localization::t(token.level().label()).await,
                "expired": token.is_expired(),
                "expires_at": token.expires_at,
                "last_used_at": token.last_used_at,
            }));
        }

        Some(json!({
            "list": list,
            "access": access,
            "days": EXPIRY_DAYS,
            "impersonating": impersonation::active(&session),
        }))
    } else {
        None
    };

    Ok(inertia::render(
        "Account/Security",
        props! {
            two_factor_missing => !two_factor_satisfied(&user, &session).await?,
            two_factor => json!({
                "confirmed": user.has_enabled_two_factor(),
                "awaiting": awaiting,
                "qr_code": if awaiting { two_factor::qr_code_svg(&user)? } else { None },
                "setup_key": if awaiting { two_factor::secret(&user)? } else { None },
                "recovery_codes": if show_codes { two_factor::recovery_codes(&user)? } else { Vec::new() },
            }),
            passkeys => keys,
            tokens => tokens,
        },
    ))
}

pub async fn show_appearance(auth: Auth<User>) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;

    Ok(inertia::render(
        "Account/Appearance",
        props! { appearance => user.appearance() },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct Appearance {
    #[validate(required)]
    appearance: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct Shortcuts {
    #[validate(required)]
    single_key_shortcuts: bool,
}

async fn remember(mut user: User, key: &str, value: Value) -> laravel::Result<Redirect> {
    let mut metadata = match user.metadata.clone() {
        Some(Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    metadata.insert(key.to_owned(), value);
    update!(user {
        metadata: Some(Value::Object(metadata))
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn update_shortcuts(auth: Auth<User>, form: ValidRequest<Shortcuts>) -> laravel::Result<Redirect> {
    let user = signed_in(&auth).await?;

    remember(user, "single_key_shortcuts", Value::from(form.single_key_shortcuts)).await
}

pub async fn update_appearance(auth: Auth<User>, form: ValidRequest<Appearance>) -> laravel::Result<Redirect> {
    let user = signed_in(&auth).await?;

    if !APPEARANCES.contains(&form.appearance.as_str()) {
        invalid!(appearance => localization::t("Choose an option from the list.").await);
    }

    remember(user, "appearance", Value::from(form.appearance.clone())).await
}
