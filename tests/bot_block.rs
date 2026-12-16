use app::http::middleware::bot_block::{self, MONITOR_HEADER};
use app::models::Redirect;
use laravel::testing::prelude::*;

use crate::support;

const VISITOR: [u8; 4] = [8, 8, 8, 8];

fn guarded_app() -> Application {
    app::testing::configure()
        .with_env("LARAVEL_BOT_BLOCK_ENABLE", "true")
        .with_env("LARAVEL_BOT_BLOCK_MONITOR_KEY", "monitor-secret")
        .create()
}

#[laravel::test(app = guarded_app)]
async fn a_probe_blocks_the_visitor_for_ten_minutes(app: Application) {
    app.get("/robots.txt").with_ip(VISITOR).await.assert_ok();
    app.get("/wp-login.php").with_ip(VISITOR).await.assert_forbidden();
    app.get("/robots.txt").with_ip(VISITOR).await.assert_forbidden();
    app.get("/robots.txt").with_ip([1, 1, 1, 1]).await.assert_ok();

    app.travel(11.minutes());

    app.get("/robots.txt").with_ip(VISITOR).await.assert_ok();
}

#[laravel::test(app = guarded_app)]
async fn cloudflare_visitor_address_is_the_one_blocked(app: Application) {
    app.get("/xmlrpc")
        .header("cf-connecting-ip", "9.9.9.9")
        .await
        .assert_forbidden();

    app.get("/robots.txt")
        .header("cf-connecting-ip", "9.9.9.9")
        .await
        .assert_forbidden();
    app.get("/robots.txt").await.assert_ok();
}

#[laravel::test(app = guarded_app)]
async fn local_addresses_and_the_monitor_key_skip_every_check(app: Application) {
    app.get("/wp-admin/").with_ip([192, 168, 1, 5]).await.assert_not_found();
    app.get("/setup.php")
        .with_ip(VISITOR)
        .header(MONITOR_HEADER, "monitor-secret")
        .await
        .assert_not_found();
    app.get("/setup.php")
        .with_ip(VISITOR)
        .header(MONITOR_HEADER, "wrong")
        .await
        .assert_forbidden();
}

#[laravel::test(app = guarded_app)]
async fn a_saved_redirect_wins_over_the_blocker(app: Application) {
    Redirect::factory()
        .state(|redirect, _| {
            redirect
                .from("/wp-content/uploads/menu.pdf".to_owned())
                .to("/menu".to_owned())
        })
        .create()
        .await
        .unwrap();

    app.get("/wp-content/uploads/menu.pdf")
        .with_ip(VISITOR)
        .await
        .assert_redirect_to("http://localhost/menu");
    app.get("/wp-content/uploads/other.pdf")
        .with_ip(VISITOR)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn the_blocker_is_off_outside_production(app: Application) {
    app.get("/wp-login.php").with_ip(VISITOR).await.assert_not_found();
}

#[test]
fn probes_match_paths_case_insensitively_after_decoding() {
    for path in [
        "/index.PHP",
        "/cgi-bin/run.cgi",
        "/WP-Admin/setup",
        "/a/%2e%2e/b",
        "/xmlrpc",
        "/dump.sql",
    ] {
        assert!(bot_block::is_probe(path), "{path} should be a probe");
    }

    for path in ["/", "/about", "/blog/php-tips", "/media/photo.webp", "/admin/pages"] {
        assert!(!bot_block::is_probe(path), "{path} should pass");
    }
}

#[laravel::test(app = guarded_app)]
async fn a_block_is_logged_with_the_address_and_length(app: Application) {
    let logs = support::capture_logs();

    app.get("/wp-login.php").with_ip([8, 8, 4, 4]).await.assert_forbidden();

    assert_eq!(logs.lines_containing("Blocked IP 8.8.4.4 for 600 seconds").len(), 1);
}

#[laravel::test(app = guarded_app)]
async fn ipv6_visitors_are_blocked_unless_local_or_mapped_from_a_local_address(app: Application) {
    let public: [u16; 8] = [0x2001, 0x4860, 0, 0, 0, 0, 0, 0x8888];
    let mapped_local: [u16; 8] = [0, 0, 0, 0, 0, 0xffff, 0xc0a8, 0x0105];
    let unique_local: [u16; 8] = [0xfd00, 0, 0, 0, 0, 0, 0, 1];

    app.get("/wp-login.php").with_ip(public).await.assert_forbidden();
    app.get("/wp-login.php").with_ip(mapped_local).await.assert_not_found();
    app.get("/wp-login.php")
        .header("cf-connecting-ip", "::ffff:192.168.1.5")
        .await
        .assert_not_found();
    app.get("/wp-login.php")
        .header("cf-connecting-ip", "::ffff:8.8.4.4")
        .await
        .assert_forbidden();
    app.get("/wp-login.php").with_ip(unique_local).await.assert_not_found();
}
