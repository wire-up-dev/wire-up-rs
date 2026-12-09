use app::http::handlers::auth::{FAILED, INVITATION_EXPIRED, RESET_LINK_INVALID, RESET_LINK_SENT};
use std::collections::BTreeMap;

use app::models::{ContentStatus, HasSlugs, HasTranslations, Page, Role, User};
use app::services::{invitations, settings};
use laravel::auth::{MustVerifyEmail, ResetPasswordEmail, VerificationEmail};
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
async fn split_layouts_show_the_auth_image_on_the_chosen_side(app: Application) {
    for layout in ["split", "split-card"] {
        settings::set([("auth_layout".to_owned(), json!(layout))])
            .await
            .unwrap();

        app.get("/login")
            .await
            .assert_ok()
            .assert_dont_see_html("images/auth.jpg")
            .assert_dont_see_html("md:order-last");

        settings::set([
            ("auth_image".to_owned(), json!({ "source": "images/auth.jpg" })),
            ("auth_image_side".to_owned(), json!("right")),
        ])
        .await
        .unwrap();

        app.get("/login")
            .await
            .assert_ok()
            .assert_see_html("images/auth.jpg")
            .assert_see_html("md:order-last");

        settings::set([
            ("auth_image".to_owned(), json!(null)),
            ("auth_image_side".to_owned(), json!("left")),
        ])
        .await
        .unwrap();
    }
}

#[laravel::test]
async fn auth_pages_keep_the_theme_but_not_the_site_custom_css(app: Application) {
    for layout in ["simple", "card", "split", "split-card"] {
        settings::set([
            ("auth_layout".to_owned(), json!(layout)),
            ("custom_css".to_owned(), json!("body { background-image: none; }")),
        ])
        .await
        .unwrap();

        app.get("/login")
            .await
            .assert_ok()
            .assert_see_html("--wire-body-bg")
            .assert_dont_see_html("background-image: none");
    }

    app.get("/").await.assert_see_html("background-image: none");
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

async fn open_registration(with_mail: bool) {
    let mut values = vec![("allow_registration".to_owned(), json!(true))];

    if with_mail {
        for (key, value) in [
            ("mail_host", "smtp.example.com"),
            ("mail_username", "mailer"),
            ("mail_password", "secret"),
            ("mail_from_address", "site@example.com"),
        ] {
            values.push((key.to_owned(), json!(value)));
        }
    }

    settings::set(values).await.unwrap();
}

fn sign_up(email: &str) -> [(&str, &str); 4] {
    [
        ("name", "Ada Lovelace"),
        ("email", email),
        ("password", "a-long-password"),
        ("password_confirmation", "a-long-password"),
    ]
}

#[laravel::test]
async fn registration_stays_closed_until_the_owner_opens_it(app: Application) {
    app.get("/register").await.assert_redirect_to("/login");
    app.post("/register")
        .form(sign_up("ada@example.com"))
        .await
        .assert_forbidden();

    assert!(
        User::query()
            .filter(User::email.eq("ada@example.com"))
            .first()
            .await
            .unwrap()
            .is_none()
    );
}

#[laravel::test]
async fn visitors_sign_up_as_members_and_get_a_verification_link(app: Application) {
    let mail = mail::fake();
    open_registration(true).await;

    app.get("/register").await.assert_ok().assert_see("Create an account");

    let response = app.post("/register").form(sign_up("Ada@Example.com")).await;
    let user = User::query()
        .filter(User::email.eq("ada@example.com"))
        .first()
        .await
        .unwrap()
        .unwrap();

    response.assert_redirect_to("/").assert_authenticated_as(&user);
    assert_eq!(user.assigned_role().await.unwrap().unwrap().key, "member");
    assert!(user.active);
    assert!(!user.has_verified_email());

    let url = mail.queued::<VerificationEmail>()[0].mailable().url.clone();

    app.get(url).acting_as(&user).await.assert_redirect_to("/?verified=1");

    assert!(User::find(user.id).await.unwrap().unwrap().has_verified_email());

    app.post("/register")
        .from("/register")
        .form(sign_up("ada@example.com"))
        .await
        .assert_invalid(&["email"]);
}

#[laravel::test]
async fn no_verification_link_is_sent_without_a_mail_provider(app: Application) {
    let mail = mail::fake();
    open_registration(false).await;

    app.post("/register")
        .form(sign_up("ada@example.com"))
        .await
        .assert_redirect_to("/");

    assert!(mail.queued::<VerificationEmail>().is_empty());
}

async fn invitee() -> User {
    create!(User::factory().unverified() {
        email: "new.editor@example.com",
        password: "a-placeholder-password",
        invited_at: laravel::now(),
    })
    .await
    .unwrap()
}

fn accept(user: &User, token: &str) -> [(&'static str, String); 4] {
    [
        ("token", token.to_owned()),
        ("email", user.email.clone()),
        ("password", "my-own-password".to_owned()),
        ("password_confirmation", "my-own-password".to_owned()),
    ]
}

#[laravel::test]
async fn an_invitation_link_sets_the_first_password(app: Application) {
    let invitee = invitee().await;
    let token = invitations::create(&invitee).await.unwrap().unwrap();

    assert!(invitations::create(&invitee).await.unwrap().is_none());

    app.post("/reset-password")
        .form(accept(&invitee, &token))
        .await
        .assert_redirect_to("/login");

    app.post("/login")
        .form(credentials(&invitee, "my-own-password"))
        .await
        .assert_authenticated_as(&invitee);

    app.post("/reset-password")
        .form(accept(&invitee, &token))
        .await
        .assert_invalid(&["email"]);
}

#[laravel::test]
async fn an_expired_invitation_says_who_to_ask(app: Application) {
    let invitee = invitee().await;

    app.post("/reset-password")
        .form(accept(&invitee, "not-a-token"))
        .await
        .assert_invalid_messages(&[("email", INVITATION_EXPIRED)]);
}

#[laravel::test]
async fn an_invitee_can_still_use_a_forgotten_password_link(app: Application) {
    let mail = mail::fake();
    let invitee = invitee().await;

    app.post("/forgot-password")
        .form([("email", invitee.email.as_str())])
        .await;

    let token = mail.queued::<ResetPasswordEmail>()[0].mailable().token.clone();

    app.post("/reset-password")
        .form(accept(&invitee, &token))
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn a_disabled_account_is_signed_out_on_its_next_request(app: Application) {
    let mut member = member().await;
    update!(member { active: false }).await.unwrap();

    app.get("/robots.txt")
        .acting_as(&member)
        .await
        .assert_redirect_to("/login")
        .assert_guest();
}

#[laravel::test]
async fn signed_in_requests_record_when_and_where_the_user_was_seen(app: Application) {
    let member = member().await;

    app.get("/robots.txt")
        .acting_as(&member)
        .header("user-agent", "Test Browser")
        .with_ip([203, 0, 113, 9])
        .await
        .assert_ok();

    let seen = User::find(member.id).await.unwrap().unwrap();

    assert!(seen.last_seen_at.is_some());
    assert_eq!(seen.user_agent.as_deref(), Some("Test Browser"));
    assert_eq!(seen.last_ip.map(|ip| ip.to_string()).as_deref(), Some("203.0.113.9"));
}
