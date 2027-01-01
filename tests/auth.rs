use app::http::handlers::auth::{FAILED, INVITATION_EXPIRED, RESET_LINK_INVALID, RESET_LINK_SENT};
use std::collections::BTreeMap;

use app::localization;
use app::models::{ContentStatus, HasSlugs, HasTranslations, Locale, Page, Role, User};
use app::services::account_emails::{EmailConfirmation, PasswordResetEmail};
use app::services::{invitations, settings, turnstile};
use laravel::auth::MustVerifyEmail;
use laravel::http::client;
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::ToSpan;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::{self, ipv6_neighbour};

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
async fn password_fields_have_a_button_that_shows_the_password(app: Application) {
    settings::set([("allow_registration".to_owned(), json!(true))])
        .await
        .unwrap();

    for (path, fields) in [("/login", 1), ("/register", 2), ("/reset-password/token", 2)] {
        let html = app.get(path).await.assert_ok().text();

        assert_eq!(html.matches("data-show-password").count(), fields, "{path}");
        assert_eq!(html.matches(r#"aria-label="Show password""#).count(), fields, "{path}");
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
async fn auth_pages_look_like_the_admin_on_every_site(app: Application) {
    for layout in ["simple", "card", "split", "split-card"] {
        settings::set([
            ("auth_layout".to_owned(), json!(layout)),
            ("custom_css".to_owned(), json!("body { background-image: none; }")),
            ("theme".to_owned(), json!("custom")),
            ("colors".to_owned(), json!({ "accent": "#00ff00" })),
        ])
        .await
        .unwrap();

        app.get("/login")
            .await
            .assert_ok()
            .assert_dont_see_html("--wire-body-bg")
            .assert_dont_see_html("#00ff00")
            .assert_dont_see_html("background-image: none");
    }

    app.get("/missing")
        .await
        .assert_see_html("background-image: none")
        .assert_see_html("#00ff00");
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
async fn addresses_in_one_ipv6_network_share_the_login_limit(app: Application) {
    let member = member().await;

    for host in 0..5 {
        app.post("/login")
            .with_ip(ipv6_neighbour(host))
            .form(credentials(&member, "wrong-password"))
            .await
            .assert_invalid_messages(&[("email", FAILED)]);
    }

    app.post("/login")
        .with_ip(ipv6_neighbour(5))
        .form(credentials(&member, "password"))
        .await
        .assert_invalid_messages(&[("email", "Too many attempts. Please try again in ")])
        .assert_guest();

    app.post("/login")
        .with_ip([0x2001, 0xdb8, 1, 3, 0, 0, 0, 1])
        .form(credentials(&member, "password"))
        .await
        .assert_authenticated_as(&member);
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

    let owner = user_with("owner").await;

    for path in ["/login", "/register", "/forgot-password", "/reset-password/token"] {
        app.get(path).acting_as(&member).await.assert_redirect_to("/");
        app.get(path).acting_as(&owner).await.assert_redirect_to("/admin");
    }
}

#[laravel::test]
async fn a_reset_link_never_reveals_whether_an_account_exists(app: Application) {
    connect_email().await;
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

    assert_eq!(mail.queued::<PasswordResetEmail>().len(), 1);
}

#[laravel::test]
async fn a_site_without_email_says_that_no_reset_link_can_arrive(app: Application) {
    let mail = mail::fake();
    let member = member().await;

    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_see("This site can’t send email yet")
        .assert_dont_see("Email password reset link");

    let response = app
        .post("/forgot-password")
        .from("/forgot-password")
        .form([("email", member.email.as_str())])
        .await;
    response.assert_redirect_to("/forgot-password");
    assert!(response.session("status").is_none());
    assert!(mail.queued::<PasswordResetEmail>().is_empty());
}

#[laravel::test]
async fn a_reset_link_that_cannot_be_emailed_still_answers_the_same_way(app: Application) {
    let logs = support::capture_logs();
    let closed_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    settings::set([
        ("mail_host".to_owned(), json!("127.0.0.1")),
        ("mail_port".to_owned(), json!(closed_port)),
        ("mail_username".to_owned(), json!("postmaster")),
        ("mail_password".to_owned(), json!("secret-12345678")),
        ("mail_from_address".to_owned(), json!("owner@acme.test")),
    ])
    .await
    .unwrap();
    let member = member().await;

    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", member.email.as_str())])
        .await
        .assert_redirect_to("/forgot-password")
        .assert_session_has("status", RESET_LINK_SENT);

    assert_eq!(logs.lines_containing("unable to send a password reset link").len(), 1);
}

#[laravel::test]
async fn a_reset_link_sets_a_new_password(app: Application) {
    connect_email().await;
    let mail = mail::fake();
    let member = member().await;

    app.post("/forgot-password")
        .form([("email", member.email.as_str())])
        .await;

    let token = mail.queued::<PasswordResetEmail>()[0].mailable().token.clone();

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

async fn connect_email() {
    settings::update([
        ("mail_host".to_owned(), json!("smtp.example.com")),
        ("mail_username".to_owned(), json!("mailer")),
        ("mail_password".to_owned(), json!("secret")),
        ("mail_from_address".to_owned(), json!("site@example.com")),
    ])
    .await
    .unwrap();
}

async fn with_french() {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
}

async fn open_registration() {
    settings::update([("allow_registration".to_owned(), json!(true))])
        .await
        .unwrap();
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
    open_registration().await;
    connect_email().await;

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

    let url = mail.queued::<EmailConfirmation>()[0].mailable().url.clone();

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
    open_registration().await;

    app.post("/register")
        .form(sign_up("ada@example.com"))
        .await
        .assert_redirect_to("/");

    assert!(mail.queued::<EmailConfirmation>().is_empty());
}

#[laravel::test]
async fn sign_ups_are_throttled_after_five_tries_even_when_they_fail(app: Application) {
    open_registration().await;

    for host in 0..5 {
        app.post("/register")
            .from("/register")
            .form([("email", "not-an-email")])
            .with_ip(ipv6_neighbour(host))
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/register")
        .from("/register")
        .form(sign_up("throttled@example.com"))
        .with_ip(ipv6_neighbour(5))
        .await
        .assert_invalid_messages(&[("email", "Too many attempts. Please try again in")]);
    assert!(
        User::query()
            .filter(User::email.eq("throttled@example.com"))
            .first()
            .await
            .unwrap()
            .is_none()
    );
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
async fn an_invitation_for_an_unknown_address_is_not_valid(_: Application) {
    let invitee = invitee().await;
    let token = invitations::create(&invitee).await.unwrap().unwrap();

    assert!(
        invitations::validate("someone.else@example.com", &token)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        invitations::validate(&invitee.email, &token)
            .await
            .unwrap()
            .map(|user| user.id),
        Some(invitee.id)
    );
}

#[laravel::test]
async fn an_invitation_that_cannot_be_emailed_can_be_sent_again_straight_away(_: Application) {
    let closed_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    settings::set([
        ("mail_host".to_owned(), json!("127.0.0.1")),
        ("mail_port".to_owned(), json!(closed_port)),
        ("mail_username".to_owned(), json!("postmaster")),
        ("mail_password".to_owned(), json!("secret-12345678")),
        ("mail_from_address".to_owned(), json!("owner@acme.test")),
    ])
    .await
    .unwrap();
    let inviter = create!(User::factory() { name: "Olive" }).await.unwrap();
    let mut invitee = invitee().await;
    let invited_at = User::find(invitee.id).await.unwrap().unwrap().invited_at;

    assert!(invitations::send(&inviter, &mut invitee).await.is_err());

    assert_eq!(User::find(invitee.id).await.unwrap().unwrap().invited_at, invited_at);
    assert!(invitations::create(&invitee).await.unwrap().is_some());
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
    connect_email().await;
    let mail = mail::fake();
    let invitee = invitee().await;

    app.post("/forgot-password")
        .form([("email", invitee.email.as_str())])
        .await;

    let token = mail.queued::<PasswordResetEmail>()[0].mailable().token.clone();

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
    app.get("/robots.txt")
        .acting_as(&member)
        .header("accept", "application/json")
        .await
        .assert_status(401)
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

async fn address_seen_behind_a_proxy(app: &Application) -> String {
    let member = member().await;

    app.get("/robots.txt")
        .acting_as(&member)
        .with_ip([172, 70, 1, 1])
        .header("x-forwarded-for", "203.0.113.9")
        .await
        .assert_ok();

    User::find(member.id)
        .await
        .unwrap()
        .unwrap()
        .last_ip
        .map(|ip| ip.to_string())
        .unwrap_or_default()
}

fn every_proxy_trusted() -> Application {
    app::testing::configure().with_env("TRUSTED_PROXIES", "*").create()
}

fn cloudflare_ranges_trusted() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "172.64.0.0/13, 104.16.0.0/13")
        .create()
}

#[laravel::test]
async fn forwarded_addresses_are_ignored_unless_the_proxy_is_trusted(app: Application) {
    assert_eq!(address_seen_behind_a_proxy(&app).await, "172.70.1.1");
}

#[laravel::test(app = every_proxy_trusted)]
async fn every_proxy_can_be_trusted(app: Application) {
    assert_eq!(address_seen_behind_a_proxy(&app).await, "203.0.113.9");
}

#[laravel::test(app = cloudflare_ranges_trusted)]
async fn listed_proxy_ranges_are_trusted(app: Application) {
    assert_eq!(address_seen_behind_a_proxy(&app).await, "203.0.113.9");
}

async fn connect_turnstile() {
    settings::set(vec![
        ("allow_registration".to_owned(), json!(true)),
        ("turnstile_site_key".to_owned(), json!("site-key")),
        ("turnstile_secret_key".to_owned(), json!("secret-key")),
    ])
    .await
    .unwrap();
}

#[laravel::test]
async fn turnstile_protects_signing_in_signing_up_and_resetting_a_password(app: Application) {
    connect_turnstile().await;
    connect_email().await;
    let _http = client::fake().with(turnstile::VERIFY_URL, |_: &laravel::http::client::Request| {
        client::response().json(json!({ "success": false }))
    });

    let pages: [(&str, Vec<(&str, &str)>); 3] = [
        ("/login", vec![("email", "new@example.com"), ("password", "secret")]),
        ("/register", sign_up("new@example.com").to_vec()),
        ("/forgot-password", vec![("email", "new@example.com")]),
    ];

    for (path, mut fields) in pages {
        app.get(path)
            .await
            .assert_ok()
            .assert_see_html(r#"data-turnstile data-sitekey="site-key""#);

        fields.push(("cf-turnstile-response", "bad-token"));
        app.post(path)
            .from(path)
            .form(fields)
            .await
            .assert_invalid_messages(&[("turnstile", "Please confirm you’re human and try again.")]);
    }
    assert!(
        User::query()
            .filter(User::email.eq("new@example.com"))
            .first()
            .await
            .unwrap()
            .is_none()
    );
}

#[laravel::test]
async fn signing_in_works_once_cloudflare_accepts_the_token(app: Application) {
    connect_turnstile().await;
    let member = member_with_password("member@example.com").await;
    let _http = client::fake().with(turnstile::VERIFY_URL, |_: &laravel::http::client::Request| {
        client::response().json(json!({ "success": true }))
    });

    app.post("/login")
        .form([
            ("email", "member@example.com"),
            ("password", "password"),
            ("cf-turnstile-response", "good-token"),
        ])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&member);
}

fn unreadable_proxies() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "not a network")
        .create()
}

#[laravel::test(app = unreadable_proxies)]
async fn an_unreadable_proxy_list_trusts_only_this_machine(app: Application) {
    assert_eq!(address_seen_behind_a_proxy(&app).await, "172.70.1.1");

    let member = member().await;
    app.get("/robots.txt")
        .acting_as(&member)
        .with_ip([127, 0, 0, 1])
        .header("x-forwarded-for", "203.0.113.9")
        .await
        .assert_ok();

    assert_eq!(
        User::find(member.id)
            .await
            .unwrap()
            .unwrap()
            .last_ip
            .map(|ip| ip.to_string()),
        Some("203.0.113.9".to_owned())
    );
}

#[laravel::test]
async fn a_successful_login_clears_earlier_failures(app: Application) {
    let member = member().await;

    for _ in 0..2 {
        for _ in 0..4 {
            app.post("/login")
                .form(credentials(&member, "wrong-password"))
                .await
                .assert_invalid_messages(&[("email", FAILED)]);
        }

        app.post("/login")
            .form(credentials(&member, "password"))
            .await
            .assert_authenticated_as(&member);
    }
}

#[laravel::test]
async fn a_locked_email_leaves_other_accounts_free_to_sign_in(app: Application) {
    let locked = member_with_password("locked@example.com").await;
    let other = member_with_password("other@example.com").await;

    for _ in 0..5 {
        app.post("/login").form(credentials(&locked, "wrong-password")).await;
    }

    app.post("/login")
        .form(credentials(&locked, "password"))
        .await
        .assert_invalid_messages(&[("email", "Too many attempts. Please try again in ")]);
    app.post("/login")
        .form(credentials(&other, "password"))
        .await
        .assert_authenticated_as(&other);
}

#[laravel::test]
async fn reset_and_sign_up_forms_need_every_field_and_a_matching_confirmation(app: Application) {
    open_registration().await;
    let mismatched = [
        ("password", "a-long-password"),
        ("password_confirmation", "another-password"),
    ];

    app.post("/reset-password")
        .from("/reset-password/token")
        .form([("token", ""), ("email", ""), ("password", "")])
        .await
        .assert_invalid(&["token", "email", "password"]);
    app.post("/reset-password")
        .form(
            [
                [("token", "token"), ("email", "ada@example.com")].as_slice(),
                &mismatched,
            ]
            .concat(),
        )
        .await
        .assert_invalid(&["password"]);
    app.post("/reset-password")
        .form([
            ("token", "token"),
            ("email", "ada@example.com"),
            ("password", "a-long-password"),
        ])
        .await
        .assert_invalid(&["password"]);

    app.post("/register")
        .from("/register")
        .form([("name", ""), ("email", ""), ("password", "")])
        .await
        .assert_invalid(&["name", "email", "password"]);
    app.post("/register")
        .form([[("name", "Ada"), ("email", "not-an-email")].as_slice(), &mismatched].concat())
        .await
        .assert_invalid(&["email", "password"]);
    app.post("/register")
        .form([
            ("name", "Ada"),
            ("email", "ada@example.com"),
            ("password", "a-long-password"),
        ])
        .await
        .assert_invalid(&["password"]);

    assert_eq!(User::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn a_reset_for_an_unknown_email_is_refused(app: Application) {
    app.post("/reset-password")
        .form([
            ("token", "some-token"),
            ("email", "nobody@example.com"),
            ("password", "a-new-password"),
            ("password_confirmation", "a-new-password"),
        ])
        .await
        .assert_invalid_messages(&[("email", RESET_LINK_INVALID)]);
}

#[laravel::test]
async fn reset_links_and_resets_pause_after_five_tries(app: Application) {
    connect_email().await;
    let _mail = mail::fake();
    let member = member().await;

    for host in 0..5 {
        app.post("/forgot-password")
            .form([("email", member.email.as_str())])
            .with_ip(ipv6_neighbour(host))
            .await
            .assert_session_has("status", RESET_LINK_SENT);
    }
    app.post("/forgot-password")
        .form([("email", member.email.as_str())])
        .with_ip(ipv6_neighbour(5))
        .await
        .assert_invalid_messages(&[("email", "Too many attempts. Please try again in ")]);

    let attempt = [
        ("token", "not-a-token"),
        ("email", member.email.as_str()),
        ("password", "a-new-password"),
        ("password_confirmation", "a-new-password"),
    ];
    for host in 0..5 {
        app.post("/reset-password")
            .form(attempt)
            .with_ip(ipv6_neighbour(host))
            .await
            .assert_invalid_messages(&[("email", RESET_LINK_INVALID)]);
    }
    app.post("/reset-password")
        .form(attempt)
        .with_ip(ipv6_neighbour(5))
        .await
        .assert_invalid_messages(&[("email", "Too many attempts. Please try again in ")]);
}

#[laravel::test]
async fn a_password_reset_signs_out_remembered_devices(app: Application) {
    connect_email().await;
    let mail = mail::fake();
    let member = member().await;
    let remembered = app
        .post("/login")
        .form([
            ("email", member.email.as_str()),
            ("password", "password"),
            ("remember", "1"),
        ])
        .await;
    let remember_cookie = remembered
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|cookie| cookie.starts_with("remember_"))
        .and_then(|cookie| cookie.split(';').next())
        .unwrap()
        .to_owned();

    app.get("/account")
        .header("cookie", remember_cookie.as_str())
        .await
        .assert_ok()
        .assert_authenticated_as(&member);

    app.post("/forgot-password")
        .form([("email", member.email.as_str())])
        .await;
    let token = mail.queued::<PasswordResetEmail>()[0].mailable().token.clone();
    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", member.email.as_str()),
            ("password", "a-new-password"),
            ("password_confirmation", "a-new-password"),
        ])
        .await
        .assert_redirect_to("/login");

    app.get("/account")
        .header("cookie", remember_cookie.as_str())
        .await
        .assert_redirect_to("/login")
        .assert_guest();
}

#[laravel::test]
async fn an_invitation_link_lasts_a_week(app: Application) {
    let invitee = invitee().await;
    let token = invitations::create(&invitee).await.unwrap().unwrap();

    app.travel(6.days());

    app.post("/reset-password")
        .form(accept(&invitee, &token))
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn an_invitation_link_expires_after_a_week(app: Application) {
    let invitee = invitee().await;
    let token = invitations::create(&invitee).await.unwrap().unwrap();

    app.travel(169.hours());

    app.post("/reset-password")
        .form(accept(&invitee, &token))
        .await
        .assert_invalid_messages(&[("email", INVITATION_EXPIRED)]);
}

#[laravel::test]
async fn someone_who_has_signed_in_gets_the_usual_one_hour_reset_link(app: Application) {
    connect_email().await;
    let mail = mail::fake();
    let mut invitee = invitee().await;
    update!(invitee {
        last_seen_at: Some(laravel::now().datetime())
    })
    .await
    .unwrap();

    app.post("/forgot-password")
        .form([("email", invitee.email.as_str())])
        .await;
    let token = mail.queued::<PasswordResetEmail>()[0].mailable().token.clone();

    app.travel(61.minutes());

    app.post("/reset-password")
        .form(accept(&invitee, &token))
        .await
        .assert_invalid_messages(&[("email", RESET_LINK_INVALID)]);
}

#[laravel::test]
async fn verification_links_send_staff_to_the_admin_work_twice_and_refuse_tampering(app: Application) {
    let mail = mail::fake();
    let role = Role::preset("editor").await.unwrap();
    let editor = User::factory().role(&role).unverified().create().await.unwrap();
    let member = create!(User::factory().unverified() { active: true }).await.unwrap();

    for (user, landing) in [(&editor, "/admin?verified=1"), (&member, "/?verified=1")] {
        app.post("/account/verification").acting_as(user).await;
        let url = mail
            .queued::<EmailConfirmation>()
            .into_iter()
            .map(|queued| queued.mailable().url.clone())
            .last()
            .unwrap();

        app.get(url.replace("signature=", "signature=0"))
            .acting_as(user)
            .await
            .assert_forbidden();
        assert!(!User::find(user.id).await.unwrap().unwrap().has_verified_email());

        app.get(&url).acting_as(user).await.assert_redirect_to(landing);
        app.get(&url).acting_as(user).await.assert_redirect_to(landing);
        assert!(User::find(user.id).await.unwrap().unwrap().has_verified_email());
    }
}

#[laravel::test]
async fn an_account_needs_an_address_that_mail_can_reach(app: Application) {
    open_registration().await;
    let owner = user_with("owner").await;
    let member = member().await;
    let member_edit = format!("/admin/users/{}", member.id);
    let role_id = owner.role_id.unwrap();
    let message = "Enter a valid email address, such as name@example.com.";

    app.post("/register")
        .form(sign_up("tess@lindenoak"))
        .await
        .assert_invalid_messages(&[("email", message)]);
    app.post("/account/details")
        .form([("name", "Tess"), ("email", "tess@lindenoak")])
        .acting_as(&member)
        .await
        .assert_invalid_messages(&[("email", message)]);
    app.post("/admin/account")
        .form([("name", "Tess"), ("email", "tess@lindenoak")])
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("email", message)]);

    let person = |email: &str| json!({ "name": "Tess", "email": email, "role_id": role_id, "active": true });
    app.post("/admin/users")
        .json(person("tess@lindenoak"))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("email", message)]);
    app.put(member_edit)
        .json(person("tess@lindenoak"))
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("email", message)]);
    app.post("/admin/users")
        .json(person("tess@mail.lindenoak.co.uk"))
        .acting_as(&owner)
        .await
        .assert_valid(&[]);
}

#[laravel::test]
async fn account_emails_and_errors_use_the_site_name_and_the_visitors_language(app: Application) {
    connect_email().await;
    with_french().await;
    settings::update([
        ("title".to_owned(), json!({ "en": "Linden & Oak" })),
        (
            "ui_translations".to_owned(),
            json!({ "fr": {
                "Reset your password": "Changez votre mot de passe",
                "We received a request to reset the password for your :app account. Use the button below to choose a new password.": "Une demande concerne votre compte :app.",
                "All rights reserved.": "Tous droits réservés.",
                "The passwords don’t match.": "Les mots de passe sont différents.",
                "Use at least :min characters.": "Utilisez au moins :min caractères.",
            } }),
        ),
    ])
    .await
    .unwrap();
    let mail = mail::fake();
    let member = member().await;

    app.post("/fr/forgot-password")
        .form([("email", member.email.as_str())])
        .await;

    let sent = mail.queued::<PasswordResetEmail>();
    assert_eq!(sent[0].subject(), "Changez votre mot de passe");
    let html = sent[0].html().unwrap();
    assert!(
        html.contains("Une demande concerne votre compte Linden &amp; Oak."),
        "{html}"
    );
    assert!(html.contains("Tous droits réservés."), "{html}");
    let token = sent[0].mailable().token.clone();
    assert!(sent[0].mailable().url.contains("/fr/reset-password/"));

    for (password, confirmation, error) in [
        ("", "", "Enter a new password."),
        ("short", "short", "Utilisez au moins 8 caractères."),
        ("correct-horse", "battery-staple", "Les mots de passe sont différents."),
    ] {
        let page = format!("/fr/reset-password/{token}?email={}", member.email);
        app.post("/fr/reset-password")
            .from(&page)
            .follow_redirects()
            .form([
                ("token", token.as_str()),
                ("email", member.email.as_str()),
                ("password", password),
                ("password_confirmation", confirmation),
            ])
            .await
            .assert_ok()
            .assert_see(error);
    }
}

#[laravel::test]
async fn sign_in_pages_keep_the_visitors_language(app: Application) {
    with_french().await;
    open_registration().await;
    connect_email().await;
    let member = member().await;

    app.get("/fr/login")
        .await
        .assert_ok()
        .assert_see_html(r#"<form method="POST" action="/fr/login""#)
        .assert_see_html(r#"action="/fr/passkeys/sign-in""#)
        .assert_see_html(r#"href="/fr/forgot-password""#)
        .assert_see_html(r#"href="/fr/register""#)
        .assert_see_html(r#"<a href="/fr""#);
    app.get("/login")
        .await
        .assert_ok()
        .assert_see_html(r#"<form method="POST" action="/login""#)
        .assert_see_html(r#"<a href="/""#);
    app.get("/fr/account")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_see_html(r#"action="/fr/account/details""#)
        .assert_see_html(r#"action="/fr/account/delete""#)
        .assert_see_html(r#"action="/fr/logout""#);

    app.post("/fr/login")
        .form(credentials(&member, "password"))
        .await
        .assert_redirect_to("/fr");
    app.get("/fr/login").acting_as(&member).await.assert_redirect_to("/fr");
    app.post("/fr/logout")
        .acting_as(&member)
        .await
        .assert_redirect_to("/fr");

    let mail = mail::fake();
    app.post("/fr/register")
        .form(sign_up("camille@example.com"))
        .await
        .assert_redirect_to("/fr");
    let user = User::query()
        .filter(User::email.eq("camille@example.com"))
        .first()
        .await
        .unwrap()
        .unwrap();
    let url = mail.queued::<EmailConfirmation>()[0].mailable().url.clone();
    assert!(url.contains("/fr/verify-email/"), "{url}");
    app.get(url).acting_as(&user).await.assert_redirect_to("/fr?verified=1");
}

#[laravel::test]
async fn a_signed_out_visitor_returns_to_the_same_page_in_their_language(app: Application) {
    with_french().await;
    let member = member().await;

    let guest = app.get("/fr/account").await;
    guest.assert_redirect_to("/fr/login");
    guest.assert_session_has("url.intended", "http://localhost/fr/account");

    app.post("/fr/login")
        .with_session(json!({ "url.intended": "http://localhost/fr/account" }))
        .form(credentials(&member, "password"))
        .await
        .assert_redirect_to("http://localhost/fr/account");
    app.get("/fr/two-factor-challenge")
        .await
        .assert_redirect_to("/fr/login");
    app.get("/account").await.assert_redirect_to("/login");
}
