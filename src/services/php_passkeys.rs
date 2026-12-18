use serde_json::{Map, Value, json};
use webauthn_rs::prelude::{
    COSEAlgorithm, COSEEC2Key, COSEKey, COSEKeyType, COSEOKPKey, COSERSAKey, ECDSACurve, EDDSACurve,
    Passkey as WebauthnPasskey,
};

use crate::services::passkeys::lookup_key;

const USER_HANDLE: &str = "php_user_handle";

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn native_row(mut row: Map<String, Value>) -> Option<Map<String, Value>> {
    let record = match row.get("credential")? {
        Value::String(text) => serde_json::from_str::<Value>(text).ok()?,
        other => other.clone(),
    };

    if record.get("publicKeyCredentialId").is_none() {
        return Some(row);
    }

    let (credential_id, credential) = converted(&record)?;

    row.insert("credential_id".to_owned(), Value::String(credential_id));
    row.insert("credential".to_owned(), Value::String(credential.to_string()));

    Some(row)
}

pub fn user_handle(credential: &Value) -> Option<&str> {
    credential.get(USER_HANDLE)?.as_str()
}

pub fn keep_user_handle(from: &Value, into: &mut Value) {
    if let (Some(handle), Some(into)) = (from.get(USER_HANDLE), into.as_object_mut()) {
        into.insert(USER_HANDLE.to_owned(), handle.clone());
    }
}

fn converted(record: &Value) -> Option<(String, Value)> {
    let text = |key: &str| record.get(key).and_then(Value::as_str);
    let flag = |key: &str| record.get(key).and_then(Value::as_bool).unwrap_or(false);
    let transports = record
        .get("transports")
        .filter(|transports| transports.as_array().is_some_and(|transports| !transports.is_empty()))
        .cloned()
        .unwrap_or(Value::Null);
    let mut credential = json!({
        "cred": {
            "cred_id": text("publicKeyCredentialId")?.trim_end_matches('='),
            "cred": serde_json::to_value(cose_key(&from_base64url(text("credentialPublicKey")?)?)?).ok()?,
            "counter": u32::try_from(record.get("counter").and_then(Value::as_u64).unwrap_or(0)).ok()?,
            "transports": transports,
            "user_verified": flag("uvInitialized"),
            "backup_eligible": flag("backupEligible"),
            "backup_state": flag("backupStatus"),
            "registration_policy": "required",
            "extensions": {
                "cred_protect": "Ignored",
                "hmac_create_secret": "NotRequested",
                "appid": "NotRequested",
                "cred_props": "Ignored",
            },
            "attestation": { "data": "None", "metadata": "None" },
            "attestation_format": "none",
        },
    });
    let passkey = serde_json::from_value::<WebauthnPasskey>(credential.clone()).ok()?;

    credential[USER_HANDLE] = Value::String(hex::encode(from_base64url(text("userHandle")?)?));

    Some((lookup_key(passkey.cred_id()), credential))
}

fn cose_key(bytes: &[u8]) -> Option<COSEKey> {
    let entries = cbor_map(bytes)?;
    let integer = |label: i128| match entries.iter().find(|(key, _)| *key == label)?.1 {
        Cbor::Integer(value) => Some(value),
        Cbor::Bytes(_) => None,
    };
    let bytes = |label: i128| match &entries.iter().find(|(key, _)| *key == label)?.1 {
        Cbor::Bytes(value) => Some(value.clone()),
        Cbor::Integer(_) => None,
    };
    let type_ = COSEAlgorithm::try_from(integer(3)?).ok()?;
    let key = match integer(1)? {
        1 => COSEKeyType::EC_OKP(COSEOKPKey {
            curve: EDDSACurve::try_from(integer(-1)?).ok()?,
            x: bytes(-2)?,
        }),
        2 => COSEKeyType::EC_EC2(COSEEC2Key {
            curve: ECDSACurve::try_from(integer(-1)?).ok()?,
            x: bytes(-2)?,
            y: bytes(-3)?,
        }),
        3 => COSEKeyType::RSA(COSERSAKey {
            n: bytes(-1)?,
            e: bytes(-2)?.try_into().ok()?,
        }),
        _ => return None,
    };

    Some(COSEKey { type_, key })
}

enum Cbor {
    Integer(i128),
    Bytes(Vec<u8>),
}

fn cbor_map(bytes: &[u8]) -> Option<Vec<(i128, Cbor)>> {
    let mut position = 0;
    let (major, length) = cbor_head(bytes, &mut position)?;

    if major != 5 {
        return None;
    }

    (0..length)
        .map(|_| {
            let Cbor::Integer(key) = cbor_item(bytes, &mut position)? else {
                return None;
            };

            Some((key, cbor_item(bytes, &mut position)?))
        })
        .collect()
}

fn cbor_item(bytes: &[u8], position: &mut usize) -> Option<Cbor> {
    let (major, argument) = cbor_head(bytes, position)?;

    match major {
        0 => Some(Cbor::Integer(i128::from(argument))),
        1 => Some(Cbor::Integer(-1 - i128::from(argument))),
        2 => {
            let end = position.checked_add(usize::try_from(argument).ok()?)?;
            let value = bytes.get(*position..end)?.to_vec();
            *position = end;

            Some(Cbor::Bytes(value))
        }
        _ => None,
    }
}

fn cbor_head(bytes: &[u8], position: &mut usize) -> Option<(u8, u64)> {
    let first = *bytes.get(*position)?;
    *position += 1;
    let size = match first & 0x1f {
        info @ 0..=23 => return Some((first >> 5, u64::from(info))),
        24 => 1,
        25 => 2,
        26 => 4,
        27 => 8,
        _ => return None,
    };
    let argument = bytes
        .get(*position..*position + size)?
        .iter()
        .fold(0u64, |value, byte| (value << 8) | u64::from(*byte));
    *position += size;

    Some((first >> 5, argument))
}

fn from_base64url(text: &str) -> Option<Vec<u8>> {
    let mut bits = 0u32;
    let mut count = 0;
    let mut output = Vec::new();

    for character in text.trim_end_matches('=').bytes() {
        let character = match character {
            b'+' => b'-',
            b'/' => b'_',
            other => other,
        };
        let value = ALPHABET.iter().position(|candidate| *candidate == character)?;
        bits = (bits << 6) | u32::try_from(value).ok()?;
        count += 6;

        if count >= 8 {
            count -= 8;
            output.push(u8::try_from((bits >> count) & 0xff).ok()?);
        }
    }

    Some(output)
}
