use app::http::handlers::account::TWO_FACTOR_ON;
use app::http::handlers::admin_account::PROFILE_SAVED;
use app::models::{Passkey, Role, User};
use app::services::access_tokens::{self, TokenAccess};
use app::services::{settings, two_factor};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt as _;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use totp_rs::{Builder, Secret};

const PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49,
    0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00,
    0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

async fn owner() -> User {
    let role = Role::preset("owner").await.unwrap();

    create!(User::factory().role(&role) { password: "password" })
        .await
        .unwrap()
}

fn current_code(user: &User) -> String {
    let secret = two_factor::secret(user).unwrap().unwrap();

    Builder::new()
        .with_secret(Secret::try_from_base32(secret).unwrap())
        .build_noncompliant()
        .generate_current()
        .to_string()
}

async fn fresh(user: &User) -> User {
    User::find(user.id).await.unwrap().unwrap()
}

#[laravel::test]
async fn staff_open_each_account_page(app: Application) {
    let owner = owner().await;

    app.get("/admin/account")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Account/Profile")
        .equals("user.email", owner.email.as_str());
    app.get("/admin/account/password")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Account/Password");
    app.get("/admin/account/security")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Account/Security")
        .equals("two_factor.confirmed", false)
        .satisfies::<Value>("tokens", |tokens| tokens.is_null());
    app.get("/admin/account/appearance")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Account/Appearance")
        .equals("appearance", "system");
}

#[laravel::test]
async fn staff_update_their_profile_and_photo(app: Application) {
    let disk = storage::fake("public").unwrap();
    let owner = owner().await;
    create!(User::factory() { email: "taken@example.com" }).await.unwrap();

    app.post("/admin/account")
        .acting_as(&owner)
        .from("/admin/account")
        .form([("name", "Owner"), ("email", "taken@example.com")])
        .await
        .assert_invalid(&["email"]);

    let saved = app
        .post("/admin/account")
        .acting_as(&owner)
        .from("/admin/account")
        .attach("photo", Attachment::from_data(PNG.to_vec(), "me.png"))
        .form([("name", " New Name "), ("email", "New@Example.com")])
        .await;
    saved.assert_redirect_to("/admin/account");
    assert_eq!(saved.session("toast").unwrap()["text"], PROFILE_SAVED);

    let updated = fresh(&owner).await;
    let photo = updated.photo.clone().unwrap();
    assert_eq!(updated.name, "New Name");
    assert_eq!(updated.email, "new@example.com");
    assert!(updated.email_verified_at.is_none());
    assert!(photo.starts_with(&format!("users/{}_", owner.id)));
    disk.assert_exists(&photo).await;

    app.post("/admin/account")
        .acting_as(&updated)
        .from("/admin/account")
        .form([
            ("name", "New Name"),
            ("email", "new@example.com"),
            ("remove_photo", "1"),
        ])
        .await
        .assert_redirect_to("/admin/account");

    assert!(fresh(&owner).await.photo.is_none());
    disk.assert_missing(&photo).await;
}

#[laravel::test]
async fn staff_pick_a_theme(app: Application) {
    let owner = owner().await;

    app.put("/admin/account/appearance")
        .acting_as(&owner)
        .from("/admin/account/appearance")
        .form([("appearance", "purple")])
        .await
        .assert_invalid(&["appearance"]);

    app.put("/admin/account/appearance")
        .acting_as(&owner)
        .from("/admin/account/appearance")
        .form([("appearance", "dark")])
        .await
        .assert_redirect_to("/admin/account/appearance");

    let updated = fresh(&owner).await;
    assert_eq!(updated.appearance(), "dark");

    app.get("/admin")
        .acting_as(&updated)
        .await
        .assert_inertia()
        .equals("admin.user.appearance", "dark");
}

#[laravel::test]
async fn staff_turn_single_key_shortcuts_off_and_keep_their_theme(app: Application) {
    let owner = owner().await;
    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("admin.user.single_key_shortcuts", true);

    app.put("/admin/account/appearance")
        .acting_as(&owner)
        .form([("appearance", "dark")])
        .await;
    app.put("/admin/account/shortcuts")
        .acting_as(&fresh(&owner).await)
        .from("/admin/account/appearance")
        .json(json!({ "single_key_shortcuts": false }))
        .await
        .assert_redirect_to("/admin/account/appearance");

    let updated = fresh(&owner).await;
    assert_eq!(updated.appearance(), "dark");
    app.get("/admin")
        .acting_as(&updated)
        .await
        .assert_inertia()
        .equals("admin.user.single_key_shortcuts", false);
}

#[laravel::test]
async fn two_factor_turned_on_from_the_admin_returns_to_security(app: Application) {
    let owner = owner().await;

    app.post("/account/two-factor")
        .acting_as(&owner)
        .from("/admin/account/security")
        .await
        .assert_redirect_to("/admin/account/security");

    let pending = fresh(&owner).await;
    app.get("/admin/account/security")
        .acting_as(&pending)
        .await
        .assert_inertia()
        .equals("two_factor.awaiting", true)
        .equals(
            "two_factor.setup_key",
            two_factor::secret(&pending).unwrap().unwrap().as_str(),
        );

    let code = current_code(&pending);
    let confirmed = app
        .post("/account/two-factor/confirm")
        .acting_as(&pending)
        .from("/admin/account/security")
        .form([("code", code.as_str())])
        .await;
    confirmed
        .assert_redirect_to("/admin/account/security")
        .assert_session_has("status", TWO_FACTOR_ON);

    let enabled = fresh(&owner).await;
    app.get("/admin/account/security")
        .acting_as(&enabled)
        .with_cookies_from(&confirmed)
        .await
        .assert_inertia()
        .equals("two_factor.confirmed", true)
        .has_count("two_factor.recovery_codes", 8)
        .equals("toast.text", TWO_FACTOR_ON);
}

#[laravel::test]
async fn tokens_show_once_remote_mcp_is_on(app: Application) {
    let owner = owner().await;
    settings::set([("remote_mcp_enabled".to_owned(), json!(true))])
        .await
        .unwrap();

    app.get("/admin/account/security")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("tokens.list", 0)
        .has_count("tokens.access", 3)
        .equals("tokens.impersonating", false);
}

#[laravel::test]
async fn signing_out_from_the_admin_reloads_the_page(app: Application) {
    let owner = owner().await;

    app.post("/logout")
        .acting_as(&owner)
        .header("X-Inertia", "true")
        .await
        .assert_status(409)
        .assert_header_contains("X-Inertia-Location", "/login");
}

#[laravel::test]
async fn the_security_page_lists_passkeys_and_tokens(app: Application) {
    let owner = owner().await;
    settings::set([("remote_mcp_enabled".to_owned(), json!(true))])
        .await
        .unwrap();
    create!(Passkey {
        user_id: owner.id,
        name: "Work laptop",
        credential_id: "credential-1",
        credential: json!({}),
    })
    .await
    .unwrap();
    access_tokens::create(&owner, "Agent", TokenAccess::Edit, 30)
        .await
        .unwrap();
    let admin = create!(User::factory().role(&Role::preset("admin").await.unwrap()) {})
        .await
        .unwrap();
    access_tokens::create(&admin, "Someone else's agent", TokenAccess::Full, 7)
        .await
        .unwrap();

    app.get("/admin/account/security")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("passkeys", 1)
        .equals("passkeys.0.name", "Work laptop")
        .equals("passkeys.0.last_used_at", Value::Null)
        .has_count("tokens.list", 1)
        .equals("tokens.list.0.name", "Agent")
        .equals("tokens.list.0.access", "edit")
        .equals("tokens.list.0.expired", false);
}

#[laravel::test]
async fn a_new_theme_keeps_the_rest_of_the_users_metadata(app: Application) {
    let owner = owner().await;
    let mut owner = fresh(&owner).await;
    laravel::model::update!(owner {
        metadata: Some(json!({ "appearance": "light", "sidebar": "collapsed" }))
    })
    .await
    .unwrap();

    app.put("/admin/account/appearance")
        .acting_as(&owner)
        .form([("appearance", "dark")])
        .await
        .assert_redirect();

    assert_eq!(
        fresh(&owner).await.metadata,
        Some(json!({ "appearance": "dark", "sidebar": "collapsed" }))
    );
}

#[laravel::test]
async fn the_profile_form_checks_the_email_live(app: Application) {
    let owner = owner().await;
    create!(User::factory() { email: "taken@example.com" }).await.unwrap();
    let check = |email: &str| {
        app.post("/admin/account")
            .acting_as(&owner)
            .precognitive()
            .header("Precognition-Validate-Only", "email")
            .json(json!({ "name": "", "email": email }))
    };

    check(&owner.email).await.assert_successful_precognition();
    check("taken@example.com")
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("email", "The email address has already been taken.")]);
}

#[laravel::test]
async fn staff_without_the_mcp_ability_see_no_tokens(app: Application) {
    settings::set([("remote_mcp_enabled".to_owned(), json!(true))])
        .await
        .unwrap();
    let editor = create!(User::factory().role(&Role::preset("editor").await.unwrap()) {})
        .await
        .unwrap();

    app.get("/admin/account/security")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("tokens", Value::Null);
}

#[laravel::test]
async fn the_profile_photo_must_be_a_picture_and_stays_when_none_is_sent(app: Application) {
    let disk = storage::fake("public").unwrap();
    let owner = owner().await;

    app.post("/admin/account")
        .acting_as(&owner)
        .from("/admin/account")
        .attach(
            "photo",
            Attachment::from_data(b"%PDF-1.4 not a picture".to_vec(), "me.png"),
        )
        .form([("name", "Owner"), ("email", owner.email.as_str())])
        .await
        .assert_invalid(&["photo"]);
    assert!(fresh(&owner).await.photo.is_none());
    assert!(disk.all_files("users").try_next().await.unwrap().is_none());

    app.post("/admin/account")
        .acting_as(&owner)
        .from("/admin/account")
        .attach("photo", Attachment::from_data(PNG.to_vec(), "me.png"))
        .form([("name", "Owner"), ("email", owner.email.as_str())])
        .await
        .assert_redirect_to("/admin/account");
    let photo = fresh(&owner).await.photo.unwrap();

    app.post("/admin/account")
        .acting_as(&owner)
        .from("/admin/account")
        .form([("name", "Renamed"), ("email", owner.email.as_str())])
        .await
        .assert_redirect_to("/admin/account");

    let kept = fresh(&owner).await;
    assert_eq!(kept.name, "Renamed");
    assert_eq!(kept.photo.as_deref(), Some(photo.as_str()));
    disk.assert_exists(&photo).await;
}

#[laravel::test]
async fn the_profile_needs_a_name_and_an_email(app: Application) {
    let owner = owner().await;

    app.post("/admin/account")
        .acting_as(&owner)
        .from("/admin/account")
        .form([("name", ""), ("email", "")])
        .await
        .assert_invalid(&["name", "email"]);
}

#[laravel::test]
async fn a_new_photo_replaces_the_old_one_and_keeps_its_real_type(app: Application) {
    let disk = storage::fake("public").unwrap();
    let owner = owner().await;
    let mut jpeg = Vec::new();
    image::RgbImage::from_pixel(4, 4, image::Rgb([10, 120, 200]))
        .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .unwrap();

    app.post("/admin/account")
        .acting_as(&owner)
        .attach("photo", Attachment::from_data(PNG.to_vec(), "me.png"))
        .form([("name", "Owner"), ("email", owner.email.as_str())])
        .await
        .assert_redirect();
    let owner = fresh(&owner).await;
    let first = owner.photo.clone().unwrap();

    app.post("/admin/account")
        .acting_as(&owner)
        .attach("photo", Attachment::from_data(jpeg, "me.png"))
        .form([("name", "Owner"), ("email", owner.email.as_str())])
        .await
        .assert_redirect();
    let second = fresh(&owner).await.photo.unwrap();

    assert!(second.ends_with(".jpg"), "{second}");
    assert_ne!(first, second);
    disk.assert_missing(&first).await;
    disk.assert_exists(&second).await;
}
