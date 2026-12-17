use app::http::handlers::account::{
    ALREADY_VERIFIED, CODE_INVALID, DETAILS_SAVED, NOT_WHILE_IMPERSONATING, PASSWORD_INCORRECT, PASSWORD_UPDATED,
    TWO_FACTOR_OFF, TWO_FACTOR_ON, VERIFICATION_SENT,
};
use app::models::{Activity, Passkey, Role, User};
use app::services::two_factor;
use laravel::hash;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;
use totp_rs::{Builder, Secret};

async fn member() -> User {
    let role = Role::preset("member").await.unwrap();

    create!(User::factory().role(&role) { name: "Mia Member", password: "password" })
        .await
        .unwrap()
}

async fn fresh(user: &User) -> User {
    User::find(user.id).await.unwrap().unwrap()
}

fn current_code(user: &User) -> String {
    let secret = two_factor::secret(user).unwrap().unwrap();

    Builder::new()
        .with_secret(Secret::try_from_base32(secret).unwrap())
        .build_noncompliant()
        .generate_current()
        .to_string()
}

#[laravel::test]
async fn the_account_page_needs_a_signed_in_user(app: Application) {
    app.get("/account").await.assert_redirect_to("/login");

    let member = member().await;

    app.get("/account")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_see("My account")
        .assert_see("Signed in as")
        .assert_see(&member.email)
        .assert_see("Turn on two-factor authentication")
        .assert_see("Delete account");
}

#[laravel::test]
async fn members_update_their_details_and_password(app: Application) {
    let member = member().await;
    let other = create!(User::factory() { email: "taken@example.com" }).await.unwrap();

    app.post("/account/details")
        .acting_as(&member)
        .from("/account")
        .form([("name", "Mia Renamed"), ("email", other.email.as_str())])
        .await
        .assert_invalid(&["email"]);

    app.post("/account/details")
        .acting_as(&member)
        .from("/account")
        .form([("name", "Mia Renamed"), ("email", "Mia@Example.com")])
        .await
        .assert_redirect_to("/account")
        .assert_session_has("status", DETAILS_SAVED);

    let renamed = fresh(&member).await;
    assert_eq!(renamed.name, "Mia Renamed");
    assert_eq!(renamed.email, "mia@example.com");
    assert!(renamed.email_verified_at.is_none());

    app.post("/account/password")
        .acting_as(&member)
        .from("/account")
        .form([
            ("current_password", "wrong"),
            ("password", "a-new-password"),
            ("password_confirmation", "a-new-password"),
        ])
        .await
        .assert_invalid_messages(&[("current_password", PASSWORD_INCORRECT)]);

    app.post("/account/password")
        .acting_as(&member)
        .from("/account")
        .form([
            ("current_password", "password"),
            ("password", "a-new-password"),
            ("password_confirmation", "a-new-password"),
        ])
        .await
        .assert_redirect_to("/account")
        .assert_session_has("status", PASSWORD_UPDATED);

    assert!(hash::check("a-new-password", fresh(&member).await.password.as_str()).await);
}

#[laravel::test]
async fn members_turn_two_factor_on_and_off(app: Application) {
    let member = member().await;

    app.post("/account/two-factor")
        .acting_as(&member)
        .from("/account")
        .await
        .assert_redirect_to("/account");

    let pending = fresh(&member).await;
    assert!(pending.two_factor_secret.is_some());

    app.get("/account")
        .acting_as(&pending)
        .await
        .assert_see("Scan this with your authenticator app")
        .assert_see(&two_factor::secret(&pending).unwrap().unwrap());

    app.post("/account/two-factor/confirm")
        .acting_as(&pending)
        .from("/account")
        .form([("code", "000000")])
        .await
        .assert_invalid_messages(&[("code", CODE_INVALID)]);

    let confirmed = app
        .post("/account/two-factor/confirm")
        .acting_as(&pending)
        .from("/account")
        .form([("code", current_code(&pending).as_str())])
        .await;
    confirmed
        .assert_redirect_to("/account")
        .assert_session_has("status", TWO_FACTOR_ON);

    let enabled = fresh(&member).await;
    assert!(enabled.has_enabled_two_factor());

    app.get("/account")
        .acting_as(&enabled)
        .with_cookies_from(&confirmed)
        .await
        .assert_see("Recovery codes")
        .assert_see(&two_factor::recovery_codes(&enabled).unwrap()[0]);

    app.post("/account/two-factor/disable")
        .acting_as(&enabled)
        .from("/account")
        .form([("password", "wrong")])
        .await
        .assert_invalid_messages(&[("password", PASSWORD_INCORRECT)]);

    app.post("/account/two-factor/disable")
        .acting_as(&enabled)
        .form([("password", "password")])
        .await
        .assert_session_has("status", TWO_FACTOR_OFF);

    assert!(fresh(&member).await.two_factor_secret.is_none());
}

#[laravel::test]
async fn members_delete_their_account_with_their_password(app: Application) {
    let member = member().await;

    app.post("/account/delete")
        .acting_as(&member)
        .from("/account")
        .form([("password", "wrong")])
        .await
        .assert_invalid_messages(&[("password", PASSWORD_INCORRECT)]);

    app.post("/account/delete")
        .acting_as(&member)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/")
        .assert_guest();

    assert!(User::find(member.id).await.unwrap().is_none());
    let events: Vec<String> = Activity::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|a| a.event)
        .collect();
    assert!(events.contains(&"user.deleted".to_owned()));
}

#[laravel::test]
async fn changes_are_refused_while_viewing_as_someone_else(app: Application) {
    let admin = create!(User::factory().role(&Role::preset("admin").await.unwrap()) {})
        .await
        .unwrap();
    let member = member().await;

    let started = app
        .post(format!("/admin/users/{}/impersonate", member.id))
        .acting_as(&admin)
        .await;

    app.post("/account/delete")
        .with_cookies_from(&started)
        .from("/account")
        .form([("password", "password")])
        .await
        .assert_redirect_to("/account")
        .assert_session_has("warning", NOT_WHILE_IMPERSONATING);

    assert!(User::find(member.id).await.unwrap().is_some());
}

#[laravel::test]
async fn resending_verification_says_when_the_address_is_already_verified(app: Application) {
    let verified = member().await;
    app.post("/account/verification")
        .acting_as(&verified)
        .await
        .assert_redirect()
        .assert_session_has("status", ALREADY_VERIFIED);

    let role = Role::preset("member").await.unwrap();
    let unverified = User::factory().role(&role).unverified().create().await.unwrap();
    app.post("/account/verification")
        .acting_as(&unverified)
        .await
        .assert_redirect()
        .assert_session_has("status", VERIFICATION_SENT);
}

#[laravel::test]
async fn every_account_change_is_refused_while_viewing_as_someone_else(app: Application) {
    let admin = create!(User::factory().role(&Role::preset("admin").await.unwrap()) {})
        .await
        .unwrap();
    let member = member().await;
    let started = app
        .post(format!("/admin/users/{}/impersonate", member.id))
        .acting_as(&admin)
        .await;

    for path in [
        "/account/details",
        "/account/password",
        "/account/two-factor",
        "/account/two-factor/confirm",
        "/account/two-factor/cancel",
        "/account/two-factor/disable",
        "/account/two-factor/recovery-codes",
        "/account/two-factor/recovery-codes/regenerate",
        "/account/billing",
    ] {
        app.post(path)
            .with_cookies_from(&started)
            .from("/account")
            .form([
                ("name", "Changed"),
                ("email", "changed@example.com"),
                ("current_password", "password"),
                ("password", "password"),
                ("password_confirmation", "password"),
                ("code", "000000"),
            ])
            .await
            .assert_redirect_to("/account")
            .assert_session_has("warning", NOT_WHILE_IMPERSONATING);
    }

    let unchanged = fresh(&member).await;
    assert_eq!(unchanged.name, "Mia Member");
    assert!(unchanged.two_factor_secret.is_none());
}

#[laravel::test]
async fn cancelling_two_factor_setup_drops_only_an_unconfirmed_secret(app: Application) {
    let member = member().await;
    app.post("/account/two-factor").acting_as(&member).await;
    let pending = fresh(&member).await;

    app.post("/account/two-factor/cancel")
        .acting_as(&pending)
        .from("/account")
        .await
        .assert_redirect_to("/account");
    assert!(fresh(&member).await.two_factor_secret.is_none());

    app.post("/account/two-factor").acting_as(&member).await;
    let pending = fresh(&member).await;
    app.post("/account/two-factor/confirm")
        .acting_as(&pending)
        .form([("code", current_code(&pending).as_str())])
        .await;
    let enabled = fresh(&member).await;

    app.post("/account/two-factor/cancel")
        .acting_as(&enabled)
        .from("/account")
        .await
        .assert_redirect_to("/account");
    assert!(fresh(&member).await.has_enabled_two_factor());
}

#[laravel::test]
async fn keeping_the_same_email_keeps_it_verified(app: Application) {
    let member = member().await;

    app.post("/account/details")
        .acting_as(&member)
        .from("/account")
        .form([("name", "Mia M."), ("email", member.email.to_uppercase().as_str())])
        .await
        .assert_session_has("status", DETAILS_SAVED);

    let saved = fresh(&member).await;
    assert_eq!(saved.name, "Mia M.");
    assert!(saved.email_verified_at.is_some());
}

#[laravel::test]
async fn the_account_page_lists_the_members_passkeys(app: Application) {
    let member = member().await;
    create!(Passkey {
        user_id: member.id,
        name: "Work laptop",
        credential_id: "credential-1",
        credential: json!({}),
    })
    .await
    .unwrap();

    app.get("/account")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_see("Work laptop");
}

#[laravel::test]
async fn a_new_password_is_checked_live_before_the_current_one_is_asked_for(app: Application) {
    let member = member().await;
    let check = |password: &str, confirmation: &str| {
        app.post("/account/password")
            .acting_as(&member)
            .precognitive()
            .header("Precognition-Validate-Only", "password")
            .json(json!({ "current_password": "", "password": password, "password_confirmation": confirmation }))
    };

    check("short", "short")
        .await
        .assert_status(422)
        .assert_invalid(&["password"])
        .assert_valid(&["current_password"]);
    check("a-new-password", "a-new-password")
        .await
        .assert_successful_precognition();
}

#[laravel::test]
async fn a_new_password_needs_a_matching_confirmation(app: Application) {
    let member = member().await;

    app.post("/account/password")
        .acting_as(&member)
        .from("/account")
        .form([
            ("current_password", "password"),
            ("password", "a-long-new-password"),
            ("password_confirmation", "something-else"),
        ])
        .await
        .assert_invalid(&["password"]);

    assert!(hash::check("password", fresh(&member).await.password.as_str()).await);
}

#[laravel::test]
async fn the_account_lists_only_upcoming_confirmed_bookings_with_a_link_to_change_them(app: Application) {
    use app::models::{Booking, BookingStatus};
    use laravel::time::ToSpan;

    let member = member().await;
    let now = laravel::now().timestamp();
    let upcoming = create!(Booking::factory().starting(now + 48.hours(), 60) {
        user_id: Some(member.id),
        service_name: "Future coaching",
    })
    .await
    .unwrap();
    create!(Booking::factory().starting(now - 48.hours(), 60) {
        user_id: Some(member.id),
        service_name: "Past coaching",
    })
    .await
    .unwrap();
    let cancelled = create!(Booking::factory().starting(now + 72.hours(), 60) {
        user_id: Some(member.id),
        service_name: "Cancelled coaching",
        status: BookingStatus::Cancelled,
    })
    .await
    .unwrap();

    app.get("/account")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_see("Upcoming bookings")
        .assert_see("Future coaching")
        .assert_see(&format!("/booking/manage/{}", upcoming.manage_token))
        .assert_dont_see("Past coaching")
        .assert_dont_see("Cancelled coaching")
        .assert_dont_see(&format!("/booking/manage/{}", cancelled.manage_token));
}
