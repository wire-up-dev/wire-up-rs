use laravel::hash::{self, Password};
use laravel::mail::{self, Mailable, Message};
use laravel::model::update;
use laravel::prelude::ToSpan;
use laravel::view::{data, view};
use laravel::{cache, str};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::http::handlers::auth;
use crate::localization;
use crate::models::User;
use crate::services::mail_frame::{self, MailFrame};
use crate::services::site_settings::SiteSettings;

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvitationEmail {
    pub url: String,
    pub token: String,
    pub brand: String,
    pub subject: String,
    pub frame: MailFrame,
    pub greeting: String,
    pub invited: String,
    pub accept: String,
    pub ignore: String,
    pub fallback: String,
}

impl Mailable for InvitationEmail {
    fn build(&self) -> laravel::Result<Message> {
        let from = laravel::config().mail.from.clone().with_name(self.brand.clone());

        Ok(Message::new().from(from).subject(self.subject.clone()).view(view(
            "mail.invitation",
            data! { frame => self.frame,
                url => self.url,
                greeting => self.greeting,
                invited => self.invited,
                accept => self.accept,
                ignore => self.ignore,
                fallback => self.fallback,
            },
        )))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendStatus {
    Sent,
    NotConfigured,
    TooSoon,
}

pub async fn send(inviter: &User, invitee: &mut User) -> laravel::Result<SendStatus> {
    let settings = SiteSettings::current().await?;

    if !settings.mail_configured() {
        return Ok(SendStatus::NotConfigured);
    }

    let Some(token) = create(invitee).await? else {
        return Ok(SendStatus::TooSoon);
    };

    let brand = settings.brand_name();
    let url = laravel::url::route(
        auth::show_reset_password,
        [("token", token.as_str()), ("email", invitee.email.as_str())],
    )?;
    let email = InvitationEmail {
        frame: mail_frame::current().await,
        url,
        token,
        subject: localization::t("You have been invited to join :app_name")
            .await
            .replace(":app_name", &brand),
        greeting: localization::t("Hello,").await,
        invited: format!(
            "{} {}",
            inviter.name,
            localization::t("has invited you to join the :app_name team.")
                .await
                .replace(":app_name", &brand)
        ),
        accept: localization::t("Accept Invite").await,
        ignore: localization::t("If you did not request an account, no further action is required.").await,
        fallback: localization::t("If the button doesn't work, paste this URL into your browser:").await,
        brand,
    };

    if let Err(error) = mail::to(&*invitee).queue(email).await {
        cache::forget(&key(invitee)).await?;

        return Err(error);
    }

    update!(invitee {
        invited_at: laravel::now()
    })
    .await?;

    Ok(SendStatus::Sent)
}
