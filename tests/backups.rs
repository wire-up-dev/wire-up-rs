use std::io::Read as _;
use std::path::PathBuf;

use app::models::{Activity, Role, User};
use app::services::backups::{self, BackupFailedEmail};
use app::services::settings;
use laravel::db::Json;
use laravel::mail;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn app_with_folder(folder: &str) -> Application {
    app::testing::configure()
        .with_env(
            "WIREUP_BACKUP_PATH",
            format!("storage/framework/testing/backups/{folder}"),
        )
        .create()
}

fn listing_app() -> Application {
    app_with_folder("listing")
}

fn manual_app() -> Application {
    app_with_folder("manual")
}

fn scheduled_app() -> Application {
    app_with_folder("scheduled")
}

fn failing_app() -> Application {
    app::testing::configure()
        .with_env("WIREUP_BACKUP_PATH", "Cargo.toml/backups")
        .create()
}

fn fresh_folder() -> PathBuf {
    let folder = backups::directory();
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();

    folder
}

async fn staff(abilities: &[&str]) -> User {
    let role = create!(Role::factory() {
        key: format!("limited-{}", laravel::str::random(6).to_lowercase()),
        name: "Limited",
        abilities: Json(abilities.iter().map(|ability| (*ability).to_owned()).collect::<Vec<_>>()),
    })
    .await
    .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn owner() -> User {
    let role = Role::preset("owner").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn logged(event: &str) -> bool {
    Activity::query()
        .get()
        .await
        .unwrap()
        .iter()
        .any(|activity| activity.event == event)
}

fn read_entry(archive: &std::path::Path, name: &str) -> Option<String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive).unwrap()).unwrap();
    let mut entry = zip.by_name(name).ok()?;
    let mut text = String::new();
    entry.read_to_string(&mut text).ok()?;

    Some(text)
}

#[laravel::test]
async fn backup_names_are_read_like_the_php_app(_app: Application) {
    let (kind, _) = backups::describe("backup-2026-12-10-031500-automatic.zip").unwrap();
    assert_eq!(kind, "automatic");
    assert_eq!(
        backups::describe("backup-2026-12-10-031500-manual.zip").unwrap().0,
        "manual"
    );
    assert_eq!(
        backups::describe("db-backup-2026-12-10-031500.sqlite").unwrap().0,
        "update"
    );
    assert_eq!(
        backups::describe("db-backup-2026-12-10-031500-before-v0.9.6.sql")
            .unwrap()
            .0,
        "update"
    );

    for name in [
        "backup-2026-12-10-031500-weekly.zip",
        "backup-2026-12-10-0315-manual.zip",
        "backup-2026-13-10-031500-manual.zip",
        "db-backup-2026-12-10-031500-before-v.sql",
        "db-backup-2026-12-10-031500.zip",
        ".backup-2026-12-10-031500.sqlite",
        "notes.txt",
    ] {
        assert!(backups::describe(name).is_none(), "{name} should not count as a backup");
    }

    assert!(backups::is_archive("backup-2026-12-10-031500-manual.zip"));
    assert!(!backups::is_archive("db-backup-2026-12-10-031500.sqlite"));
}

#[laravel::test(app = listing_app)]
async fn the_screen_lists_backups_newest_first_and_saves_settings(app: Application) {
    let folder = fresh_folder();
    for name in [
        "backup-2026-12-08-031500-automatic.zip",
        "backup-2026-12-09-101500-manual.zip",
        "db-backup-2026-12-10-031500-before-v0.9.6.sqlite",
        "notes.txt",
    ] {
        std::fs::write(folder.join(name), b"zip").unwrap();
    }
    let owner = owner().await;

    let page = app.get("/admin/settings/backups").acting_as(&owner).await;
    let screen = page.assert_inertia();
    screen
        .component("Settings/Backups")
        .deferred("files", &["backups", "disk"]);
    let deferred = screen.load_deferred_props().await;
    let props = serde_json::to_value(&deferred.page().props).unwrap();
    let files = props["backups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["file"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(
        files,
        [
            "db-backup-2026-12-10-031500-before-v0.9.6.sqlite",
            "backup-2026-12-09-101500-manual.zip",
            "backup-2026-12-08-031500-automatic.zip",
        ]
    );
    assert_eq!(props["disk"]["used"], 9);

    app.put("/admin/settings/backups")
        .acting_as(&owner)
        .json(json!({ "enabled": true, "frequency": "hourly", "keep": 40, "include_files": false }))
        .await
        .assert_invalid_messages(&[("frequency", "Choose daily or weekly.")]);
    app.put("/admin/settings/backups")
        .acting_as(&owner)
        .json(json!({ "enabled": true, "frequency": "weekly", "keep": 40, "include_files": false }))
        .await
        .assert_invalid_messages(&[("keep", "Keep between 1 and 30 backups.")]);
    app.put("/admin/settings/backups")
        .acting_as(&owner)
        .json(json!({ "enabled": true, "frequency": "weekly", "keep": 3, "include_files": false }))
        .await
        .assert_redirect();

    let saved = app.get("/admin/settings/backups").acting_as(&owner).await;
    let settings = serde_json::to_value(&saved.assert_inertia().page().props).unwrap()["settings"].clone();
    assert_eq!(
        settings,
        json!({ "enabled": true, "frequency": "weekly", "keep": 3, "include_files": false })
    );

    let viewer = staff(&["settings.view"]).await;
    app.get("/admin/settings/backups/backup-2026-12-09-101500-manual.zip/download")
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.get("/admin/settings/backups/backup-2026-12-09-101500-manual.zip/download")
        .acting_as(&owner)
        .await
        .assert_ok();
    app.get("/admin/settings/backups/notes.txt/download")
        .acting_as(&owner)
        .await
        .assert_not_found();

    app.delete("/admin/settings/backups/db-backup-2026-12-10-031500-before-v0.9.6.sqlite")
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert!(
        folder
            .join("db-backup-2026-12-10-031500-before-v0.9.6.sqlite")
            .is_file()
    );

    let deleted = app
        .delete("/admin/settings/backups/backup-2026-12-09-101500-manual.zip")
        .acting_as(&owner)
        .await;
    assert_eq!(deleted.session("toast").unwrap()["text"], "Backup deleted.");
    assert!(!folder.join("backup-2026-12-09-101500-manual.zip").exists());
    assert!(logged("system.backup_deleted").await);
}

#[laravel::test(app = manual_app)]
async fn back_up_now_archives_the_database_files_and_a_manifest(app: Application) {
    let folder = fresh_folder();
    let public = storage::fake("public").unwrap();
    public.put("2026/12/hero.jpg", "jpeg bytes").await.unwrap();
    let owner = owner().await;

    backups::mark_pending().await.unwrap();
    let busy = app.post("/admin/settings/backups/run").acting_as(&owner).await;
    assert_eq!(busy.session("toast").unwrap()["text"], "A backup is already running.");
    backups::clear_state().await.unwrap();

    app.post("/admin/settings/backups/run")
        .acting_as(&owner)
        .await
        .assert_redirect();

    let state = backups::state().await;
    assert_eq!(state.status, "finished");
    let file = state.file.unwrap();
    assert!(file.ends_with("-manual.zip"));
    let archive = folder.join(&file);

    let manifest: Value = serde_json::from_str(&read_entry(&archive, "manifest.json").unwrap()).unwrap();
    assert_eq!(manifest["kind"], "manual");
    assert_eq!(manifest["database"], "sqlite");
    assert_eq!(manifest["files"], json!({ "count": 1, "bytes": 10 }));
    assert_eq!(read_entry(&archive, "files/2026/12/hero.jpg").unwrap(), "jpeg bytes");

    let mut zip = zip::ZipArchive::new(std::fs::File::open(&archive).unwrap()).unwrap();
    let mut database = Vec::new();
    zip.by_name("database.sqlite")
        .unwrap()
        .read_to_end(&mut database)
        .unwrap();
    assert!(database.starts_with(b"SQLite format 3"));
    assert!(
        std::fs::read_dir(&folder).unwrap().all(|entry| !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".backup-"))
    );
}

#[laravel::test(app = scheduled_app)]
async fn the_scheduled_backup_follows_the_settings_and_keeps_the_newest(app: Application) {
    let folder = fresh_folder();

    app.command("wireup:backup:create --scheduled")
        .await
        .assert_successful();
    assert_eq!(backups::all().len(), 0);

    settings::update([
        ("backups_enabled".to_owned(), json!(true)),
        ("backups_to_keep".to_owned(), json!(2)),
        ("backup_include_files".to_owned(), json!(false)),
    ])
    .await
    .unwrap();
    for day in ["01", "02", "03"] {
        std::fs::write(
            folder.join(format!("backup-2026-12-{day}-031500-automatic.zip")),
            b"old",
        )
        .unwrap();
    }
    std::fs::write(folder.join("backup-2026-12-01-101500-manual.zip"), b"mine").unwrap();

    app.command("wireup:backup:create --scheduled")
        .await
        .assert_successful();

    let kept = backups::all()
        .into_iter()
        .map(|backup| (backup.kind, backup.file))
        .collect::<Vec<_>>();
    assert_eq!(kept.len(), 3);
    assert_eq!(kept.iter().filter(|(kind, _)| kind == "automatic").count(), 2);
    assert!(
        kept.iter()
            .any(|(_, file)| file == "backup-2026-12-03-031500-automatic.zip")
    );
    assert!(
        kept.iter()
            .any(|(_, file)| file == "backup-2026-12-01-101500-manual.zip")
    );

    settings::update([("backup_frequency".to_owned(), json!("weekly"))])
        .await
        .unwrap();
    app.command("wireup:backup:create --scheduled")
        .await
        .assert_successful();
    assert_eq!(backups::all().len(), 3);
}

#[laravel::test(app = failing_app)]
async fn a_failed_scheduled_backup_is_logged_and_reported(app: Application) {
    settings::update([
        ("backups_enabled".to_owned(), json!(true)),
        ("contact_email".to_owned(), json!("owner@example.com")),
    ])
    .await
    .unwrap();
    let mail = mail::fake();

    app.command("wireup:backup:create --scheduled").await.assert_failed();

    mail.assert_sent_times::<BackupFailedEmail>(1);
    assert!(logged("system.backup_failed").await);
}

fn restore_app() -> Application {
    app_with_folder("restore")
}

fn refusing_app() -> Application {
    app_with_folder("refusing")
}

#[laravel::test(app = restore_app)]
async fn a_restore_puts_back_the_database_and_files_and_keeps_a_copy_of_before(app: Application) {
    let folder = fresh_folder();
    let public = storage::fake("public").unwrap();
    public.put("2026/12/logo.png", "png bytes").await.unwrap();
    settings::update([
        ("brand_name".to_owned(), json!("Before")),
        ("backup_include_files".to_owned(), json!(true)),
    ])
    .await
    .unwrap();
    let archive = backups::create(false).await.unwrap();
    let file = archive.file_name().unwrap().to_string_lossy().into_owned();

    settings::update([
        ("brand_name".to_owned(), json!("After")),
        ("tagline".to_owned(), json!("Added later")),
    ])
    .await
    .unwrap();
    public.delete("2026/12/logo.png").await.unwrap();

    app.command(&format!("wireup:backup:restore {file} --force"))
        .await
        .assert_successful();

    assert_eq!(settings::get("brand_name").await.unwrap(), Some(json!("Before")));
    assert_eq!(settings::get("tagline").await.unwrap(), None);
    assert_eq!(public.get("2026/12/logo.png").await.unwrap(), "png bytes".as_bytes());
    assert!(
        backups::all()
            .iter()
            .any(|backup| backup.kind == "update" && backup.file.ends_with(".sqlite"))
    );
    assert!(!folder.join(".restore.sqlite").exists());
}

#[laravel::test(app = refusing_app)]
async fn a_restore_refuses_backups_it_cannot_use(app: Application) {
    let folder = fresh_folder();

    app.command("wireup:backup:restore backup-2026-12-10-031500-manual.zip --force")
        .await
        .assert_failed();
    assert!(
        backups::plan_restore("backup-2026-12-10-031500-manual.zip")
            .await
            .err()
            .unwrap()
            .starts_with("There is no backup called backup-2026-12-10-031500-manual.zip")
    );

    std::fs::write(folder.join("backup-2026-12-10-031500-manual.zip"), b"not a zip").unwrap();
    assert_eq!(
        backups::plan_restore("backup-2026-12-10-031500-manual.zip")
            .await
            .err()
            .unwrap(),
        "backup-2026-12-10-031500-manual.zip is not a Wire Up backup."
    );

    let write_backup = |name: &str, manifest: Value| {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(folder.join(name)).unwrap());
        zip.start_file("manifest.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut zip, manifest.to_string().as_bytes()).unwrap();
        zip.finish().unwrap();
    };

    write_backup(
        "backup-2026-12-10-031501-manual.zip",
        json!({ "database": "pgsql", "migrations": 1 }),
    );
    assert_eq!(
        backups::plan_restore("backup-2026-12-10-031501-manual.zip")
            .await
            .err()
            .unwrap(),
        "This backup holds a pgsql database, but this site runs sqlite. Restore it by hand."
    );

    write_backup(
        "backup-2026-12-10-031502-manual.zip",
        json!({ "database": "sqlite", "migrations": 100_000 }),
    );
    assert_eq!(
        backups::plan_restore("backup-2026-12-10-031502-manual.zip")
            .await
            .err()
            .unwrap(),
        "This backup comes from a newer version of Wire Up. Update this site first, then restore it."
    );

    write_backup(
        "backup-2026-12-10-031503-manual.zip",
        json!({ "database": "sqlite", "migrations": 1 }),
    );
    assert_eq!(
        backups::plan_restore("backup-2026-12-10-031503-manual.zip")
            .await
            .err()
            .unwrap(),
        "This backup has no database in it."
    );
}

fn database_restore_app() -> Application {
    app_with_folder("database-restore")
}

#[laravel::test(app = database_restore_app)]
async fn a_database_backup_from_before_an_update_can_be_restored_on_its_own(app: Application) {
    let folder = fresh_folder();
    settings::update([("brand_name".to_owned(), json!("Before"))])
        .await
        .unwrap();
    let extension = backups::dump_extension().unwrap();
    let name = format!("db-backup-2026-12-10-120000-before-v0.1.0.{extension}");
    backups::dump_database(&folder.join(&name)).await.unwrap();
    settings::update([("brand_name".to_owned(), json!("After"))])
        .await
        .unwrap();

    app.command("wireup:backup:restore-database backup-2026-12-10-120000-manual.zip --force")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("There is no sqlite database backup called backup-2026-12-10-120000-manual.zip");

    app.command(&format!("wireup:backup:restore-database {name}"))
        .expects_confirmation(format!("Replace this site's database with {name}?"), false)
        .await
        .assert_successful()
        .assert_error_output_contains("Nothing was restored.");
    assert_eq!(
        settings::uncached(&["brand_name"]).await.unwrap()["brand_name"],
        "After"
    );

    app.command(&format!("wireup:backup:restore-database ../{name} --force"))
        .await
        .assert_successful()
        .assert_error_output_contains(&format!("Restored the database from {name}."));
    assert_eq!(
        settings::uncached(&["brand_name"]).await.unwrap()["brand_name"],
        "Before"
    );
}
