use app::jobs::RunSystemUpdate;
use app::models::{ErrorLog, Role, User};
use app::services::settings;
use app::services::site_settings::SiteSettings;
use app::services::updates::{self, CHECKSUMS, SIGNATURE};
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const RELEASES: &str = "https://api.github.com/repos/wire-up-dev/wire-up-rs/releases*";

async fn owner() -> User {
    let role = Role::preset("owner").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn editor() -> User {
    let role = Role::preset("editor").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn release(tag: &str, body: &str, assets: &[&str]) -> Value {
    json!({
        "tag_name": tag,
        "body": body,
        "draft": false,
        "prerelease": false,
        "assets": assets.iter().map(|name| json!({ "name": name })).collect::<Vec<_>>(),
    })
}

fn releases_fake(status: u16) -> HttpFake {
    let archive = updates::archive_name();
    let complete = [archive.as_str(), CHECKSUMS, SIGNATURE];
    let releases = json!([
        release("v99.0.0", "- Still building", &[CHECKSUMS]),
        { "tag_name": "v100.0.0", "draft": true, "assets": [] },
        { "tag_name": "v101.0.0-beta.1", "prerelease": true, "assets": [] },
        release("v98.0.0", "- Older change", &complete),
        release("v98.1.0", "## Changes\r\n\r\n- Faster pages\r\n* Fixed menus\r\n", &complete),
        release("v0.0.1", "- Ancient", &complete),
    ]);

    client::fake()
        .with(RELEASES, move |_: &Request| {
            if status == 200 {
                client::response().status(200).json(releases.clone())
            } else {
                client::response().status(status).body("rate limited")
            }
        })
        .prevent_stray_requests()
}

async fn props(app: &Application, user: &User, url: &str) -> Value {
    let page = app.get(url).acting_as(user).await;

    serde_json::to_value(&page.assert_inertia().page().props).unwrap()
}

#[test]
fn versions_compare_by_number_and_notes_drop_headings_and_bullets() {
    assert_eq!(updates::parse_version("v1.12.3"), Some((1, 12, 3)));
    assert_eq!(updates::parse_version("1.2.3"), None);
    assert_eq!(updates::parse_version("v1.2.3-beta.1"), None);
    assert!(updates::is_newer("v0.10.0", "v0.9.6"));
    assert!(!updates::is_newer("v0.9.6", "v0.9.6"));
    assert!(!updates::is_newer("latest", "v0.9.6"));
    assert_eq!(
        updates::note_lines("## Added\n\n- One\n  * Two\n\nThree\n"),
        ["One", "Two", "Three"]
    );
}

#[laravel::test]
async fn a_check_offers_the_newest_release_with_files_and_lists_its_notes(app: Application) {
    let http = releases_fake(200);
    let owner = owner().await;
    let before = props(&app, &owner, "/admin/pages").await;
    assert_eq!(before["admin"]["update_available"], false);

    let checked = app.post("/admin/settings/updates/check").acting_as(&owner).await;
    assert_eq!(checked.session("toast").unwrap()["text"], "Checked for updates.");
    assert_eq!(http.sent()[0].header("user-agent"), Some("Wire Up"));

    let page = props(&app, &owner, "/admin/settings/updates").await;
    assert_eq!(page["current"], updates::current_version());
    assert_eq!(page["available"], "v98.1.0");
    assert_eq!(page["held_back"], "v99.0.0");
    assert_eq!(
        page["notes"],
        json!([
            { "version": "v98.1.0", "notes": ["Faster pages", "Fixed menus"] },
            { "version": "v98.0.0", "notes": ["Older change"] },
        ])
    );
    assert!(page["checked_at"].is_string());
    assert_eq!(page["can_edit"], true);

    let dashboard = props(&app, &owner, "/admin").await;
    assert_eq!(dashboard["update_available"], "v98.1.0");
    assert_eq!(dashboard["admin"]["update_available"], true);
    let system = dashboard["admin"]["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|section| section["key"] == "system")
        .unwrap()
        .clone();
    assert_eq!(system["badge"], 1);
    assert_eq!(system["tabs"][0]["badge"], 1);
    assert_eq!(system["tabs"][1]["badge"], Value::Null);

    let editor = editor().await;
    let editor_dashboard = props(&app, &editor, "/admin").await;
    assert_eq!(editor_dashboard["update_available"], Value::Null);
    assert_eq!(editor_dashboard["admin"]["update_available"], false);
}

#[laravel::test]
async fn a_failed_check_says_so_and_keeps_the_last_answer(app: Application) {
    let owner = owner().await;
    let _http = releases_fake(200);
    updates::check().await;

    let _http = releases_fake(403);
    let checked = app.post("/admin/settings/updates/check").acting_as(&owner).await;
    assert_eq!(
        checked.session("toast").unwrap()["text"],
        "Couldn’t reach the release server. Check that this server can connect to GitHub."
    );
    assert_eq!(updates::available().await.as_deref(), Some("v98.1.0"));

    app.command("wireup:check").await.assert_successful();
}

#[laravel::test]
async fn automatic_updates_and_finished_states_are_saved_from_the_tab(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/updates/auto")
        .acting_as(&owner)
        .json(json!({ "enabled": true }))
        .await
        .assert_redirect();
    assert!(SiteSettings::current().await.unwrap().flag("auto_update", false));

    updates::write_state("finished", "v98.1.0", None, None, false, None)
        .await
        .unwrap();
    assert_eq!(
        props(&app, &owner, "/admin/settings/updates").await["state"]["status"],
        "finished"
    );
    app.delete("/admin/settings/updates/state")
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(updates::state().await.status, "idle");

    settings::update([("auto_update".to_owned(), json!(false))])
        .await
        .unwrap();
    assert_eq!(
        props(&app, &owner, "/admin/settings/updates").await["auto_update"],
        false
    );
}

#[laravel::test]
async fn update_now_queues_the_offered_release_once(app: Application) {
    let _http = releases_fake(200);
    let queue = queue::fake();
    let owner = owner().await;
    updates::check().await;

    app.post("/admin/settings/updates/run")
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert_eq!(updates::state().await.status, "pending");
    assert_eq!(updates::state().await.tag.as_deref(), Some("v98.1.0"));
    queue.assert_pushed_where::<RunSystemUpdate>(|job| job.tag == "v98.1.0");

    app.post("/admin/settings/updates/run")
        .acting_as(&owner)
        .await
        .assert_redirect();
    queue.assert_pushed_times::<RunSystemUpdate>(1);
}

#[laravel::test]
async fn the_nightly_check_queues_an_update_only_when_automatic_updates_are_on(app: Application) {
    let _http = releases_fake(200);
    let queue = queue::fake();

    app.command("wireup:check").await.assert_successful();
    queue.assert_pushed_times::<RunSystemUpdate>(0);

    settings::update([("auto_update".to_owned(), json!(true))])
        .await
        .unwrap();
    app.command("wireup:check").await.assert_successful();
    queue.assert_pushed_where::<RunSystemUpdate>(|job| job.tag == "v98.1.0");
}

#[laravel::test]
async fn with_no_releases_the_check_warns_and_the_update_command_refuses(app: Application) {
    let _http = client::fake()
        .with(RELEASES, |_: &Request| client::response().status(200).json(json!([])))
        .prevent_stray_requests();

    app.command("wireup:check")
        .await
        .assert_successful()
        .assert_output_contains("unknown")
        .assert_error_output_contains("No release tags found.");
    app.command("wireup:update")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("No release tag to install.");
    assert_eq!(updates::state().await.status, "idle");
}

#[laravel::test]
async fn the_update_command_refuses_when_github_cannot_be_reached(app: Application) {
    let _http = releases_fake(503);

    app.command("wireup:update")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("No release tag to install.");
}

#[laravel::test]
async fn the_check_reports_an_available_update_or_being_up_to_date(app: Application) {
    let _http = releases_fake(200);

    app.command("wireup:check")
        .await
        .assert_successful()
        .assert_output_contains("Latest version   v98.1.0")
        .assert_error_output_contains("Update available: v98.1.0.")
        .assert_output_contains("v99.0.0 is out and will be offered once its files are ready.");
}

async fn reported_alerts() -> Vec<String> {
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    ErrorLog::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|log| log.message)
        .filter(|message| message.contains("came out more than a day ago"))
        .collect()
}

#[laravel::test]
async fn a_release_held_back_for_over_a_day_alerts_the_developer(app: Application) {
    let _http = releases_fake(200);

    updates::check().await;
    app.travel(23.hours());
    updates::check().await;
    assert!(reported_alerts().await.is_empty());

    app.travel(2.hours());
    updates::check().await;
    let alerts = reported_alerts().await;
    assert_eq!(alerts.len(), 1);
    assert!(alerts[0].contains("Wire Up v99.0.0"));
    assert!(alerts[0].contains("scripts/sign-release.sh v99.0.0"));
}

#[laravel::test]
async fn the_held_back_wait_starts_again_after_the_release_is_signed(app: Application) {
    let _http = releases_fake(200);
    updates::check().await;

    let _http = client::fake()
        .with(RELEASES, |_: &Request| client::response().status(200).json(json!([])))
        .prevent_stray_requests();
    updates::check().await;

    app.travel(25.hours());
    let _http = releases_fake(200);
    updates::check().await;

    assert_eq!(updates::cached().await.held_back.as_deref(), Some("v99.0.0"));
    assert!(reported_alerts().await.is_empty());
}

fn forked_repository_app() -> Application {
    app::testing::configure()
        .with_env("WIREUP_RELEASES_REPO", " /acme/wire-up-fork/ ")
        .create()
}

#[laravel::test(app = forked_repository_app)]
async fn releases_can_come_from_another_repository(_: Application) {
    assert_eq!(updates::repository(), "acme/wire-up-fork");
}

#[laravel::test]
async fn an_update_state_without_a_time_is_never_called_stalled(_: Application) {
    laravel::cache::put(
        updates::STATE_KEY,
        &json!({ "status": "pending", "tag": "v99.0.0" }),
        1.hours(),
    )
    .await
    .unwrap();

    let state = updates::state().await;

    assert_eq!(state.status, "pending");
    assert_eq!(state.tag.as_deref(), Some("v99.0.0"));
}

#[laravel::test]
async fn update_now_without_an_offered_release_queues_nothing(app: Application) {
    let queue = queue::fake();
    let owner = owner().await;

    app.post("/admin/settings/updates/run")
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert_eq!(updates::state().await.status, "idle");
    queue.assert_nothing_pushed();
}

#[laravel::test]
async fn switching_automatic_updates_off_says_so(app: Application) {
    let owner = owner().await;
    settings::update([("auto_update".to_owned(), json!(true))])
        .await
        .unwrap();

    let response = app
        .put("/admin/settings/updates/auto")
        .acting_as(&owner)
        .json(json!({ "enabled": false }))
        .await;

    assert_eq!(response.session("toast").unwrap()["text"], "Automatic updates are off.");
    assert!(!SiteSettings::current().await.unwrap().flag("auto_update", true));
}

#[laravel::test]
async fn the_check_says_up_to_date_on_the_newest_release(app: Application) {
    let current = updates::current_version();
    let assets = [updates::archive_name(), CHECKSUMS.to_owned(), SIGNATURE.to_owned()];
    let listing = json!([release(
        &current,
        "",
        &assets.iter().map(String::as_str).collect::<Vec<_>>()
    )]);
    let _http = client::fake()
        .with(RELEASES, move |_: &Request| {
            client::response().status(200).json(listing.clone())
        })
        .prevent_stray_requests();

    app.command("wireup:check")
        .await
        .assert_successful()
        .assert_output_contains(&format!("Latest version   {current}"))
        .assert_error_output_contains("Up to date.");
}

#[laravel::test]
async fn each_release_is_queued_once_while_its_update_waits(_app: Application) {
    let queue = queue::fake();

    for tag in ["v98.1.0", "v98.1.0", "v98.2.0"] {
        RunSystemUpdate { tag: tag.to_owned() }.dispatch().await.unwrap();
    }

    queue.assert_pushed_times::<RunSystemUpdate>(2);
    queue.assert_pushed_where::<RunSystemUpdate>(|job| job.tag == "v98.2.0");
}
