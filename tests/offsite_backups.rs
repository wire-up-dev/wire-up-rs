use std::path::PathBuf;

use app::models::{Activity, Role, User};
use app::services::backups::{self, BackupFailedEmail};
use app::services::offsite_backups;
use app::services::settings;
use app::services::site_settings::SiteSettings;
use laravel::config::filesystems::{DiskConfig, LocalDisk};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

const BASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/storage/framework/testing/offsite");

fn bucket_of(name: &str) -> PathBuf {
    PathBuf::from(format!("{BASE}/{name}/bucket"))
}

fn app_named(name: &'static str) -> Application {
    app::testing::configure()
        .with_env(
            "WIREUP_BACKUP_PATH",
            format!("storage/framework/testing/offsite/{name}/local"),
        )
        .with_config(move |config, _| {
            config
                .filesystems
                .disks
                .insert("offsite".into(), DiskConfig::Local(LocalDisk::new(bucket_of(name))));
        })
        .create()
}

fn settings_app() -> Application {
    app_named("settings")
}

fn copy_app() -> Application {
    app_named("copy")
}

fn failure_app() -> Application {
    app_named("failure")
}

fn fetch_app() -> Application {
    app_named("fetch")
}

fn fresh(name: &str) -> (PathBuf, PathBuf) {
    let _ = std::fs::remove_dir_all(format!("{BASE}/{name}"));
    let bucket = bucket_of(name);
    let local = backups::directory();
    std::fs::create_dir_all(&bucket).unwrap();
    std::fs::create_dir_all(&local).unwrap();

    (bucket, local)
}

async fn owner() -> User {
    let role = Role::preset("owner").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn connect(folder: &str, keep: i64) {
    settings::update([
        ("offsite_bucket".to_owned(), json!("wire-up")),
        ("offsite_folder".to_owned(), json!(folder)),
        ("offsite_access_key".to_owned(), json!("access")),
        ("offsite_secret_key".to_owned(), json!("secret-key-1234")),
        ("offsite_backups_to_keep".to_owned(), json!(keep)),
    ])
    .await
    .unwrap();
}

fn names_in(folder: &std::path::Path) -> Vec<String> {
    let mut names = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    names.sort();

    names
}

async fn props(app: &Application, user: &User) -> Value {
    let page = app.get("/admin/settings/backups").acting_as(user).await;
    let screen = page.assert_inertia();
    let mut props = serde_json::to_value(&screen.page().props).unwrap();
    let deferred = screen.load_deferred_props().await;

    for (key, value) in serde_json::to_value(&deferred.page().props)
        .unwrap()
        .as_object()
        .unwrap()
    {
        props[key] = value.clone();
    }

    props
}

#[laravel::test(app = settings_app)]
async fn the_off_site_settings_validate_save_test_and_turn_off(app: Application) {
    let (bucket, _) = fresh("settings");
    let owner = owner().await;

    app.put("/admin/settings/backups/offsite")
        .acting_as(&owner)
        .json(json!({
            "enabled": true,
            "endpoint": "ftp://storage.example.com",
            "region": "US East",
            "bucket": "",
            "folder": "../elsewhere",
            "access_key": "",
            "secret_key": "",
            "keep": 0,
        }))
        .await
        .assert_invalid_messages(&[
            (
                "endpoint",
                "Enter the endpoint as a full address, like https://example.r2.cloudflarestorage.com.",
            ),
            (
                "region",
                "Enter the region exactly as your storage provider shows it, like auto or us-east-1.",
            ),
            ("bucket", "Enter the bucket name."),
            (
                "folder",
                "Use only letters, numbers, dots, dashes and slashes in the folder.",
            ),
            ("access_key", "Enter the access key ID."),
            ("secret_key", "Enter the secret access key."),
            ("keep", "Keep between 1 and 100 copies."),
        ]);

    let saved = app
        .put("/admin/settings/backups/offsite")
        .acting_as(&owner)
        .json(json!({
            "enabled": true,
            "endpoint": "https://account.r2.cloudflarestorage.com/",
            "region": "",
            "bucket": "wire-up",
            "folder": "/sites/example/",
            "access_key": "access",
            "secret_key": "secret-key-1234",
            "keep": "7",
        }))
        .await;
    assert_eq!(saved.session("toast").unwrap()["text"], "Off-site copies saved.");

    let offsite = props(&app, &owner).await["offsite"].clone();
    assert_eq!(offsite["connected"], true);
    assert_eq!(offsite["location"], "wire-up/sites/example");
    assert_eq!(offsite["keep"], 7);
    assert_eq!(offsite["form"]["endpoint"], "https://account.r2.cloudflarestorage.com");
    assert_eq!(offsite["form"]["region"], "auto");
    assert!(!offsite.to_string().contains("secret-key-1234"));

    let tested = app
        .post("/admin/settings/backups/offsite/test")
        .acting_as(&owner)
        .json(json!({
            "enabled": true,
            "bucket": "wire-up",
            "folder": "sites/example",
            "access_key": "access",
            "secret_key": "",
        }))
        .await;
    assert_eq!(
        tested.session("toast").unwrap()["text"],
        "Connected. Backups will be copied to wire-up/sites/example."
    );
    assert!(names_in(&bucket.join("sites/example")).is_empty());

    app.put("/admin/settings/backups/offsite")
        .acting_as(&owner)
        .json(json!({ "enabled": false }))
        .await
        .assert_redirect();
    let offsite = props(&app, &owner).await["offsite"].clone();
    assert_eq!(offsite["connected"], false);
    assert_eq!(offsite["form"]["bucket"], "");
}

#[laravel::test(app = copy_app)]
async fn back_up_now_copies_off_site_prunes_and_lists_both_places(app: Application) {
    let (bucket, local) = fresh("copy");
    let owner = owner().await;
    let folder = bucket.join("site");
    std::fs::create_dir_all(&folder).unwrap();
    for name in [
        "backup-2026-12-01-031500-automatic.zip",
        "backup-2026-12-02-031500-automatic.zip",
        "db-backup-2026-12-03-031500-before-v0.9.6.sqlite",
    ] {
        std::fs::write(folder.join(name), b"old").unwrap();
    }
    connect("site", 2).await;

    app.post("/admin/settings/backups/run")
        .acting_as(&owner)
        .await
        .assert_redirect();

    let file = backups::state().await.file.unwrap();
    assert_eq!(offsite_backups::state().await, None);
    assert_eq!(
        std::fs::read(folder.join(&file)).unwrap(),
        std::fs::read(local.join(&file)).unwrap()
    );
    assert_eq!(
        names_in(&folder),
        [
            "backup-2026-12-02-031500-automatic.zip".to_owned(),
            file.clone(),
            "db-backup-2026-12-03-031500-before-v0.9.6.sqlite".to_owned(),
        ]
    );

    let props = props(&app, &owner).await;
    let remote = props["offsite_files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["file"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(
        remote,
        [file.clone(), "backup-2026-12-02-031500-automatic.zip".to_owned()]
    );

    let download = app
        .get("/admin/settings/backups/offsite/backup-2026-12-02-031500-automatic.zip/download")
        .acting_as(&owner)
        .await;
    download.assert_ok();
    assert_eq!(download.text(), "old");
    app.get("/admin/settings/backups/offsite/db-backup-2026-12-03-031500-before-v0.9.6.sqlite/download")
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.get("/admin/settings/backups/offsite/backup-2026-11-01-031500-automatic.zip/download")
        .acting_as(&owner)
        .await
        .assert_not_found();
}

#[laravel::test(app = failure_app)]
async fn a_failed_copy_keeps_the_local_backup_reports_it_and_can_be_retried(app: Application) {
    let (bucket, local) = fresh("failure");
    let owner = owner().await;
    std::fs::write(bucket.join("blocked"), b"not a folder").unwrap();
    connect("blocked", 14).await;
    settings::update([
        ("backups_enabled".to_owned(), json!(true)),
        ("backup_include_files".to_owned(), json!(false)),
        ("contact_email".to_owned(), json!("owner@example.com")),
    ])
    .await
    .unwrap();
    let mail = mail::fake();

    app.command("wireup:backup:create --scheduled")
        .await
        .assert_successful();

    let file = names_in(&local).pop().unwrap();
    let state = offsite_backups::state().await.unwrap();
    assert_eq!(state["status"], "failed");
    assert_eq!(state["file"], file.as_str());
    assert!(
        Activity::query()
            .get()
            .await
            .unwrap()
            .iter()
            .any(|activity| activity.event == "system.backup_offsite_failed")
    );
    mail.assert_sent_times::<BackupFailedEmail>(1);
    mail.assert_sent_where::<BackupFailedEmail>(|sent| sent.subject().contains("off-site copy"));

    let page = props(&app, &owner).await;
    assert_eq!(page["offsite_state"]["status"], "failed");
    assert_eq!(page["offsite_files"], Value::Null);

    std::fs::remove_file(bucket.join("blocked")).unwrap();
    app.post("/admin/settings/backups/offsite/retry")
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert_eq!(offsite_backups::state().await, None);
    assert!(bucket.join("blocked").join(&file).is_file());
}

#[laravel::test(app = fetch_app)]
async fn fetch_downloads_the_newest_or_a_named_off_site_copy(app: Application) {
    let (bucket, local) = fresh("fetch");

    app.command("wireup:backup:fetch").await.assert_failed();

    connect("", 14).await;
    app.command("wireup:backup:fetch").await.assert_failed();

    std::fs::write(bucket.join("backup-2026-12-01-031500-automatic.zip"), b"older").unwrap();
    std::fs::write(bucket.join("backup-2026-12-05-031500-automatic.zip"), b"newer").unwrap();

    app.command("wireup:backup:fetch").await.assert_successful();
    assert_eq!(
        std::fs::read(local.join("backup-2026-12-05-031500-automatic.zip")).unwrap(),
        b"newer"
    );

    app.command("wireup:backup:fetch backup-2026-12-01-031500-automatic.zip")
        .await
        .assert_successful();
    app.command("wireup:backup:fetch backup-2026-11-01-031500-automatic.zip")
        .await
        .assert_failed();
    assert_eq!(
        names_in(&local),
        [
            "backup-2026-12-01-031500-automatic.zip",
            "backup-2026-12-05-031500-automatic.zip",
        ]
    );
}

#[laravel::test]
async fn retrying_does_nothing_while_a_copy_is_still_running(app: Application) {
    let owner = owner().await;
    let queue = laravel::queue::fake();
    offsite_backups::mark_copying("backup-2026-12-10-031500-automatic.zip")
        .await
        .unwrap();

    app.post("/admin/settings/backups/offsite/retry")
        .acting_as(&owner)
        .await
        .assert_redirect();

    queue.assert_pushed_times::<app::jobs::CopyBackupOffsite>(0);

    app.travel(71.minutes());
    app.post("/admin/settings/backups/offsite/retry")
        .acting_as(&owner)
        .await
        .assert_redirect();
    queue.assert_pushed_times::<app::jobs::CopyBackupOffsite>(1);
}

fn listing_app() -> Application {
    app_named("listing")
}

fn unreadable_app() -> Application {
    app_named("unreadable")
}

fn unsaveable_app() -> Application {
    app::testing::configure()
        .with_env("WIREUP_BACKUP_PATH", "Cargo.toml/offsite")
        .with_config(|config, _| {
            config.filesystems.disks.insert(
                "offsite".into(),
                DiskConfig::Local(LocalDisk::new(bucket_of("unsaveable"))),
            );
        })
        .create()
}

async fn saved_connection() -> offsite_backups::Connection {
    offsite_backups::Connection::saved(&app::services::site_settings::SiteSettings::current().await.unwrap())
}

#[laravel::test]
async fn long_failure_reasons_are_shortened(_app: Application) {
    let reason = offsite_backups::reason(&laravel::Error::msg("x".repeat(400)));

    assert_eq!(reason.chars().count(), 300);
    assert!(reason.ends_with("x…"));
}

#[laravel::test(app = listing_app)]
async fn the_off_site_list_skips_other_files_and_is_remembered_for_a_while(_app: Application) {
    let (bucket, _) = fresh("listing");
    std::fs::write(bucket.join("notes.txt"), b"hello").unwrap();
    std::fs::write(bucket.join("backup-2026-12-01-031500-automatic.zip"), b"first").unwrap();
    connect("", 14).await;
    let connection = saved_connection().await;

    let listed = offsite_backups::files(&connection).await.unwrap();
    std::fs::write(bucket.join("backup-2026-12-02-031500-automatic.zip"), b"second").unwrap();
    let remembered = offsite_backups::files(&connection).await.unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].file, "backup-2026-12-01-031500-automatic.zip");
    assert_eq!(remembered, listed);
    assert_eq!(
        offsite_backups::read(&connection, "notes.txt")
            .await
            .err()
            .unwrap()
            .to_string(),
        "That is not a backup file."
    );
}

#[laravel::test(app = unreadable_app)]
async fn fetch_reports_an_off_site_copy_it_cannot_read(_app: Application) {
    use std::os::unix::fs::PermissionsExt as _;

    let (bucket, local) = fresh("unreadable");
    let file = bucket.join("backup-2026-12-01-031500-automatic.zip");
    std::fs::write(&file, b"secret").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    connect("", 14).await;

    let result = offsite_backups::fetch(&saved_connection().await, None).await;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();

    assert!(!result.unwrap_err().is_empty());
    assert!(names_in(&local).is_empty());
}

#[laravel::test(app = unsaveable_app)]
async fn fetch_reports_a_backup_folder_it_cannot_write_to(_app: Application) {
    let bucket = bucket_of("unsaveable");
    let _ = std::fs::remove_dir_all(&bucket);
    std::fs::create_dir_all(&bucket).unwrap();
    std::fs::write(bucket.join("backup-2026-12-01-031500-automatic.zip"), b"copy").unwrap();
    connect("", 14).await;

    let error = offsite_backups::fetch(&saved_connection().await, None)
        .await
        .unwrap_err();

    assert_eq!(
        error,
        format!("The backup could not be saved in {}.", backups::directory().display())
    );
}

#[laravel::test]
async fn s3_storage_is_used_when_no_test_disk_is_configured(_app: Application) {
    let unreachable = offsite_backups::Connection {
        endpoint: "http://127.0.0.1:9".to_owned(),
        region: "eu-central-1".to_owned(),
        bucket: "wire-up".to_owned(),
        folder: "site".to_owned(),
        access_key: "access".to_owned(),
        secret_key: "secret-key-1234".to_owned(),
    };

    let refused = offsite_backups::test(&unreachable).await.unwrap_err();

    assert!(refused.starts_with("The storage refused the test: "), "{refused}");
    assert!(!offsite_backups::fetch(&unreachable, None).await.unwrap_err().is_empty());
    let amazon = offsite_backups::Connection {
        endpoint: String::new(),
        region: String::new(),
        ..unreachable
    };
    assert!(amazon.disk().is_ok());
}

fn blocked_app() -> Application {
    app_named("blocked-folder")
}

#[laravel::test(app = blocked_app)]
async fn fetch_reports_a_copy_it_cannot_put_in_place(_app: Application) {
    use std::os::unix::fs::PermissionsExt as _;

    let (bucket, local) = fresh("blocked-folder");
    let name = "backup-2026-12-01-031500-automatic.zip";
    std::fs::write(bucket.join(name), b"copy").unwrap();
    std::fs::create_dir_all(local.join(name).join("inside")).unwrap();
    connect("", 14).await;
    let unsaved = format!("The backup could not be saved in {}.", local.display());

    assert_eq!(
        offsite_backups::fetch(&saved_connection().await, None)
            .await
            .unwrap_err(),
        unsaved
    );
    std::fs::remove_dir_all(local.join(name)).unwrap();
    std::fs::remove_file(local.join(format!("{name}.part"))).unwrap();

    std::fs::set_permissions(&local, std::fs::Permissions::from_mode(0o555)).unwrap();
    let locked = offsite_backups::fetch(&saved_connection().await, None).await;
    std::fs::set_permissions(&local, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(locked.unwrap_err(), unsaved);
    assert!(!local.join(name).exists());
}

#[laravel::test]
async fn a_saved_copy_state_without_a_status_reads_as_failed(_app: Application) {
    laravel::cache::put(
        offsite_backups::STATE_KEY,
        &json!({ "file": "backup.zip" }),
        60.seconds(),
    )
    .await
    .unwrap();

    assert_eq!(
        offsite_backups::state().await,
        Some(json!({ "status": "failed", "file": "backup.zip", "output": null }))
    );
}

#[laravel::test]
async fn off_site_settings_refuse_odd_buckets_long_keys_and_untyped_counts(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/backups/offsite")
        .acting_as(&owner)
        .json(json!({
            "enabled": true,
            "bucket": "my bucket!",
            "folder": "sites",
            "access_key": "a".repeat(256),
            "secret_key": "s".repeat(256),
            "keep": [7],
        }))
        .await
        .assert_invalid_messages(&[
            (
                "bucket",
                "Enter the bucket name exactly as your storage provider shows it.",
            ),
            ("access_key", "The access key ID is too long."),
            ("secret_key", "The secret access key is too long."),
            ("keep", "Keep between 1 and 100 copies."),
        ]);
    assert_eq!(
        settings::uncached(&["offsite_bucket"])
            .await
            .unwrap()
            .get("offsite_bucket"),
        None
    );
}

#[laravel::test]
async fn the_off_site_test_shares_the_integration_test_limit(app: Application) {
    let owner = owner().await;
    let _http = laravel::http::client::fake().with(
        app::services::turnstile::VERIFY_URL,
        laravel::http::client::response().json(json!({ "success": true })),
    );
    for _ in 0..5 {
        app.post("/admin/settings/integrations/turnstile/test")
            .json(json!({ "turnstile_secret_key": "0x4AAAsecret" }))
            .acting_as(&owner)
            .await
            .assert_redirect();
    }

    let limited = app
        .post("/admin/settings/backups/offsite/test")
        .acting_as(&owner)
        .json(json!({
            "enabled": true,
            "bucket": "wire-up",
            "folder": "sites/example",
            "access_key": "access",
            "secret_key": "secret-key-1234",
        }))
        .await;

    assert_eq!(
        limited.session("toast").unwrap()["text"],
        "That’s a lot of tests. Please wait a moment and try again."
    );
}

#[laravel::test]
async fn a_finished_copy_notice_can_be_dismissed_and_retry_needs_a_file(app: Application) {
    let owner = owner().await;
    let queue = laravel::queue::fake();

    app.post("/admin/settings/backups/offsite/retry")
        .acting_as(&owner)
        .await
        .assert_redirect();
    queue.assert_pushed_times::<app::jobs::CopyBackupOffsite>(0);

    offsite_backups::mark_failed("backup-2026-12-10-031500-automatic.zip", "Bucket missing")
        .await
        .unwrap();
    assert!(offsite_backups::state().await.is_some());
    app.delete("/admin/settings/backups/offsite/state")
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert!(offsite_backups::state().await.is_none());
}

fn job_app() -> Application {
    app_named("job")
}

#[laravel::test(app = job_app)]
async fn the_copy_job_marks_missing_backups_and_missing_storage(app: Application) {
    let (_, local) = fresh("job");
    let file = "backup-2026-12-10-031500-manual.zip";

    app.job(app::jobs::CopyBackupOffsite { file: file.to_owned() })
        .await
        .assert_succeeded();
    let missing = offsite_backups::state().await.unwrap();
    assert_eq!(missing["status"], "failed");
    assert_eq!(missing["file"], file);
    assert_eq!(missing["output"], "That backup is no longer on this server.");

    std::fs::write(local.join(file), "zip").unwrap();
    app.job(app::jobs::CopyBackupOffsite { file: file.to_owned() })
        .await
        .assert_succeeded();
    assert_eq!(
        offsite_backups::state().await.unwrap()["output"],
        "Off-site storage is not connected."
    );
    assert!(names_in(&bucket_of("job")).is_empty());
}

fn command_copy_app() -> Application {
    app_named("command-copy")
}

fn command_failure_app() -> Application {
    app_named("command-failure")
}

#[laravel::test(app = command_copy_app)]
async fn the_backup_command_reports_the_off_site_copy(app: Application) {
    let (bucket, _) = fresh("command-copy");
    connect("site", 14).await;
    settings::update([("backup_include_files".to_owned(), json!(false))])
        .await
        .unwrap();

    app.command("wireup:backup:create")
        .await
        .assert_successful()
        .assert_error_output_contains("Copied off-site to ");

    assert_eq!(names_in(&bucket.join("site")).len(), 1);
}

#[laravel::test(app = command_failure_app)]
async fn a_manual_backup_warns_about_a_failed_copy_without_emailing(app: Application) {
    let (bucket, local) = fresh("command-failure");
    std::fs::write(bucket.join("blocked"), b"not a folder").unwrap();
    connect("blocked", 14).await;
    settings::update([
        ("backup_include_files".to_owned(), json!(false)),
        ("contact_email".to_owned(), json!("owner@example.com")),
    ])
    .await
    .unwrap();
    let mail = mail::fake();

    app.command("wireup:backup:create")
        .await
        .assert_successful()
        .assert_error_output_contains("The off-site copy failed: ");

    assert_eq!(names_in(&local).len(), 1);
    mail.assert_nothing_sent();
}

fn defaults_app() -> Application {
    app_named("defaults")
}

#[laravel::test(app = defaults_app)]
async fn the_off_site_form_suggests_the_sites_domain_auto_region_and_fourteen_copies(app: Application) {
    fresh("defaults");
    let owner = owner().await;
    let url = laravel::config().app.url.clone();
    let host = url
        .split_once("://")
        .map_or(url.as_str(), |(_, rest)| rest)
        .split(['/', ':'])
        .next()
        .unwrap()
        .to_owned();

    let offsite = props(&app, &owner).await["offsite"].clone();

    assert_eq!(offsite["connected"], false);
    assert_eq!(offsite["keep"], 14);
    assert_eq!(offsite["form"]["region"], "auto");
    assert_eq!(offsite["form"]["folder"], host);
    assert!(!host.is_empty());
}

fn bucket_root_app() -> Application {
    app_named("bucket-root")
}

#[laravel::test(app = bucket_root_app)]
async fn backups_go_to_the_bucket_root_when_no_folder_is_set(_app: Application) {
    let (bucket, _) = fresh("bucket-root");
    connect("", 14).await;
    let archive = backups::create(false).await.unwrap();
    let file = archive.file_name().unwrap().to_string_lossy().into_owned();
    let settings = SiteSettings::current().await.unwrap();

    assert_eq!(offsite_backups::copy_new_backup(&settings, &archive).await, None);

    assert_eq!(names_in(&bucket), [file]);
    assert_eq!(offsite_backups::Connection::saved(&settings).location(), "wire-up");
}

fn keep_remote_app() -> Application {
    app_named("keep-remote")
}

#[laravel::test(app = keep_remote_app)]
async fn deleting_a_backup_on_the_server_keeps_its_off_site_copy(app: Application) {
    let (bucket, local) = fresh("keep-remote");
    let owner = owner().await;
    connect("site", 14).await;
    app.post("/admin/settings/backups/run")
        .acting_as(&owner)
        .await
        .assert_redirect();
    let file = backups::state().await.file.unwrap();

    app.delete(format!("/admin/settings/backups/{file}"))
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert!(!local.join(&file).exists());
    assert!(bucket.join("site").join(&file).is_file());
}

fn unconnected_app() -> Application {
    app_named("unconnected")
}

#[laravel::test(app = unconnected_app)]
async fn nothing_is_copied_while_off_site_storage_is_not_connected(_app: Application) {
    let (bucket, _) = fresh("unconnected");
    let archive = backups::create(false).await.unwrap();
    let settings = SiteSettings::current().await.unwrap();

    assert_eq!(offsite_backups::copy_new_backup(&settings, &archive).await, None);

    assert!(names_in(&bucket).is_empty());
    assert_eq!(offsite_backups::state().await, None);
}

#[laravel::test]
async fn a_copy_that_has_run_for_seventy_minutes_is_called_stalled(app: Application) {
    offsite_backups::mark_copying("backup-2026-12-10-031500-automatic.zip")
        .await
        .unwrap();

    app.travel(69.minutes());
    assert_eq!(offsite_backups::state().await.unwrap()["status"], "copying");

    app.travel(2.minutes());
    let state = offsite_backups::state().await.unwrap();
    assert_eq!(state["status"], "stalled");
    assert_eq!(state["file"], "backup-2026-12-10-031500-automatic.zip");
}
