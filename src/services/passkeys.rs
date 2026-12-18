use laravel::model::{create, update};
use laravel::prelude::Session;
use serde_json::Value;
use sha2::{Digest, Sha256};
use webauthn_rs::prelude::{
    DiscoverableAuthentication, DiscoverableKey, Passkey as WebauthnPasskey, PasskeyRegistration, PublicKeyCredential,
    RegisterPublicKeyCredential, Url, Uuid,
};
use webauthn_rs::{Webauthn, WebauthnBuilder};

use crate::localization;
use crate::models::{Passkey, User};
use crate::services::php_passkeys;

pub const SIGN_IN_OPTIONS: &str = "passkey.verification_options";
pub const REGISTRATION_OPTIONS: &str = "passkey.registration_options";
pub const FAILED: &str = "That passkey didn't work. Please try again.";

fn configuration_error(error: impl std::fmt::Display) -> laravel::Error {
    laravel::Error::msg(format!("Passkeys are not configured for APP_URL: {error}"))
}

fn webauthn() -> laravel::Result<Webauthn> {
    let config = laravel::config();
    let origin = Url::parse(&config.app.url).map_err(configuration_error)?;
    let rp_id = origin
        .host_str()
        .ok_or_else(|| configuration_error("no host"))?
        .to_owned();

    WebauthnBuilder::new(&rp_id, &origin)
        .and_then(|builder| builder.rp_name(&config.app.name).build())
        .map_err(configuration_error)
}

fn user_handle(user_id: i64) -> Uuid {
    Uuid::from_u64_pair(0, u64::try_from(user_id).unwrap_or_default())
}

pub fn lookup_key(credential_id: &[u8]) -> String {
    hex::encode(Sha256::digest(credential_id))
}

fn public_key_options(options: impl serde::Serialize) -> laravel::Result<Value> {
    let mut options = serde_json::to_value(options)?;

    Ok(options.get_mut("publicKey").map(Value::take).unwrap_or(options))
}

pub async fn of(user: &User) -> laravel::Result<Vec<Passkey>> {
    Passkey::query()
        .filter(Passkey::user_id.eq(user.id))
        .order_by(Passkey::id)
        .get()
        .await
}

pub async fn registration_options(user: &User, session: &Session) -> laravel::Result<Value> {
    let mut exclude = Vec::new();

    for passkey in of(user).await? {
        if let Ok(stored) = serde_json::from_value::<WebauthnPasskey>(passkey.credential) {
            exclude.push(stored.cred_id().clone());
        }
    }

    let (options, state) = webauthn()?
        .start_passkey_registration(user_handle(user.id), &user.email, &user.name, Some(exclude))
        .map_err(configuration_error)?;
    session.put(REGISTRATION_OPTIONS, &state);

    let mut options = public_key_options(options)?;
    options["authenticatorSelection"]["residentKey"] = "required".into();
    options["authenticatorSelection"]["requireResidentKey"] = true.into();

    Ok(options)
}

pub async fn register(
    user: &User,
    session: &Session,
    name: &str,
    credential: &str,
) -> laravel::Result<Option<Passkey>> {
    let Some(state) = session.pull::<PasskeyRegistration>(REGISTRATION_OPTIONS) else {
        return Ok(None);
    };
    let Ok(credential) = serde_json::from_str::<RegisterPublicKeyCredential>(credential) else {
        return Ok(None);
    };
    let Ok(stored) = webauthn()?.finish_passkey_registration(&credential, &state) else {
        return Ok(None);
    };
    let credential_id = lookup_key(stored.cred_id());

    if Passkey::query()
        .filter(Passkey::credential_id.eq(credential_id.clone()))
        .exists()
        .await?
    {
        return Ok(None);
    }

    let name = match name.trim() {
        "" => localization::t("Passkey").await,
        name => name.to_owned(),
    };

    create!(Passkey {
        user_id: user.id,
        name,
        credential_id,
        credential: serde_json::to_value(&stored)?,
    })
    .await
    .map(Some)
}

pub async fn sign_in_options(session: &Session) -> laravel::Result<Value> {
    let (options, state) = webauthn()?
        .start_discoverable_authentication()
        .map_err(configuration_error)?;
    session.put(SIGN_IN_OPTIONS, &state);

    let mut options = public_key_options(options)?;
    options.as_object_mut().map(|options| options.remove("mediation"));

    Ok(options)
}

pub async fn verify(session: &Session, credential: &str) -> laravel::Result<Option<User>> {
    let Some(state) = session.pull::<DiscoverableAuthentication>(SIGN_IN_OPTIONS) else {
        return Ok(None);
    };
    let Ok(credential) = serde_json::from_str::<PublicKeyCredential>(credential) else {
        return Ok(None);
    };
    let webauthn = webauthn()?;
    let Some(handle) = credential.get_user_unique_id() else {
        return Ok(None);
    };
    let Some(mut passkey) = Passkey::query()
        .filter(Passkey::credential_id.eq(lookup_key(credential.get_credential_id())))
        .first()
        .await?
    else {
        return Ok(None);
    };

    let expected = php_passkeys::user_handle(&passkey.credential)
        .map_or_else(|| hex::encode(user_handle(passkey.user_id).as_bytes()), str::to_owned);

    if hex::encode(handle) != expected {
        return Ok(None);
    }

    let Ok(mut stored) = serde_json::from_value::<WebauthnPasskey>(passkey.credential.clone()) else {
        return Ok(None);
    };
    let Ok(result) = webauthn.finish_discoverable_authentication_v2(&credential, state, DiscoverableKey::from(&stored))
    else {
        return Ok(None);
    };

    stored.update_credential(&result);
    let mut credential = serde_json::to_value(&stored)?;
    php_passkeys::keep_user_handle(&passkey.credential, &mut credential);
    update!(passkey {
        credential: credential,
        last_used_at: Some(laravel::now()),
    })
    .await?;

    User::find(passkey.user_id).await
}

pub async fn remove(user: &User, id: i64) -> laravel::Result<Option<Passkey>> {
    let Some(passkey) = Passkey::query()
        .filter(Passkey::id.eq(id) & Passkey::user_id.eq(user.id))
        .first()
        .await?
    else {
        return Ok(None);
    };

    Passkey::query().filter(Passkey::id.eq(passkey.id)).delete().await?;

    Ok(Some(passkey))
}
