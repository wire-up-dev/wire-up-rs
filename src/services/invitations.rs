use laravel::hash::{self, Password};
use laravel::model::update;
use laravel::prelude::ToSpan;
use laravel::{cache, str};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::User;

const LIFETIME_DAYS: i64 = 7;
const RESEND_SECONDS: i64 = 60;
const TOKEN_LENGTH: usize = 64;

#[derive(Serialize, Deserialize)]
struct Entry {
    hash: String,
    created: i64,
}

fn key(user: &User) -> String {
    format!("wireup:invitation:{}", user.id)
}

fn token_hash(token: &str, email: &str) -> String {
    hex::encode(Sha256::digest(format!("{token}\n{email}")))
}

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

async fn find(email: &str) -> laravel::Result<Option<User>> {
    User::query().filter(User::email.eq(email.to_lowercase())).first().await
}

pub async fn is_pending_invitee(email: &str) -> laravel::Result<bool> {
    Ok(find(email)
        .await?
        .is_some_and(|user| user.invited_at.is_some() && user.last_seen_at.is_none()))
}

pub async fn create(user: &User) -> laravel::Result<Option<String>> {
    if let Some(entry) = cache::get::<Entry>(&key(user)).await?
        && now() - entry.created < RESEND_SECONDS
    {
        return Ok(None);
    }

    let token = str::random(TOKEN_LENGTH);
    let entry = Entry {
        hash: token_hash(&token, &user.email),
        created: now(),
    };

    cache::put(&key(user), &entry, LIFETIME_DAYS.days()).await?;

    Ok(Some(token))
}

pub async fn validate(email: &str, token: &str) -> laravel::Result<Option<User>> {
    let Some(user) = find(email).await? else {
        return Ok(None);
    };
    let Some(entry) = cache::get::<Entry>(&key(&user)).await? else {
        return Ok(None);
    };

    Ok((entry.hash == token_hash(token, &user.email)).then_some(user))
}

pub async fn accept(email: &str, token: &str, password: &Password) -> laravel::Result<Option<User>> {
    let Some(mut user) = validate(email, token).await? else {
        return Ok(None);
    };

    if !cache::forget(&key(&user)).await? {
        return Ok(None);
    }

    let hash = hash::make(password).await?;

    update!(user { password: hash }).await?;

    Ok(Some(user))
}
