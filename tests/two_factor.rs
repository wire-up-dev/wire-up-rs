use app::http::handlers::auth::{RECOVERY_CODE_INVALID, TWO_FACTOR_CODE_INVALID};
use app::http::middleware::SECURITY_PATH;
use app::models::{Role, User};
use app::services::{settings, two_factor};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;
use totp_rs::{Builder, Secret};

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { password: "password" })
        .await
        .unwrap()
}

async fn with_two_factor(mut user: User) -> User {
    two_factor::enable(&mut user, false).await.unwrap();
    update!(user {
        two_factor_confirmed_at: laravel::now()
    })
    .await
    .unwrap();

    user
}

fn current_code(user: &User) -> String {
    let secret = two_factor::secret(user).unwrap().unwrap();

    Builder::new()
        .with_secret(Secret::try_from_base32(secret).unwrap())
        .build_noncompliant()
        .generate_current()
        .to_string()
}

fn credentials(user: &User) -> [(&str, &str); 2] {
    [("email", user.email.as_str()), ("password", "password")]
}

#[laravel::test]
async fn turning_on_two_factor_needs_a_confirmed_code(_app: Application) {
    let mut user = user_with("editor").await;

    two_factor::enable(&mut user, false).await.unwrap();

    let secret = two_factor::secret(&user).unwrap().unwrap();
    let codes = two_factor::recovery_codes(&user).unwrap();

    assert_eq!(secret.len(), 32);
    assert_eq!(codes.len(), 8);
    assert!(codes.iter().all(|code| code.len() == 21 && code.as_bytes()[10] == b'-'));
    assert!(!user.has_enabled_two_factor());

    two_factor::enable(&mut user, false).await.unwrap();
    assert_eq!(two_factor::secret(&user).unwrap().unwrap(), secret);

    assert!(!two_factor::confirm(&mut user, "abcdef").await.unwrap());
    assert!(!user.has_enabled_two_factor());

    let code = current_code(&user);

    assert!(two_factor::confirm(&mut user, &code).await.unwrap());
    assert!(user.has_enabled_two_factor());
    assert!(
        !two_factor::verify(&mut user, &code, "").await.unwrap(),
        "a code works once"
    );

    let url = two_factor::qr_code_url(&user).unwrap().unwrap();
    let svg = two_factor::qr_code_svg(&user).unwrap().unwrap();

    assert!(url.starts_with("otpauth://totp/"), "{url}");
    assert!(url.contains(&format!("secret={secret}")), "{url}");
    assert!(svg.starts_with("<svg"), "{svg}");

    two_factor::regenerate_recovery_codes(&mut user).await.unwrap();
    assert_ne!(two_factor::recovery_codes(&user).unwrap(), codes);

    two_factor::disable(&mut user).await.unwrap();
    let user = User::find(user.id).await.unwrap().unwrap();

    assert!(user.two_factor_secret.is_none() && user.two_factor_recovery_codes.is_none());
    assert!(!user.has_enabled_two_factor());
}

#[laravel::test]
async fn a_correct_password_leads_to_the_code_challenge(app: Application) {
    let editor = with_two_factor(user_with("editor").await).await;

    let login = app.post("/login").form(credentials(&editor)).await;

    login.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.get("/two-factor-challenge")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_see("Enter your authentication code");

    let wrong = app
        .post("/two-factor-challenge")
        .with_cookies_from(&login)
        .from("/two-factor-challenge")
        .form([("code", "12345x")])
        .await;

    wrong
        .assert_redirect_to("/two-factor-challenge")
        .assert_invalid_messages(&[("code", TWO_FACTOR_CODE_INVALID)])
        .assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&wrong)
        .form([("code", current_code(&editor).as_str())])
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated_as(&editor);
}

#[laravel::test]
async fn a_recovery_code_works_once(app: Application) {
    let member = with_two_factor(create!(User::factory() { password: "password" }).await.unwrap()).await;
    let recovery = two_factor::recovery_codes(&member).unwrap()[3].clone();

    let login = app.post("/login").form(credentials(&member)).await;

    app.get("/two-factor-challenge?mode=recovery")
        .with_cookies_from(&login)
        .await
        .assert_see("Enter a recovery code");

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("recovery_code", "not-a-recovery-code")])
        .await
        .assert_invalid_messages(&[("recovery_code", RECOVERY_CODE_INVALID)]);

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("recovery_code", recovery.as_str())])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&member);

    let member = User::find(member.id).await.unwrap().unwrap();
    let codes = two_factor::recovery_codes(&member).unwrap();

    assert_eq!(codes.len(), 8);
    assert!(!codes.contains(&recovery));
}

#[laravel::test]
async fn the_challenge_needs_a_pending_login(app: Application) {
    app.get("/two-factor-challenge").await.assert_redirect_to("/login");
    app.post("/two-factor-challenge")
        .form([("code", "123456")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn five_wrong_codes_pause_the_challenge(app: Application) {
    let editor = with_two_factor(user_with("editor").await).await;
    let login = app.post("/login").form(credentials(&editor)).await;

    for _ in 0..5 {
        app.post("/two-factor-challenge")
            .with_cookies_from(&login)
            .form([("code", "abcdef")])
            .await
            .assert_invalid(&["code"]);
    }

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", current_code(&editor).as_str())])
        .await
        .assert_invalid_messages(&[("code", "Too many attempts")])
        .assert_guest();
}

#[laravel::test]
async fn required_two_factor_sends_staff_to_set_it_up(app: Application) {
    settings::set([("require_two_factor".to_owned(), json!(true))])
        .await
        .unwrap();
    let editor = user_with("editor").await;
    let secured = with_two_factor(user_with("admin").await).await;

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_redirect_to(SECURITY_PATH);
    app.get(SECURITY_PATH).acting_as(&editor).await.assert_ok();
    app.get("/admin").acting_as(&secured).await.assert_ok();

    settings::set([("require_two_factor".to_owned(), json!(false))])
        .await
        .unwrap();

    app.get("/admin").acting_as(&editor).await.assert_ok();
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn required_two_factor_holds_while_settings_cannot_be_read(app: Application) {
    let admin = user_with("admin").await;

    for (required, broken, allowed) in [
        (true, "site_name", false),
        (false, "site_name", true),
        (false, "require_two_factor", false),
    ] {
        laravel::db::query!("DELETE FROM settings").statement().await.unwrap();
        settings::set([
            ("site_name".to_owned(), json!("Acme")),
            ("require_two_factor".to_owned(), json!(required)),
        ])
        .await
        .unwrap();
        laravel::db::query!("UPDATE settings SET value = 'broken' WHERE \"key\" = {broken}")
            .statement()
            .await
            .unwrap();
        settings::flush().await.unwrap();

        let response = app.get("/admin/pages").acting_as(&admin).await;
        if allowed {
            response.assert_ok();
        } else {
            response.assert_redirect_to(SECURITY_PATH);
        }
    }
}

#[laravel::test]
async fn recovery_codes_are_only_replaced_after_the_password_revealed_them(app: Application) {
    let member = with_two_factor(user_with("member").await).await;
    let codes = two_factor::recovery_codes(&member).unwrap();

    app.post("/account/two-factor/recovery-codes/regenerate")
        .acting_as(&member)
        .from("/account")
        .await
        .assert_redirect_to("/account");
    let unchanged = User::find(member.id).await.unwrap().unwrap();
    assert!(unchanged.has_enabled_two_factor());
    assert_eq!(two_factor::recovery_codes(&unchanged).unwrap(), codes);

    let revealed = app
        .post("/account/two-factor/recovery-codes")
        .acting_as(&member)
        .from("/account")
        .form([("password", "password")])
        .await;
    revealed.assert_redirect_to("/account");

    app.post("/account/two-factor/recovery-codes/regenerate")
        .with_cookies_from(&revealed)
        .acting_as(&member)
        .from("/account")
        .await
        .assert_redirect_to("/account");
    let replaced = User::find(member.id).await.unwrap().unwrap();
    assert_ne!(two_factor::recovery_codes(&replaced).unwrap(), codes);
}

#[laravel::test]
async fn without_two_factor_there_is_nothing_to_scan_or_verify(_: Application) {
    let mut user = user_with("member").await;

    assert_eq!(two_factor::recovery_codes(&user).unwrap(), Vec::<String>::new());
    assert_eq!(two_factor::qr_code_url(&user).unwrap(), None);
    assert_eq!(two_factor::qr_code_svg(&user).unwrap(), None);
    assert!(!two_factor::verify(&mut user, "123456", "").await.unwrap());
}

#[laravel::test]
async fn the_qr_code_is_an_inline_svg_for_the_users_secret(_: Application) {
    let user = with_two_factor(user_with("member").await).await;

    let svg = two_factor::qr_code_svg(&user).unwrap().unwrap();

    assert!(svg.starts_with("<svg"));
    assert!(svg.ends_with("</svg>"));
}

#[laravel::test]
async fn an_unusable_secret_or_account_name_is_reported(_: Application) {
    let mut user = with_two_factor(user_with("member").await).await;

    let mut unnamed = user.clone();
    unnamed.email = String::new();
    assert!(two_factor::qr_code_url(&unnamed).is_err());
    let mut verbose = user.clone();
    verbose.email = format!("{}@example.com", "a".repeat(4000));
    assert!(two_factor::qr_code_url(&verbose).unwrap().is_some());
    assert!(two_factor::qr_code_svg(&verbose).is_err());

    user.two_factor_secret = Some(laravel::crypt::encrypt_string("not base32 at all!").unwrap());
    let error = two_factor::qr_code_url(&user).unwrap_err();
    assert!(error.to_string().starts_with("The two-factor secret is unreadable"));
}

#[laravel::test]
async fn setting_up_again_keeps_the_secret_unless_forced(_: Application) {
    let mut user = user_with("member").await;
    two_factor::enable(&mut user, false).await.unwrap();
    let secret = two_factor::secret(&user).unwrap().unwrap();
    let codes = two_factor::recovery_codes(&user).unwrap();

    two_factor::enable(&mut user, false).await.unwrap();
    assert_eq!(two_factor::secret(&user).unwrap().unwrap(), secret);

    two_factor::enable(&mut user, true).await.unwrap();
    assert_ne!(two_factor::secret(&user).unwrap().unwrap(), secret);
    assert_ne!(two_factor::recovery_codes(&user).unwrap(), codes);
}

#[laravel::test]
async fn turning_off_two_factor_that_was_never_on_changes_nothing(_: Application) {
    let mut user = user_with("member").await;

    two_factor::disable(&mut user).await.unwrap();

    let fresh = User::find(user.id).await.unwrap().unwrap();
    assert!(fresh.two_factor_secret.is_none() && fresh.two_factor_recovery_codes.is_none());
    assert!(!fresh.has_enabled_two_factor());
}

#[laravel::test]
async fn empty_answers_and_missing_recovery_codes_never_pass(_: Application) {
    let mut secured = with_two_factor(user_with("member").await).await;
    let mut plain = user_with("member").await;

    assert!(!two_factor::verify(&mut secured, "", "").await.unwrap());
    assert!(!two_factor::verify(&mut secured, "   ", "").await.unwrap());
    assert!(
        !two_factor::verify(&mut plain, "", "abcdefghij-klmnopqrst")
            .await
            .unwrap()
    );
}

#[laravel::test]
async fn members_are_never_sent_to_set_up_two_factor(app: Application) {
    settings::set([("require_two_factor".to_owned(), json!(true))])
        .await
        .unwrap();
    let member = user_with("member").await;

    app.get("/account").acting_as(&member).await.assert_ok();
    app.post("/login")
        .form(credentials(&member))
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&member);
}
