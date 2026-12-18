use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use app::http::handlers::export_import::{includes_secrets, transfer_root};
use app::jobs::RunSiteImport;
use app::models::{Role, User};
use app::services::{site_bundle, site_exporter, transfers};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn user_with(preset: &str) -> User {
    let role = Role::preset(preset).await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn bundle() -> PathBuf {
    let path = laravel::config()
        .app
        .storage_path("framework/testing/bundles")
        .join(format!("{}.zip", laravel::str::random(12)));
    site_exporter::export(&path, false).await.unwrap();

    path
}

async fn php_bundle() -> PathBuf {
    let exported = bundle().await;
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&exported).unwrap()).unwrap();
    let path = exported.with_extension("php.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents).unwrap();

        if name == site_bundle::MANIFEST_ENTRY {
            let mut manifest: Value = serde_json::from_slice(&contents).unwrap();
            manifest.as_object_mut().unwrap().remove("app");
            manifest["app_version"] = json!("0.9.6");
            manifest["migrations"] = json!(9999);
            contents = manifest.to_string().into_bytes();
        }

        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(&contents).unwrap();
    }
    zip.finish().unwrap();

    path
}

fn relative(path: &Path) -> String {
    path.strip_prefix(&laravel::config().app.base_path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn props(response: &TestResponse) -> Value {
    let page = response.assert_inertia();
    page.component("Settings/ExportImport");

    serde_json::to_value(&page.page().props).unwrap()
}

async fn inspect_path(app: &Application, user: &User, path: &str) -> TestResponse {
    app.post("/admin/settings/export-import/inspect")
        .acting_as(user)
        .form([("server_path", path)])
        .await
}

#[laravel::test]
async fn settings_viewers_see_the_screen_and_editors_get_the_actions(app: Application) {
    let owner = user_with("owner").await;
    let screen = props(&app.get("/admin/settings/export-import").acting_as(&owner).await);

    assert_eq!(screen["can_edit"], true);
    assert_eq!(screen["may_include_secrets"], true);
    assert_eq!(screen["transfer"]["status"], "idle");
    assert_eq!(screen["inspection"], Value::Null);
    assert!(screen["max_upload_megabytes"].as_u64().unwrap() > 0);
}

#[laravel::test]
async fn the_download_is_a_zip_named_after_the_site(app: Application) {
    let owner = user_with("owner").await;
    let response = app
        .get("/admin/settings/export-import/download")
        .acting_as(&owner)
        .await;

    response.assert_ok().assert_header("content-type", "application/zip");
    assert!(response.text().starts_with("PK"));
    assert!(
        response
            .header("content-disposition")
            .is_some_and(|value| value.contains(".zip"))
    );
}

#[laravel::test]
async fn only_owners_may_put_secrets_in_a_bundle(_app: Application) {
    assert!(includes_secrets(&user_with("owner").await).await.unwrap());
    assert!(!includes_secrets(&user_with("admin").await).await.unwrap());
}

#[laravel::test]
async fn checking_a_server_path_shows_what_the_bundle_holds(app: Application) {
    let owner = user_with("owner").await;
    let path = bundle().await;
    let relative = path
        .strip_prefix(&laravel::config().app.base_path)
        .unwrap()
        .to_string_lossy()
        .into_owned();

    let checked = inspect_path(&app, &owner, &relative).await;
    checked.assert_redirect();
    let screen = props(
        &app.get("/admin/settings/export-import")
            .acting_as(&owner)
            .with_cookies_from(&checked)
            .await,
    );

    assert_eq!(screen["inspection"]["problems"], serde_json::json!([]));
    assert!(screen["inspection"]["tables"].is_array());
    assert!(path.is_file());
}

#[laravel::test]
async fn a_bundle_from_the_php_app_passes_the_check(app: Application) {
    let owner = user_with("owner").await;
    let path = php_bundle().await;

    let checked = inspect_path(&app, &owner, &relative(&path)).await;
    checked.assert_redirect();
    let screen = props(
        &app.get("/admin/settings/export-import")
            .acting_as(&owner)
            .with_cookies_from(&checked)
            .await,
    );

    assert_eq!(screen["inspection"]["problems"], json!([]));
}

#[laravel::test]
async fn checking_needs_a_bundle(app: Application) {
    let owner = user_with("owner").await;

    inspect_path(&app, &owner, "  ")
        .await
        .assert_invalid_messages(&[("bundle", "Upload a bundle or give a path to one on the server.")]);
    inspect_path(&app, &owner, "storage/nowhere.zip")
        .await
        .assert_invalid_messages(&[("server_path", "No bundle found at that path.")]);
    app.post("/admin/settings/export-import/inspect")
        .acting_as(&owner)
        .attach("bundle", Attachment::from_data(b"hello".to_vec(), "notes.txt"))
        .await
        .assert_invalid_messages(&[("bundle", "Choose a .zip bundle.")]);
}

#[laravel::test]
async fn an_unreadable_bundle_is_reported_rather_than_failing(app: Application) {
    let owner = user_with("owner").await;

    let checked = app
        .post("/admin/settings/export-import/inspect")
        .acting_as(&owner)
        .attach("bundle", Attachment::from_data(b"not a zip".to_vec(), "broken.zip"))
        .await;
    let screen = props(
        &app.get("/admin/settings/export-import")
            .acting_as(&owner)
            .with_cookies_from(&checked)
            .await,
    );

    assert_eq!(screen["inspection"]["problems"].as_array().unwrap().len(), 1);
}

#[laravel::test]
async fn importing_queues_a_staged_copy_and_marks_it_pending(app: Application) {
    let queue = queue::fake();
    let owner = user_with("owner").await;
    let path = bundle().await;

    let checked = inspect_path(&app, &owner, &path.to_string_lossy()).await;

    app.post("/admin/settings/export-import/import")
        .acting_as(&owner)
        .with_cookies_from(&checked)
        .await
        .assert_redirect();

    let state = transfers::state().await;
    assert_eq!(state.status, "pending");
    let staged = state.bundle.unwrap();
    assert!(staged.starts_with("import-"));
    assert!(transfer_root().join(staged).is_file());
    assert!(path.is_file());
    queue.assert_pushed_where::<RunSiteImport>(|job| job.delete_bundle && job.owner_id == Some(owner.id));
}

#[laravel::test]
async fn importing_without_a_clean_check_queues_nothing(app: Application) {
    let queue = queue::fake();
    let owner = user_with("owner").await;

    let response = app.post("/admin/settings/export-import/import").acting_as(&owner).await;

    assert_eq!(
        response.session("toast").unwrap()["text"],
        "Check the bundle again before importing it."
    );
    assert_eq!(transfers::state().await.status, "idle");
    queue.assert_nothing_pushed();
}

#[laravel::test]
async fn a_second_import_waits_for_the_first(app: Application) {
    let queue = queue::fake();
    let owner = user_with("owner").await;
    transfers::mark_running("first.zip", "Replacing site content")
        .await
        .unwrap();

    let response = inspect_path(&app, &owner, &bundle().await.to_string_lossy()).await;

    assert_eq!(
        response.session("toast").unwrap()["text"],
        "An import is already running."
    );
    queue.assert_nothing_pushed();
}

#[laravel::test]
async fn the_screen_follows_the_import_and_dismisses_its_outcome(app: Application) {
    let owner = user_with("owner").await;
    transfers::mark_running("site.zip", "Reading the bundle").await.unwrap();

    let running = props(&app.get("/admin/settings/export-import").acting_as(&owner).await);
    assert_eq!(running["transfer"]["status"], "running");
    assert_eq!(running["transfer"]["step"], "Reading the bundle");

    transfers::mark_failed("site.zip", "Disk full").await.unwrap();
    let failed = props(&app.get("/admin/settings/export-import").acting_as(&owner).await);
    assert_eq!(failed["transfer"]["output"], "Disk full");

    app.delete("/admin/settings/export-import/state")
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(transfers::state().await.status, "idle");
}

#[laravel::test]
async fn an_import_that_stops_responding_shows_as_stalled(app: Application) {
    let owner = user_with("owner").await;
    transfers::mark_pending("site.zip").await.unwrap();
    app.travel(11.minutes());

    let screen = props(&app.get("/admin/settings/export-import").acting_as(&owner).await);

    assert_eq!(screen["transfer"]["status"], "stalled");
}

#[laravel::test]
async fn a_transfer_state_without_a_time_is_never_called_stalled(_: Application) {
    laravel::cache::put(
        transfers::CACHE_KEY,
        &serde_json::json!({ "status": "running", "bundle": "site.zip" }),
        1.hours(),
    )
    .await
    .unwrap();

    let state = transfers::state().await;

    assert_eq!(state.status, "running");
    assert_eq!(state.bundle.as_deref(), Some("site.zip"));
    assert!(transfers::importing().await);
}

#[laravel::test]
async fn forgetting_a_check_deletes_the_staged_copy(app: Application) {
    let owner = user_with("owner").await;
    let checked = inspect_path(&app, &owner, &bundle().await.to_string_lossy()).await;
    let staged = PathBuf::from(checked.session("transfer.staged").unwrap().as_str().unwrap());
    assert!(staged.is_file());

    let forgotten = app
        .delete("/admin/settings/export-import/inspection")
        .acting_as(&owner)
        .with_cookies_from(&checked)
        .await;
    forgotten.assert_redirect();

    assert!(!staged.exists());
    let screen = props(
        &app.get("/admin/settings/export-import")
            .acting_as(&owner)
            .with_cookies_from(&forgotten)
            .await,
    );
    assert_eq!(screen["inspection"], Value::Null);
}

#[laravel::test]
async fn starting_while_an_import_runs_waits_for_it(app: Application) {
    let queue = queue::fake();
    let owner = user_with("owner").await;
    transfers::mark_running("first.zip", "Replacing site content")
        .await
        .unwrap();

    let response = app.post("/admin/settings/export-import/import").acting_as(&owner).await;

    assert_eq!(
        response.session("toast").unwrap()["text"],
        "An import is already running."
    );
    queue.assert_nothing_pushed();
}

#[laravel::test]
async fn people_without_a_role_never_get_secrets(_app: Application) {
    let member = create!(User::factory() {}).await.unwrap();

    assert_eq!(member.role_id, None);
    assert!(!includes_secrets(&member).await.unwrap());
}

fn small_uploads() -> Application {
    app::testing::configure()
        .with_env("MEDIA_MAX_UPLOAD_KILOBYTES", "1")
        .with_env("WIREUP_TRANSFER_PATH", "")
        .create()
}

#[laravel::test(app = small_uploads)]
async fn uploads_over_the_server_limit_are_refused(app: Application) {
    let owner = user_with("owner").await;

    app.post("/admin/settings/export-import/inspect")
        .acting_as(&owner)
        .attach("bundle", Attachment::from_data(vec![0; 2048], "site.zip"))
        .await
        .assert_invalid_messages(&[(
            "bundle",
            "The bundle is larger than this server accepts. Copy it onto the server and give its path instead.",
        )]);
    assert_eq!(transfer_root(), laravel::config().app.storage_path("app/transfers"));
}

#[laravel::test]
async fn the_check_says_when_a_bundle_replaces_the_accounts(app: Application) {
    let owner = user_with("owner").await;
    let admin = user_with("admin").await;
    let path = laravel::config()
        .app
        .storage_path("framework/testing/bundles")
        .join(format!("{}.zip", laravel::str::random(12)));
    site_exporter::export(&path, true).await.unwrap();

    for (user, expected) in [(&owner, true), (&admin, false)] {
        let checked = inspect_path(&app, user, &relative(&path)).await;
        let screen = props(
            &app.get("/admin/settings/export-import")
                .acting_as(user)
                .with_cookies_from(&checked)
                .await,
        );

        assert_eq!(screen["inspection"]["accounts"], json!(expected));
    }
}
