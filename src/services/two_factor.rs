use laravel::model::update;
use laravel::prelude::ToSpan;
use laravel::{cache, crypt, str};
use qrcode::QrCode;
use qrcode::render::svg;
use totp_rs::{Builder, Secret, Totp};

use crate::models::User;

pub const RECOVERY_CODE_COUNT: usize = 8;
pub const PASSKEY_SESSION_KEY: &str = "auth.passkey";

const STEP_SECONDS: u64 = 30;
const SKEW_STEPS: u64 = 1;

pub fn recovery_code() -> String {
    format!("{}-{}", str::random(10), str::random(10))
}

fn new_recovery_codes() -> Vec<String> {
    (0..RECOVERY_CODE_COUNT).map(|_| recovery_code()).collect()
}

fn encrypt_codes(codes: &[String]) -> laravel::Result<String> {
    crypt::encrypt_string(&serde_json::to_string(codes)?)
}

fn issuer() -> String {
    laravel::config().app.name.replace(':', "")
}

pub fn secret(user: &User) -> laravel::Result<Option<String>> {
    user.two_factor_secret.as_deref().map(crypt::decrypt_string).transpose()
}

pub fn recovery_codes(user: &User) -> laravel::Result<Vec<String>> {
    match user.two_factor_recovery_codes.as_deref() {
        Some(payload) => Ok(serde_json::from_str(&crypt::decrypt_string(payload)?)?),
        None => Ok(Vec::new()),
    }
}

fn totp(user: &User, secret: &str) -> laravel::Result<Totp> {
    let secret = Secret::try_from_base32(secret.trim_end_matches('='))
        .map_err(|error| laravel::Error::msg(format!("The two-factor secret is unreadable: {error}")))?;

    Ok(Builder::new()
        .with_secret(secret)
        .with_account_name(user.email.clone())
        .with_issuer(Some(issuer()))
        .build_noncompliant())
}

pub fn qr_code_url(user: &User) -> laravel::Result<Option<String>> {
    let Some(secret) = secret(user)? else {
        return Ok(None);
    };

    totp(user, &secret)?
        .to_url()
        .map(Some)
        .map_err(|error| laravel::Error::msg(error.to_string()))
}

pub fn qr_code_svg(user: &User) -> laravel::Result<Option<String>> {
    let Some(url) = qr_code_url(user)? else {
        return Ok(None);
    };
    let code = QrCode::new(url.as_bytes()).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let image = code
        .render::<svg::Color<'_>>()
        .min_dimensions(192, 192)
        .quiet_zone(false)
        .dark_color(svg::Color("#2d3748"))
        .light_color(svg::Color("#ffffff"))
        .build();

    Ok(Some(
        image
            .find("<svg")
            .map_or(image.as_str(), |start| &image[start..])
            .to_owned(),
    ))
}

pub async fn enable(user: &mut User, force: bool) -> laravel::Result<()> {
    if user.two_factor_secret.is_some() && !force {
        return Ok(());
    }

    let secret = crypt::encrypt_string(&Secret::generate().to_base32())?;
    let codes = encrypt_codes(&new_recovery_codes())?;

    update!(user {
        two_factor_secret: Some(secret),
        two_factor_recovery_codes: Some(codes),
    })
    .await
}

pub async fn confirm(user: &mut User, code: &str) -> laravel::Result<bool> {
    if user.two_factor_secret.is_none() || code.is_empty() || !verify_code(user, code).await? {
        return Ok(false);
    }

    update!(user {
        two_factor_confirmed_at: laravel::now()
    })
    .await?;

    Ok(true)
}

pub async fn disable(user: &mut User) -> laravel::Result<()> {
    update!(user {
        two_factor_secret: None::<String>,
        two_factor_recovery_codes: None::<String>,
        two_factor_confirmed_at: None::<laravel::time::Timestamp>,
    })
    .await
}

pub async fn regenerate_recovery_codes(user: &mut User) -> laravel::Result<()> {
    let codes = encrypt_codes(&new_recovery_codes())?;

    update!(user {
        two_factor_recovery_codes: Some(codes)
    })
    .await
}

pub async fn verify(user: &mut User, code: &str, recovery_code: &str) -> laravel::Result<bool> {
    if !recovery_code.is_empty() {
        return use_recovery_code(user, recovery_code).await;
    }

    Ok(!code.is_empty() && verify_code(user, code).await?)
}

fn last_step_key(user: &User) -> String {
    format!("wireup:two-factor:last-step:{}", user.id)
}

async fn verify_code(user: &User, code: &str) -> laravel::Result<bool> {
    let Some(secret) = secret(user)? else {
        return Ok(false);
    };
    let now = u64::try_from(laravel::now().timestamp().as_second()).unwrap_or_default();
    let Some(step) = totp(user, &secret)?.check(code.trim(), now) else {
        return Ok(false);
    };
    let key = last_step_key(user);

    if cache::get::<u64>(&key).await?.is_some_and(|last| step <= last) {
        return Ok(false);
    }

    let lifetime = i64::try_from(STEP_SECONDS * (2 * SKEW_STEPS + 2)).unwrap_or(120);
    cache::put(&key, &step, lifetime.seconds()).await?;

    Ok(true)
}

fn same(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0u8, |difference, (a, b)| difference | (a ^ b))
            == 0
}

async fn use_recovery_code(user: &mut User, recovery_code: &str) -> laravel::Result<bool> {
    let mut codes = recovery_codes(user)?;
    let Some(position) = codes.iter().position(|candidate| same(candidate, recovery_code.trim())) else {
        return Ok(false);
    };

    codes[position] = self::recovery_code();
    let codes = encrypt_codes(&codes)?;

    update!(user {
        two_factor_recovery_codes: Some(codes)
    })
    .await?;

    Ok(true)
}
