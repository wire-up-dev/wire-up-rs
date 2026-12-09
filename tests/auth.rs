use app::http::handlers::auth::{FAILED, RESET_LINK_INVALID, RESET_LINK_SENT};
use std::collections::BTreeMap;

use app::models::{ContentStatus, HasSlugs, HasTranslations, Page, Role, User};
use app::services::settings;
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { password: "password" })
        .await
        .unwrap()
}

async fn member() -> User {
    create!(User::factory() { password: "password", active: true })
        .await
        .unwrap()
}

fn credentials<'a>(user: &'a User, password: &'a str) -> [(&'a str, &'a str); 2] {
    [("email", user.email.as_str()), ("password", password)]
}

#[laravel::test]
async fn the_login_page_uses_the_chosen_auth_layout(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_see("Log in to your account")
        .assert_see_html(r#"data-auth-layout="simple""#)
        .assert_see_html(r#"href="/forgot-password""#)
        .assert_dont_see("Sign up");

    for layout in ["card", "split", "split-card"] {
        settings::set([
            ("auth_layout".to_owned(), json!(layout)),
            ("allow_registration".to_owned(), json!(true)),
        ])
        .await
        .unwrap();

        let response = app.get("/login").await;

        response
            .assert_ok()
            .assert_see_html(&format!(r#"data-auth-layout="{layout}""#))
            .assert_see("Sign up");

        if layout != "card" {
            response.assert_see_html("&ldquo;");
        }
    }
}

#[laravel::test]
async fn staff_land_in_the_admin_and_members_on_the_home_page(app: Application) {
    let editor = user_with("editor").await;
    let member = member().await;

    app.post("/login")
        .form(credentials(&editor, "password"))
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated_as(&editor);

    app.post("/login")
        .form(credentials(&member, "password"))
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&member);
}

#[laravel::test]
async fn a_remembered_login_sets_the_remember_cookie(app: Application) {
    let member = member().await;

    let response = app
        .post("/login")
        .form([
            ("email", member.email.as_str()),
            ("password", "password"),
            ("remember", "1"),
        ])
        .await;

    response.assert_redirect_to("/").assert_authenticated_as(&member);

    let cookies = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect::<Vec<_>>();

    assert!(
        cookies.iter().any(|cookie| cookie.starts_with("remember_")),
        "{cookies:?}"
    );
}

#[laravel::test]
async fn a_login_returns_to_the_page_the_visitor_wanted(app: Application) {
    let page = Page::factory()
        .state(|page, _| {
            page.status(ContentStatus::Published)
                .published_at(Some(laravel::now() - 1.hours()))
                .metadata(Some(json!({ "members_only": true })))
        })
        .create()
        .await
        .unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "Members lounge".to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();
    let member = member().await;

    let visit = app.get("/members-lounge").await;

    visit.assert_redirect_to("/login");

    app.post("/login")
        .with_cookies_from(&visit)
        .form(credentials(&member, "password"))
        .await
        .assert_redirect_to("http://localhost/members-lounge");
}

#[laravel::test]
async fn wrong_credentials_and_disabled_accounts_are_refused(app: Application) {
    let member = member().await;
    let mut disabled = member_with_password("disabled@example.com").await;

    app.post("/login")
        .from("/login")
        .form(credentials(&member, "wrong-password"))
        .await
        .assert_redirect_to("/login")
        .assert_invalid_messages(&[("email", FAILED)])
        .assert_guest();

    update!(disabled { active: false }).await.unwrap();

    app.post("/login")
        .from("/login")
        .form(credentials(&disabled, "password"))
        .await
        .assert_invalid_messages(&[("email", FAILED)])
        .assert_guest();
}

async fn member_with_password(email: &str) -> User {
    create!(User::factory() { email: email, password: "password", active: true })
        .await
        .unwrap()
}

#[laravel::test]
async fn five_failed_logins_lock_the_email_for_a_while(app: Application) {
    let member = member().await;

    for _ in 0..5 {
        app.post("/login")
            .form(credentials(&member, "wrong-password"))
            .await
            .assert_invalid_messages(&[("email", FAILED)]);
    }

    let locked = app.post("/login").form(credentials(&member, "password")).await;

    locked
        .assert_invalid_messages(&[("email", "Too many attempts. Please try again in ")])
        .assert_guest();
}

#[laravel::test]
async fn staff_log_out_to_the_login_page_and_members_to_the_home_page(app: Application) {
    let editor = user_with("editor").await;
    let member = member().await;

    app.post("/logout")
        .acting_as(&editor)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.post("/logout")
        .acting_as(&member)
        .await
        .assert_redirect_to("/")
        .assert_guest();
}

#[laravel::test]
async fn signed_in_users_skip_the_guest_pages(app: Application) {
    let member = member().await;

    for path in ["/login", "/forgot-password", "/reset-password/token"] {
        app.get(path).acting_as(&member).await.assert_redirect();
    }
}

#[laravel::test]
async fn a_reset_link_never_reveals_whether_an_account_exists(app: Application) {
    let mail = mail::fake();
    let member = member().await;

    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_see("Email password reset link");

    for email in [member.email.as_str(), "nobody@example.com"] {
        app.post("/forgot-password")
            .from("/forgot-password")
            .form([("email", email)])
            .await
            .assert_redirect_to("/forgot-password")
            .assert_session_has("status", RESET_LINK_SENT);
    }

    assert_eq!(mail.queued::<ResetPasswordEmail>().len(), 1);
}

#[laravel::test]
async fn a_reset_link_sets_a_new_password(app: Application) {
    let mail = mail::fake();
    let member = member().await;

    app.post("/forgot-password")
        .form([("email", member.email.as_str())])
        .await;

    let token = mail.queued::<ResetPasswordEmail>()[0].mailable().token.clone();

    app.get(format!("/reset-password/{token}?email={}", member.email))
        .await
        .assert_ok()
        .assert_see_html(&format!(r#"value="{token}""#))
        .assert_see_html(&format!(r#"value="{}""#, member.email));

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", member.email.as_str()),
            ("password", "a-new-password"),
            ("password_confirmation", "a-new-password"),
        ])
        .await
        .assert_redirect_to("/login");

    app.post("/login")
        .form(credentials(&member, "a-new-password"))
        .await
        .assert_authenticated_as(&member);
}

#[laravel::test]
async fn an_expired_reset_link_explains_itself(app: Application) {
    let member = member().await;

    app.post("/reset-password")
        .form([
            ("token", "not-a-token"),
            ("email", member.email.as_str()),
            ("password", "a-new-password"),
            ("password_confirmation", "a-new-password"),
        ])
        .await
        .assert_invalid_messages(&[("email", RESET_LINK_INVALID)]);
}
