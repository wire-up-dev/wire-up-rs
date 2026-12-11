use std::path::PathBuf;

use app::models::{Activity, Role, User};
use app::services::backups::{self, BackupFailedEmail};
use app::services::offsite_backups;
use app::services::settings;
use laravel::config::filesystems::{DiskConfig, LocalDisk};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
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
