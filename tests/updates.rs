use app::jobs::RunSystemUpdate;
use app::models::{Role, User};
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
    assert_eq!(props(&app, &editor, "/admin").await["update_available"], Value::Null);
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
