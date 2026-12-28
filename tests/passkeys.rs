use app::http::handlers::auth::FAILED as CREDENTIALS_FAILED;
use app::http::handlers::passkeys::PASSWORD_INCORRECT;
use app::http::middleware::SECURITY_PATH;
use app::models::{Passkey, Role, User};
use app::services::passkeys::FAILED;
use app::services::php_passkeys;
use app::services::settings;
use laravel::http::Method;
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::support::ipv6_neighbour;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn base64url(bytes: &[u8]) -> String {
    let mut output = String::new();

    for chunk in bytes.chunks(3) {
        let triple = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (index, byte)| acc | (u32::from(*byte) << (16 - 8 * index)));

        for position in 0..=chunk.len() {
            output.push(char::from(ALPHABET[((triple >> (18 - 6 * position)) & 63) as usize]));
        }
    }

    output
}

fn from_base64url(text: &str) -> Vec<u8> {
    let mut bits = 0u32;
    let mut count = 0;
    let mut output = Vec::new();

    for character in text.bytes() {
        let value = ALPHABET.iter().position(|candidate| *candidate == character).unwrap() as u32;
        bits = (bits << 6) | value;
        count += 6;

        if count >= 8 {
            count -= 8;
            output.push(((bits >> count) & 0xff) as u8);
        }
    }

    output
}

fn cbor_head(major: u8, length: u64) -> Vec<u8> {
    let major = major << 5;

    match length {
        0..=23 => vec![major | length as u8],
        24..=0xff => vec![major | 24, length as u8],
        _ => [vec![major | 25], (length as u16).to_be_bytes().to_vec()].concat(),
    }
}

fn cbor_int(value: i64) -> Vec<u8> {
    if value < 0 {
        cbor_head(1, (-1 - value) as u64)
    } else {
        cbor_head(0, value as u64)
    }
}

fn cbor_bytes(bytes: &[u8]) -> Vec<u8> {
    [cbor_head(2, bytes.len() as u64), bytes.to_vec()].concat()
}

fn cbor_text(text: &str) -> Vec<u8> {
    [cbor_head(3, text.len() as u64), text.as_bytes().to_vec()].concat()
}

fn cbor_map(entries: Vec<(Vec<u8>, Vec<u8>)>) -> Vec<u8> {
    let mut map = cbor_head(5, entries.len() as u64);

    for (key, value) in entries {
        map.extend(key);
        map.extend(value);
    }

    map
}

fn sha256(data: &[u8]) -> Vec<u8> {
    Sha256::digest(data).to_vec()
}

fn origin() -> String {
    laravel::config().app.url.trim_end_matches('/').to_owned()
}

struct FakeAuthenticator {
    key: SigningKey,
    credential_id: Vec<u8>,
    user_handle: Vec<u8>,
    counter: u32,
    origin: String,
}

impl FakeAuthenticator {
    fn new(seed: u8) -> Self {
        Self {
            key: SigningKey::from_slice(&[seed; 32]).unwrap(),
            credential_id: vec![seed; 16],
            user_handle: Vec::new(),
            counter: 0,
            origin: origin(),
        }
    }

    fn public_key(&self) -> Vec<u8> {
        let point = self.key.verifying_key().to_sec1_point(false);
        let point = point.as_bytes();

        cbor_map(vec![
            (cbor_int(1), cbor_int(2)),
            (cbor_int(3), cbor_int(-7)),
            (cbor_int(-1), cbor_int(1)),
            (cbor_int(-2), cbor_bytes(&point[1..33])),
            (cbor_int(-3), cbor_bytes(&point[33..65])),
        ])
    }

    fn register(&mut self, options: &Value) -> String {
        self.user_handle = from_base64url(options["user"]["id"].as_str().unwrap());
        let public_key = self.public_key();
        let authenticator_data = [
            sha256(options["rp"]["id"].as_str().unwrap().as_bytes()),
            vec![0x45],
            self.counter.to_be_bytes().to_vec(),
            vec![0; 16],
            (self.credential_id.len() as u16).to_be_bytes().to_vec(),
            self.credential_id.clone(),
            public_key,
        ]
        .concat();
        let attestation = cbor_map(vec![
            (cbor_text("fmt"), cbor_text("none")),
            (cbor_text("attStmt"), cbor_map(Vec::new())),
            (cbor_text("authData"), cbor_bytes(&authenticator_data)),
        ]);
        let client_data = json!({
            "type": "webauthn.create",
            "challenge": options["challenge"],
            "origin": self.origin,
            "crossOrigin": false,
        })
        .to_string();

        json!({
            "id": base64url(&self.credential_id),
            "rawId": base64url(&self.credential_id),
            "type": "public-key",
            "response": {
                "clientDataJSON": base64url(client_data.as_bytes()),
                "attestationObject": base64url(&attestation),
            },
        })
        .to_string()
    }

    fn sign_in(&mut self, options: &Value) -> String {
        self.counter += 1;
        let authenticator_data = [
            sha256(options["rpId"].as_str().unwrap().as_bytes()),
            vec![0x05],
            self.counter.to_be_bytes().to_vec(),
        ]
        .concat();
        let client_data = json!({
            "type": "webauthn.get",
            "challenge": options["challenge"],
            "origin": self.origin,
            "crossOrigin": false,
        })
        .to_string();
        let signature: Signature = self
            .key
            .sign(&[authenticator_data.clone(), sha256(client_data.as_bytes())].concat());

        json!({
            "id": base64url(&self.credential_id),
            "rawId": base64url(&self.credential_id),
            "type": "public-key",
            "response": {
                "clientDataJSON": base64url(client_data.as_bytes()),
                "authenticatorData": base64url(&authenticator_data),
                "signature": base64url(signature.to_der().as_bytes()),
                "userHandle": base64url(&self.user_handle),
            },
        })
        .to_string()
    }
}

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { password: "password" })
        .await
        .unwrap()
}

async fn add_passkey(
    app: &Application,
    user: &User,
    authenticator: &mut FakeAuthenticator,
    name: &str,
) -> TestResponse {
    let options = app
        .post("/user/passkeys/options")
        .acting_as(user)
        .form([("password", "password")])
        .await;
    options.assert_ok();
    let credential = authenticator.register(&options.json());

    app.post("/user/passkeys")
        .acting_as(user)
        .with_cookies_from(&options)
        .from("/account")
        .form([("name", name), ("credential", credential.as_str())])
        .await
}

async fn sign_in(app: &Application, authenticator: &mut FakeAuthenticator) -> TestResponse {
    let options = app.post("/passkeys/sign-in/options").await;
    options.assert_ok();
    let credential = authenticator.sign_in(&options.json());

    app.post("/passkeys/sign-in")
        .with_cookies_from(&options)
        .from("/login")
        .form([("credential", credential.as_str())])
        .await
}

#[laravel::test]
async fn adding_a_passkey_needs_the_current_password(app: Application) {
    let member = user_with("member").await;

    app.post("/user/passkeys/options")
        .acting_as(&member)
        .from("/account")
        .form([("password", "wrong")])
        .await
        .assert_invalid_messages(&[("password", PASSWORD_INCORRECT)]);

    app.post("/user/passkeys")
        .acting_as(&member)
        .from("/account")
        .form([("credential", "{}")])
        .await
        .assert_invalid_messages(&[("credential", FAILED)]);

    let options = app
        .post("/user/passkeys/options")
        .acting_as(&member)
        .form([("password", "password")])
        .await;

    options
        .assert_ok()
        .assert_json_path("authenticatorSelection.residentKey", "required")
        .assert_json_path("rp.id", url_host());

    let mut authenticator = FakeAuthenticator::new(7);

    add_passkey(&app, &member, &mut authenticator, "")
        .await
        .assert_redirect_to("/account")
        .assert_session_has("status", "Passkey added.");

    let passkeys = Passkey::query().get().await.unwrap();

    assert_eq!(passkeys.len(), 1);
    assert_eq!(passkeys[0].user_id, member.id);
    assert_eq!(passkeys[0].name, "Passkey");
    assert_eq!(passkeys[0].credential_id.len(), 64);
    assert!(
        app::models::Activity::query()
            .filter(app::models::Activity::event.eq("auth.passkey_added"))
            .exists()
            .await
            .unwrap()
    );

    add_passkey(&app, &member, &mut authenticator, "Again")
        .await
        .assert_invalid_messages(&[("credential", FAILED)]);
    assert_eq!(Passkey::query().count().await.unwrap(), 1);
}

fn url_host() -> String {
    origin()
        .split("://")
        .nth(1)
        .unwrap()
        .split(':')
        .next()
        .unwrap()
        .to_owned()
}

#[laravel::test]
async fn a_passkey_signs_in_without_a_password_and_counts_as_two_factor(app: Application) {
    let editor = user_with("editor").await;
    let mut authenticator = FakeAuthenticator::new(3);
    add_passkey(&app, &editor, &mut authenticator, "Work laptop")
        .await
        .assert_redirect();

    settings::set([("require_two_factor".to_owned(), json!(true))])
        .await
        .unwrap();

    let signed_in = sign_in(&app, &mut authenticator).await;

    signed_in.assert_redirect_to("/admin").assert_authenticated_as(&editor);
    app.get("/admin").with_cookies_from(&signed_in).await.assert_ok();

    let passkey = Passkey::query().first().await.unwrap().unwrap();

    assert!(passkey.last_used_at.is_some());

    let password_login = app
        .post("/login")
        .form([("email", editor.email.as_str()), ("password", "password")])
        .await;

    app.get("/admin")
        .with_cookies_from(&password_login)
        .await
        .assert_redirect_to(SECURITY_PATH);
}

#[laravel::test]
async fn a_passkey_challenge_works_once(app: Application) {
    let member = user_with("member").await;
    let mut authenticator = FakeAuthenticator::new(5);
    add_passkey(&app, &member, &mut authenticator, "Phone")
        .await
        .assert_redirect();

    let options = app.post("/passkeys/sign-in/options").await;
    let credential = authenticator.sign_in(&options.json());

    app.post("/passkeys/sign-in")
        .with_cookies_from(&options)
        .form([("credential", credential.as_str())])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&member);

    app.post("/passkeys/sign-in")
        .with_cookies_from(&options)
        .form([("credential", credential.as_str())])
        .await
        .assert_invalid_messages(&[("credential", FAILED)])
        .assert_guest();
}

#[laravel::test]
async fn unknown_forged_or_disabled_passkeys_are_refused(app: Application) {
    let mut member = user_with("member").await;
    let mut authenticator = FakeAuthenticator::new(9);
    add_passkey(&app, &member, &mut authenticator, "Phone")
        .await
        .assert_redirect();

    sign_in(&app, &mut FakeAuthenticator::new(11))
        .await
        .assert_invalid_messages(&[("credential", FAILED)])
        .assert_guest();

    let mut forger = FakeAuthenticator::new(13);
    forger.credential_id = authenticator.credential_id.clone();
    forger.user_handle = authenticator.user_handle.clone();

    sign_in(&app, &mut forger)
        .await
        .assert_invalid_messages(&[("credential", FAILED)])
        .assert_guest();

    update!(member { active: false }).await.unwrap();

    sign_in(&app, &mut authenticator)
        .await
        .assert_invalid_messages(&[("credential", CREDENTIALS_FAILED)])
        .assert_guest();
}

#[laravel::test]
async fn ten_failed_passkey_attempts_pause_passkey_sign_in(app: Application) {
    for host in 0..10 {
        app.post("/passkeys/sign-in")
            .form([("credential", "{}")])
            .with_ip(ipv6_neighbour(host))
            .await
            .assert_invalid(&["credential"]);
    }

    app.post("/passkeys/sign-in")
        .form([("credential", "{}")])
        .with_ip(ipv6_neighbour(10))
        .await
        .assert_invalid_messages(&[("credential", "Too many attempts")]);
}

#[laravel::test]
async fn people_remove_only_their_own_passkeys(app: Application) {
    let member = user_with("member").await;
    let other = user_with("member").await;
    add_passkey(&app, &member, &mut FakeAuthenticator::new(1), "Phone")
        .await
        .assert_redirect();
    let passkey = Passkey::query().first().await.unwrap().unwrap();
    let path = format!("/user/passkeys/{}", passkey.id);

    app.request(Method::DELETE, &path)
        .acting_as(&member)
        .from("/account")
        .form([("password", "wrong")])
        .await
        .assert_invalid_messages(&[("password", PASSWORD_INCORRECT)]);
    app.request(Method::DELETE, &path)
        .acting_as(&other)
        .form([("password", "password")])
        .await
        .assert_not_found();
    assert_eq!(Passkey::query().count().await.unwrap(), 1);

    app.request(Method::DELETE, &path)
        .acting_as(&member)
        .from("/account")
        .form([("password", "password")])
        .await
        .assert_redirect_to("/account");
    assert_eq!(Passkey::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn the_login_page_offers_a_passkey(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_see("Sign in with a passkey")
        .assert_see_html("autocomplete=\"email webauthn\"");
    app.post("/user/passkeys/options")
        .form([("password", "password")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn a_challenge_answered_with_garbage_is_refused(app: Application) {
    let member = user_with("member").await;

    let registration = app
        .post("/user/passkeys/options")
        .acting_as(&member)
        .form([("password", "password")])
        .await;
    app.post("/user/passkeys")
        .acting_as(&member)
        .with_cookies_from(&registration)
        .from("/account")
        .form([("credential", "{}")])
        .await
        .assert_invalid_messages(&[("credential", FAILED)]);

    let sign_in_options = app.post("/passkeys/sign-in/options").await;
    app.post("/passkeys/sign-in")
        .with_cookies_from(&sign_in_options)
        .from("/login")
        .form([("credential", "{}")])
        .await
        .assert_invalid_messages(&[("credential", FAILED)])
        .assert_guest();
    assert_eq!(Passkey::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn one_authenticator_cannot_be_registered_by_two_people(app: Application) {
    let first = user_with("member").await;
    let second = user_with("member").await;
    add_passkey(&app, &first, &mut FakeAuthenticator::new(21), "Shared")
        .await
        .assert_redirect();

    add_passkey(&app, &second, &mut FakeAuthenticator::new(21), "Shared")
        .await
        .assert_invalid_messages(&[("credential", FAILED)]);

    let passkeys = Passkey::query().get().await.unwrap();
    assert_eq!(passkeys.len(), 1);
    assert_eq!(passkeys[0].user_id, first.id);
}

#[laravel::test]
async fn a_stored_passkey_that_cannot_be_read_is_skipped_and_refused(app: Application) {
    let member = user_with("member").await;
    let mut authenticator = FakeAuthenticator::new(23);
    add_passkey(&app, &member, &mut authenticator, "Phone")
        .await
        .assert_redirect();
    update!(Passkey::query() { credential: json!({ "broken": true }) })
        .await
        .unwrap();

    app.post("/user/passkeys/options")
        .acting_as(&member)
        .form([("password", "password")])
        .await
        .assert_ok()
        .assert_json_path("excludeCredentials", json!([]));
    sign_in(&app, &mut authenticator)
        .await
        .assert_invalid_messages(&[("credential", FAILED)])
        .assert_guest();
}

#[laravel::test]
async fn a_passkey_presented_for_another_account_or_never_saved_is_refused(app: Application) {
    let member = user_with("member").await;
    let mut authenticator = FakeAuthenticator::new(25);
    add_passkey(&app, &member, &mut authenticator, "Phone")
        .await
        .assert_redirect();

    let mut borrowed = FakeAuthenticator::new(25);
    borrowed.user_handle = vec![0; 15].into_iter().chain([255]).collect();
    sign_in(&app, &mut borrowed)
        .await
        .assert_invalid_messages(&[("credential", FAILED)])
        .assert_guest();

    let mut unsaved = FakeAuthenticator::new(27);
    unsaved.user_handle = authenticator.user_handle.clone();
    sign_in(&app, &mut unsaved)
        .await
        .assert_invalid_messages(&[("credential", FAILED)])
        .assert_guest();
}

fn hostless_app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "file:///srv/site")
        .create()
}

#[laravel::test(app = hostless_app)]
async fn passkeys_need_a_site_address_with_a_host(app: Application) {
    let response = app.post("/passkeys/sign-in/options").await;

    response.assert_status(500);
    assert!(
        response
            .text()
            .contains("Passkeys are not configured for APP_URL: no host")
    );
}

#[laravel::test]
async fn a_passkey_must_answer_this_sites_own_challenge(app: Application) {
    let member = user_with("member").await;
    let options_for = || async {
        app.post("/user/passkeys/options")
            .acting_as(&member)
            .form([("password", "password")])
            .await
    };
    let save = |credential: String, options: Option<TestResponse>| {
        let request = app.post("/user/passkeys").acting_as(&member).from("/account");
        let request = match &options {
            Some(options) => request.with_cookies_from(options),
            None => request,
        };

        request.form([("name", "Phone".to_owned()), ("credential", credential)])
    };

    let asked = options_for().await;
    let credential = FakeAuthenticator::new(21).register(&asked.json());
    save(credential.clone(), None)
        .await
        .assert_invalid_messages(&[("credential", FAILED)]);

    let elsewhere = options_for().await;
    let mut for_another_site = elsewhere.json();
    for_another_site["rp"]["id"] = json!("another-site.example");
    save(FakeAuthenticator::new(22).register(&for_another_site), Some(elsewhere))
        .await
        .assert_invalid_messages(&[("credential", FAILED)]);
    assert_eq!(Passkey::query().count().await.unwrap(), 0);

    save(credential, Some(asked)).await.assert_redirect_to("/account");
    assert_eq!(Passkey::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn a_passkey_sign_in_from_another_origin_is_refused(app: Application) {
    let member = user_with("member").await;
    let mut authenticator = FakeAuthenticator::new(23);
    add_passkey(&app, &member, &mut authenticator, "Phone")
        .await
        .assert_redirect();

    authenticator.origin = "https://another-site.example".to_owned();

    sign_in(&app, &mut authenticator)
        .await
        .assert_invalid_messages(&[("credential", FAILED)])
        .assert_guest();
}

fn php_passkey(authenticator: &FakeAuthenticator, counter: u32) -> serde_json::Map<String, Value> {
    let record = json!({
        "publicKeyCredentialId": base64url(&authenticator.credential_id),
        "type": "public-key",
        "transports": ["internal", "hybrid"],
        "attestationType": "none",
        "trustPath": [],
        "aaguid": "00000000-0000-0000-0000-000000000000",
        "credentialPublicKey": base64url(&authenticator.public_key()),
        "userHandle": base64url(&authenticator.user_handle),
        "counter": counter,
        "backupEligible": false,
        "backupStatus": false,
        "uvInitialized": true,
    });

    json!({ "credential_id": base64url(&authenticator.credential_id), "credential": record.to_string() })
        .as_object()
        .cloned()
        .unwrap()
}

async fn moved_passkey(user: &User, authenticator: &FakeAuthenticator) -> Passkey {
    let row = php_passkeys::native_row(php_passkey(authenticator, 7)).unwrap();

    create!(Passkey {
        user_id: user.id,
        name: "Phone",
        credential_id: row["credential_id"].as_str().unwrap(),
        credential: serde_json::from_str::<Value>(row["credential"].as_str().unwrap()).unwrap(),
    })
    .await
    .unwrap()
}

#[laravel::test]
async fn a_passkey_moved_from_the_php_app_signs_in_with_its_own_user_handle(app: Application) {
    let editor = user_with("editor").await;
    let mut authenticator = FakeAuthenticator::new(5);
    authenticator.user_handle = vec![9; 32];
    authenticator.counter = 7;
    moved_passkey(&editor, &authenticator).await;

    sign_in(&app, &mut authenticator)
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated_as(&editor);
    sign_in(&app, &mut authenticator)
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated_as(&editor);

    let stored = Passkey::query().first().await.unwrap().unwrap();

    assert_eq!(stored.credential["cred"]["counter"], json!(9));
    assert_eq!(
        php_passkeys::user_handle(&stored.credential),
        Some("09".repeat(32).as_str())
    );
}

#[laravel::test]
async fn a_moved_passkey_answering_with_another_user_handle_is_refused(app: Application) {
    let editor = user_with("editor").await;
    let mut authenticator = FakeAuthenticator::new(5);
    authenticator.user_handle = vec![9; 32];
    moved_passkey(&editor, &authenticator).await;
    authenticator.user_handle = vec![8; 32];

    sign_in(&app, &mut authenticator).await.assert_guest();
}

#[laravel::test]
async fn php_passkeys_the_app_cannot_read_are_left_out(_app: Application) {
    let authenticator = FakeAuthenticator::new(5);
    let mut unreadable_key = php_passkey(&authenticator, 0);
    let mut record: Value = serde_json::from_str(unreadable_key["credential"].as_str().unwrap()).unwrap();
    record["credentialPublicKey"] = json!(base64url(&[0xa1, 0x01, 0x05]));
    unreadable_key.insert("credential".to_owned(), json!(record.to_string()));
    let native = json!({ "credential_id": "abc", "credential": "{\"cred\":{}}" })
        .as_object()
        .cloned()
        .unwrap();

    assert!(php_passkeys::native_row(unreadable_key).is_none());
    assert_eq!(php_passkeys::native_row(native.clone()), Some(native));
}
