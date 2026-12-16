use std::collections::BTreeMap;

use app::models::{HasSlugs, HasTranslations, Page, Role, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { name: format!("A {key}") })
        .await
        .unwrap()
}

async fn about_page() {
    let page = Page::factory()
        .published()
        .state(|page, _| page.metadata(Some(json!({ "published_locales": ["en"] }))))
        .create()
        .await
        .unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), "About".to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();
}

fn impersonate_path(user: &User) -> String {
    format!("/admin/users/{}/impersonate", user.id)
}

#[laravel::test]
async fn an_admin_views_the_site_as_a_member_and_comes_back(app: Application) {
    about_page().await;
    let admin = user_with("admin").await;
    let member = user_with("member").await;

    let started = app.post(impersonate_path(&member)).acting_as(&admin).await;

    started.assert_redirect_to("/account").assert_authenticated_as(&member);

    app.get("/about")
        .with_cookies_from(&started)
        .await
        .assert_ok()
        .assert_see("Viewing the site as A member.")
        .assert_see("Back to the admin");

    let member_after = User::find(member.id).await.unwrap().unwrap();
    assert!(
        member_after.last_seen_at.is_none(),
        "visits as someone else are not their visits"
    );

    let mut remembered = User::find(member.id).await.unwrap().unwrap();
    update!(remembered {
        remember_token: Some(laravel::auth::RememberToken::from("member-remember-token"))
    })
    .await
    .unwrap();

    app.post("/impersonation/stop")
        .with_cookies_from(&started)
        .await
        .assert_redirect_to(format!("/admin/users/{}/edit", member.id))
        .assert_authenticated_as(&admin);
    let member_after = User::find(member.id).await.unwrap().unwrap();
    assert_eq!(
        member_after.remember_token.as_ref().map(|token| token.as_str()),
        Some("member-remember-token")
    );
}

#[laravel::test]
async fn logging_out_while_impersonating_returns_to_the_admin(app: Application) {
    let admin = user_with("admin").await;
    let member = user_with("member").await;
    let started = app.post(impersonate_path(&member)).acting_as(&admin).await;

    app.post("/logout")
        .with_cookies_from(&started)
        .await
        .assert_redirect_to(format!("/admin/users/{}/edit", member.id))
        .assert_authenticated_as(&admin);
}

#[laravel::test]
async fn a_disabled_impersonator_is_signed_out_instead(app: Application) {
    let mut admin = user_with("admin").await;
    let member = user_with("member").await;
    let started = app.post(impersonate_path(&member)).acting_as(&admin).await;

    update!(admin { active: false }).await.unwrap();

    app.post("/impersonation/stop")
        .with_cookies_from(&started)
        .await
        .assert_redirect_to("/login")
        .assert_guest();
}

#[laravel::test]
async fn only_user_editors_impersonate_active_members(app: Application) {
    let admin = user_with("admin").await;
    let editor = user_with("editor").await;
    let member = user_with("member").await;
    let mut disabled = user_with("member").await;
    update!(disabled { active: false }).await.unwrap();

    app.post(impersonate_path(&member))
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.post(impersonate_path(&editor))
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.post(impersonate_path(&disabled))
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.post(impersonate_path(&admin))
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.post("/admin/users/999999/impersonate")
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.post(impersonate_path(&member))
        .acting_as(&member)
        .await
        .assert_redirect_to("/");

    app.post("/impersonation/stop")
        .acting_as(&member)
        .await
        .assert_redirect_to("/account");
}

#[laravel::test]
async fn a_member_who_signed_in_themselves_sees_no_banner(app: Application) {
    about_page().await;
    let member = user_with("member").await;

    app.get("/about")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_dont_see("Viewing the site as")
        .assert_dont_see("Back to the admin");
}
