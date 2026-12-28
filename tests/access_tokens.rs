use app::http::handlers::passkeys::PASSWORD_INCORRECT;
use app::http::middleware::mcp_token::{INVALID, TOO_MANY};
use app::models::{AccessToken, Role, User};
use app::services::access_tokens::{self, TokenAccess};
use app::services::settings;
use laravel::http::Method;
use laravel::model::{create, update};
use laravel::prelude::ToSpan;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::ipv6_neighbour;

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { password: "password" })
        .await
        .unwrap()
}

async fn remote_mcp(enabled: bool) {
    settings::set([("remote_mcp_enabled".to_owned(), json!(enabled))])
        .await
        .unwrap();
}

async fn token_for(user: &User) -> String {
    access_tokens::create(user, "Agent", TokenAccess::Edit, 30)
        .await
        .unwrap()
        .1
}

fn form<'a>(password: &'a str, access: &'a str, days: &'a str) -> [(&'a str, &'a str); 4] {
    [
        ("name", " Laptop agent "),
        ("access", access),
        ("days", days),
        ("password", password),
    ]
}

#[laravel::test]
async fn staff_with_the_mcp_ability_make_tokens_with_their_password(app: Application) {
    let admin = user_with("admin").await;
    let editor = user_with("editor").await;

    app.post("/admin/account/tokens")
        .acting_as(&editor)
        .form(form("password", "edit", "90"))
        .await
        .assert_forbidden();

    app.post("/admin/account/tokens")
        .acting_as(&admin)
        .from("/admin/account/security")
        .form(form("wrong", "owner", "7"))
        .await
        .assert_invalid_messages(&[("access", "The selected access is invalid.")]);
    app.post("/admin/account/tokens")
        .acting_as(&admin)
        .from("/admin/account/security")
        .form(form("wrong", "edit", "7"))
        .await
        .assert_invalid_messages(&[("days", "The selected expiry is invalid.")]);
    app.post("/admin/account/tokens")
        .acting_as(&admin)
        .from("/admin/account/security")
        .form(form("wrong", "edit", "90"))
        .await
        .assert_invalid_messages(&[("password", PASSWORD_INCORRECT)]);
    assert_eq!(AccessToken::query().count().await.unwrap(), 0);

    let created = app
        .post("/admin/account/tokens")
        .acting_as(&admin)
        .form(form("password", "full", "365"))
        .await;

    created
        .assert_status(201)
        .assert_json_path("name", "Laptop agent")
        .assert_json_path("access", "full");

    let body = created.json();
    let plain_text = body["token"].as_str().unwrap();
    let token = AccessToken::query().first().await.unwrap().unwrap();

    assert!(plain_text.starts_with("wu_") && plain_text.len() == 51, "{plain_text}");
    assert_eq!(token.token_hash, access_tokens::hash(plain_text));
    assert_eq!(token.level(), TokenAccess::Full);
    assert!(token.expires_at > (laravel::now() + 364.days()).into());
    assert!(
        body["command"]
            .as_str()
            .unwrap()
            .contains(&format!("/mcp --header \"Authorization: Bearer {plain_text}\""))
    );
}

#[laravel::test]
async fn the_mcp_route_takes_a_valid_staff_token(app: Application) {
    let admin = user_with("admin").await;
    let plain_text = token_for(&admin).await;
    let bearer = format!("Bearer {plain_text}");

    app.post("/mcp")
        .header("authorization", &bearer)
        .await
        .assert_not_found();

    remote_mcp(true).await;

    app.post("/mcp")
        .await
        .assert_status(401)
        .assert_json_path("error", INVALID);
    app.post("/mcp")
        .header("authorization", "Bearer wu_not-a-real-token")
        .await
        .assert_status(401);
    app.post("/mcp")
        .header(
            "authorization",
            format!("Bearer {}", plain_text.trim_start_matches("wu_")),
        )
        .await
        .assert_status(401)
        .assert_json_path("error", INVALID);

    app.post("/mcp")
        .header("authorization", &bearer)
        .await
        .assert_status(501)
        .assert_json_path("user", admin.id)
        .assert_json_path("access", "edit");

    let token = AccessToken::query().first().await.unwrap().unwrap();
    assert!(token.last_used_at.is_some());
}

#[laravel::test]
async fn expired_member_and_disabled_tokens_are_refused(app: Application) {
    remote_mcp(true).await;
    let mut admin = user_with("admin").await;
    let member = user_with("member").await;
    let member_token = token_for(&member).await;
    let expired_token = token_for(&admin).await;
    let mut expired = access_tokens::find_by_plain_text(&expired_token)
        .await
        .unwrap()
        .unwrap();
    update!(expired {
        expires_at: laravel::now() - 1.seconds()
    })
    .await
    .unwrap();
    let admin_token = token_for(&admin).await;

    for token in [&member_token, &expired_token] {
        app.post("/mcp")
            .header("authorization", format!("Bearer {token}"))
            .await
            .assert_status(401);
    }

    update!(admin { active: false }).await.unwrap();

    app.request(Method::GET, "/mcp")
        .header("authorization", format!("Bearer {admin_token}"))
        .await
        .assert_status(401);
}

#[laravel::test]
async fn twenty_bad_tokens_a_minute_are_throttled(app: Application) {
    app.freeze_time();
    remote_mcp(true).await;

    for host in 0..20 {
        app.post("/mcp")
            .header("authorization", "Bearer wu_guess")
            .with_ip(ipv6_neighbour(host))
            .await
            .assert_status(401);
    }

    app.post("/mcp")
        .header("authorization", "Bearer wu_guess")
        .with_ip(ipv6_neighbour(20))
        .await
        .assert_status(429)
        .assert_header_present("retry-after")
        .assert_json_path_where::<String>("error", |error| error.starts_with(&TOO_MANY[..20]));
}

#[laravel::test]
async fn people_revoke_only_their_own_tokens(app: Application) {
    let admin = user_with("admin").await;
    let other = user_with("admin").await;
    token_for(&admin).await;
    let token = AccessToken::query().first().await.unwrap().unwrap();
    let path = format!("/admin/account/tokens/{}", token.id);

    app.request(Method::DELETE, &path)
        .acting_as(&other)
        .await
        .assert_not_found();
    app.request(Method::DELETE, &path)
        .acting_as(&admin)
        .from("/admin/account/security")
        .await
        .assert_redirect_to("/admin/account/security");

    assert_eq!(AccessToken::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn a_token_needs_a_name(app: Application) {
    remote_mcp(true).await;
    let admin = user_with("admin").await;

    app.post("/admin/account/tokens")
        .acting_as(&admin)
        .from("/admin/account/security")
        .form([
            ("name", "   "),
            ("access", "edit"),
            ("days", "30"),
            ("password", "password"),
        ])
        .await
        .assert_invalid_messages(&[("name", "The name field is required.")]);
    assert_eq!(AccessToken::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn each_token_gets_a_hundred_and_twenty_requests_a_minute(app: Application) {
    app.freeze_time();
    remote_mcp(true).await;
    let admin = user_with("admin").await;
    let plain_text = token_for(&admin).await;
    let token = AccessToken::query().first().await.unwrap().unwrap();
    let limit = laravel::rate_limit::Limit::per_minute(120);
    for _ in 0..120 {
        laravel::rate_limit::hit(&format!("mcp-token:{}", token.id), limit)
            .await
            .unwrap();
    }

    app.post("/mcp")
        .header("authorization", format!("Bearer {plain_text}"))
        .await
        .assert_status(429)
        .assert_header_present("retry-after");
    assert_eq!(AccessToken::find(token.id).await.unwrap().unwrap().last_used_at, None);
}

#[laravel::test]
async fn last_use_is_recorded_at_most_once_a_minute(app: Application) {
    remote_mcp(true).await;
    let admin = user_with("admin").await;
    let bearer = format!("Bearer {}", token_for(&admin).await);
    let used = async || {
        AccessToken::query()
            .first()
            .await
            .unwrap()
            .unwrap()
            .last_used_at
            .unwrap()
    };

    app.post("/mcp")
        .header("authorization", &bearer)
        .await
        .assert_status(501);
    let first = used().await;
    app.travel(30.seconds());
    app.post("/mcp")
        .header("authorization", &bearer)
        .await
        .assert_status(501);
    assert_eq!(used().await, first);

    app.travel(31.seconds());
    app.post("/mcp")
        .header("authorization", &bearer)
        .await
        .assert_status(501);
    assert!(used().await > first);
}
