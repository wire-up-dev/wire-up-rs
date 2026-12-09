use laravel::model::create;
use laravel::prelude::ToSpan;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{AccessToken, User};

pub const PREFIX: &str = "wu_";
pub const EXPIRY_DAYS: [i64; 3] = [30, 90, 365];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenAccess {
    Read,
    Edit,
    Full,
}

impl TokenAccess {
    pub const ALL: [Self; 3] = [Self::Read, Self::Edit, Self::Full];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|access| access.as_str() == value)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Edit => "edit",
            Self::Full => "full",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Read => "Read only",
            Self::Edit => "Edit",
            Self::Full => "Full access",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Read => "Look at pages, records, media and settings.",
            Self::Edit => "Also create and change them.",
            Self::Full => "Also publish and delete.",
        }
    }

    const fn rank(self) -> u8 {
        match self {
            Self::Read => 1,
            Self::Edit => 2,
            Self::Full => 3,
        }
    }

    pub const fn allows(self, needed: Self) -> bool {
        self.rank() >= needed.rank()
    }
}

impl AccessToken {
    pub fn level(&self) -> TokenAccess {
        TokenAccess::parse(&self.access).unwrap_or(TokenAccess::Read)
    }
}

pub fn generate() -> String {
    format!("{PREFIX}{}", laravel::str::random(48))
}

pub fn hash(plain_text: &str) -> String {
    hex::encode(Sha256::digest(plain_text.as_bytes()))
}

pub async fn find_by_plain_text(plain_text: &str) -> laravel::Result<Option<AccessToken>> {
    if !plain_text.starts_with(PREFIX) {
        return Ok(None);
    }

    AccessToken::query()
        .filter(AccessToken::token_hash.eq(hash(plain_text)))
        .first()
        .await
}

pub async fn of(user: &User) -> laravel::Result<Vec<AccessToken>> {
    AccessToken::query()
        .filter(AccessToken::user_id.eq(user.id))
        .order_by(AccessToken::id.desc())
        .get()
        .await
}

pub async fn create(user: &User, name: &str, access: TokenAccess, days: i64) -> laravel::Result<(AccessToken, String)> {
    let plain_text = generate();
    let token = create!(AccessToken {
        user_id: user.id,
        name: name.to_owned(),
        token_hash: hash(&plain_text),
        access: access.as_str().to_owned(),
        expires_at: laravel::now() + days.days(),
    })
    .await?;

    Ok((token, plain_text))
}

pub async fn revoke(user: &User, id: i64) -> laravel::Result<Option<AccessToken>> {
    let Some(token) = AccessToken::query()
        .filter(AccessToken::id.eq(id) & AccessToken::user_id.eq(user.id))
        .first()
        .await?
    else {
        return Ok(None);
    };

    AccessToken::query()
        .filter(AccessToken::id.eq(token.id))
        .delete()
        .await?;

    Ok(Some(token))
}
