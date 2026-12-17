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
use laravel::time::ToSpan;
use serde_json::{Value, json};

fn app_with_folder(folder: &str) -> Application {
    app::testing::configure_on_sqlite()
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
    app::testing::configure_on_sqlite()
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

#[laravel::test(app = app::testing::create_on_sqlite)]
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

use crate::support;

fn untouched_app() -> Application {
    app_with_folder("never-created")
}

#[laravel::test(app = untouched_app)]
async fn a_backup_folder_that_does_not_exist_yet_lists_nothing(_app: Application) {
    let _ = std::fs::remove_dir_all(backups::directory());

    backups::prune_database_dumps();

    assert!(backups::all().is_empty());
    assert!(!backups::directory().exists());
    assert!(backups::free_bytes().await.is_some_and(|free| free > 0));
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn free_space_is_unknown_when_df_fails_or_answers_oddly(_app: Application) {
    use laravel::process;

    let _disk = process::fake().with(
        "df -Pk *",
        process::sequence([
            process::result().failed_to_start(std::io::ErrorKind::NotFound),
            process::result().error_output("df: no such file").exit_code(1),
            process::result().output("Filesystem\n/dev/disk1 lots"),
            process::result().output("Filesystem 1024-blocks Used Available\n/dev/disk1 4096 1024 3072 25% /\n"),
        ]),
    );

    assert_eq!(backups::free_bytes().await, None);
    assert_eq!(backups::free_bytes().await, None);
    assert_eq!(backups::free_bytes().await, None);
    assert_eq!(backups::free_bytes().await, Some(3072 * 1024));
}

fn dumps_app() -> Application {
    app_with_folder("dumps")
}

#[laravel::test(app = dumps_app)]
async fn only_the_newest_database_dumps_are_kept(_app: Application) {
    let folder = fresh_folder();
    for day in 1..=7 {
        std::fs::write(folder.join(format!("db-backup-2026-12-0{day}.sqlite")), b"dump").unwrap();
    }
    std::fs::create_dir(folder.join("db-backup-folder")).unwrap();
    std::fs::write(folder.join("notes.txt"), b"keep").unwrap();

    backups::prune_database_dumps();

    let mut left = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    left.sort();
    assert_eq!(
        left,
        [
            "db-backup-2026-12-03.sqlite",
            "db-backup-2026-12-04.sqlite",
            "db-backup-2026-12-05.sqlite",
            "db-backup-2026-12-06.sqlite",
            "db-backup-2026-12-07.sqlite",
            "db-backup-folder",
            "notes.txt",
        ]
    );
}

fn default_folder_app() -> Application {
    app::testing::configure_on_sqlite()
        .with_env("WIREUP_BACKUP_PATH", " ")
        .create()
}

#[laravel::test(app = default_folder_app)]
async fn backups_default_to_the_storage_folder_and_read_saved_numbers(_app: Application) {
    assert_eq!(backups::directory(), laravel::config().app.storage_path("app/backups"));

    settings::update([("backups_to_keep".to_owned(), json!(" 7 "))])
        .await
        .unwrap();
    let current = app::services::site_settings::SiteSettings::current().await.unwrap();
    assert_eq!(backups::to_keep(&current), 7);
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn sizes_are_written_in_the_largest_whole_unit(_app: Application) {
    assert_eq!(backups::file_size(512), "512 B");
    assert_eq!(backups::file_size(1536), "1.5 KB");
    assert_eq!(backups::file_size(3 * 1024 * 1024 * 1024), "3.0 GB");
    assert_eq!(backups::file_size(5 * 1024_u64.pow(5)), "5120.0 TB");
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_backup_that_has_run_for_an_hour_is_called_stalled_and_failures_keep_the_end(app: Application) {
    backups::mark_running().await.unwrap();
    app.travel(61.minutes());
    assert_eq!(backups::state().await.status, "stalled");

    laravel::cache::put(backups::CACHE_KEY, &json!({ "status": "running" }), 60.seconds())
        .await
        .unwrap();
    assert_eq!(backups::state().await.status, "running");

    laravel::cache::put(backups::CACHE_KEY, &json!({ "file": "backup.zip" }), 60.seconds())
        .await
        .unwrap();
    assert_eq!(backups::state().await.status, "idle");

    backups::mark_failed(&format!("{}{}", "a".repeat(100), "b".repeat(2000)))
        .await
        .unwrap();
    let failed = backups::state().await;
    assert_eq!(failed.status, "failed");
    assert_eq!(failed.output, Some("b".repeat(2000)));
}

fn crowded_app() -> Application {
    app_with_folder("crowded")
}

#[laravel::test(app = crowded_app)]
async fn a_backup_is_refused_when_the_last_one_would_not_fit_again(_app: Application) {
    use laravel::process;

    let folder = fresh_folder();
    std::fs::File::create(folder.join("backup-2026-12-01-031500-manual.zip"))
        .unwrap()
        .set_len(1024 * 1024)
        .unwrap();
    let _disk = process::fake().with(
        "df -Pk *",
        process::result()
            .output("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk1 4096 3072 1 99% /\n"),
    );

    let error = backups::create(false).await.unwrap_err().to_string();

    assert_eq!(
        error,
        "There is not enough free disk space for another backup: 1.0 KB is free and the last backup took 1.0 MB."
    );
    assert_eq!(backups::all().len(), 1);
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn databases_are_named_by_driver_and_dump_urls_keep_only_connection_options(_app: Application) {
    use laravel::db::Driver;

    assert_eq!(backups::driver_label(Driver::Sqlite), "sqlite");
    assert_eq!(backups::driver_label(Driver::Postgres), "pgsql");
    assert_eq!(backups::driver_label(Driver::MySql), "mysql");
    assert_eq!(backups::driver_label(Driver::MariaDb), "mariadb");
    assert_eq!(
        backups::mysql_target("mysql://app%40site:p%40ss%2Fword@db.internal:3307/wire%2Dup?ssl-mode=REQUIRED"),
        Some(backups::MysqlTarget {
            host: "db.internal".to_owned(),
            port: 3307,
            user: "app@site".to_owned(),
            password: "p@ss/word".to_owned(),
            database: "wire-up".to_owned(),
        })
    );
    assert_eq!(
        backups::mysql_target("mysql://root@localhost/app"),
        Some(backups::MysqlTarget {
            host: "localhost".to_owned(),
            port: 3306,
            user: "root".to_owned(),
            password: String::new(),
            database: "app".to_owned(),
        })
    );
    assert_eq!(backups::mysql_target("mysql://root@localhost/"), None);
    assert_eq!(backups::mysql_target("not a url"), None);
    assert_eq!(
        backups::dump_url("postgres://app:secret@db/app?sslmode=require&pool_max=5&application_name=wire"),
        "postgres://app:secret@db/app?sslmode=require&application_name=wire"
    );
    assert_eq!(backups::dump_url("postgres://db/app?pool_max=5"), "postgres://db/app");
    assert_eq!(backups::postgres_url().as_deref(), Some("sqlite::memory:"));
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn postgres_is_dumped_and_loaded_with_its_own_tools(_app: Application) {
    use laravel::process;

    let folder = std::env::temp_dir().join(format!("wireup-pg-{}", laravel::str::random(8)));
    std::fs::create_dir_all(&folder).unwrap();
    let dump = folder.join("dump.sql");
    let processes = process::fake()
        .with(
            "pg_dump *",
            process::sequence([
                process::result(),
                process::result()
                    .error_output("server closed the connection")
                    .exit_code(1),
                process::result()
                    .output("partial")
                    .error_output("connection refused")
                    .exit_code(1),
                process::result().failed_to_start(std::io::ErrorKind::NotFound),
            ]),
        )
        .with(
            "psql *",
            process::sequence([
                process::result(),
                process::result().error_output("syntax error\n").exit_code(3),
                process::result().failed_to_start(std::io::ErrorKind::NotFound),
            ]),
        )
        .prevent_stray_processes();

    backups::dump_database_for("pgsql", &dump).await.unwrap();
    std::fs::write(&dump, b"earlier").unwrap();
    let kept = backups::dump_database_for("pgsql", &dump).await.unwrap_err();
    assert_eq!(std::fs::read(&dump).unwrap(), b"earlier");
    std::fs::remove_file(&dump).unwrap();
    let failed = backups::dump_database_for("pgsql", &dump).await.unwrap_err();
    let missing = backups::dump_database_for("pgsql", &dump).await.unwrap_err();
    let unsupported = backups::dump_database_for("oracle", &dump).await.unwrap_err();

    assert_eq!(kept.to_string(), "server closed the connection");
    assert_eq!(failed.to_string(), "partial\nconnection refused");
    assert!(missing.to_string().starts_with("pg_dump could not start: "));
    assert_eq!(
        unsupported.to_string(),
        "Automatic backups support MySQL, MariaDB, PostgreSQL and SQLite — not \"oracle\". Back up the database manually."
    );
    assert!(!dump.exists());

    backups::load_database_for("pgsql", &dump).await.unwrap();
    assert_eq!(
        backups::load_database_for("pgsql", &dump).await.unwrap_err(),
        "syntax error"
    );
    assert!(
        backups::load_database_for("pgsql", &dump)
            .await
            .unwrap_err()
            .starts_with("Restoring the database needs the psql command on the server: ")
    );
    assert_eq!(
        backups::load_database_for("oracle", &dump).await.unwrap_err(),
        "Restoring supports MySQL, MariaDB, PostgreSQL and SQLite — not \"oracle\". Restore the database manually."
    );
    processes
        .assert_ran_where(|process| {
            process.command().starts_with("pg_dump --no-owner ")
                && process.command().ends_with(" '--dbname=sqlite::memory:'")
        })
        .assert_ran_where(|process| {
            process
                .command()
                .starts_with("psql --quiet --single-transaction '--set=ON_ERROR_STOP=1'")
        });
    let _ = std::fs::remove_dir_all(folder);
}

fn mysql_target() -> backups::MysqlTarget {
    backups::MysqlTarget {
        host: "db.internal".to_owned(),
        port: 3307,
        user: "wire".to_owned(),
        password: "secret".to_owned(),
        database: "site".to_owned(),
    }
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn mysql_is_dumped_and_loaded_with_its_own_tools(_app: Application) {
    use laravel::process;

    let folder = std::env::temp_dir().join(format!("wireup-mysql-{}", laravel::str::random(8)));
    std::fs::create_dir_all(&folder).unwrap();
    let dump = folder.join("dump.sql");
    let processes = process::fake()
        .with(
            "mysqldump *",
            process::sequence([
                process::result(),
                process::result().error_output("Access denied").exit_code(2),
            ]),
        )
        .with(
            "mysql *",
            process::sequence([
                process::result(),
                process::result().error_output("ERROR 1064 near line 3\n").exit_code(1),
                process::result().failed_to_start(std::io::ErrorKind::NotFound),
            ]),
        )
        .prevent_stray_processes();
    let drops = backups::mysql_drops(&[
        ("users".to_owned(), "BASE TABLE".to_owned()),
        ("odd`name".to_owned(), "BASE TABLE".to_owned()),
        ("summary".to_owned(), "VIEW".to_owned()),
    ]);

    backups::dump_mysql_with(mysql_target(), &dump).await.unwrap();
    let refused = backups::dump_mysql_with(mysql_target(), &dump).await.unwrap_err();
    backups::load_mysql_with(mysql_target(), &drops, &dump).await.unwrap();
    let broken = backups::load_mysql_with(mysql_target(), &drops, &dump)
        .await
        .unwrap_err();
    let missing = backups::load_mysql_with(mysql_target(), &drops, &dump)
        .await
        .unwrap_err();

    assert_eq!(
        drops,
        "DROP TABLE IF EXISTS `users`;DROP TABLE IF EXISTS `odd``name`;DROP VIEW IF EXISTS `summary`;"
    );
    assert_eq!(refused.to_string(), "Access denied");
    assert_eq!(broken, "ERROR 1064 near line 3");
    assert!(missing.starts_with("Restoring the database needs the mysql command on the server: "));
    processes
        .assert_ran_where(|process| {
            process
                .command()
                .starts_with("mysqldump --single-transaction --quick --no-tablespaces '--result-file=")
                && process
                    .command()
                    .ends_with(" '--host=db.internal' '--port=3307' '--user=wire' site")
                && !process.command().contains("secret")
        })
        .assert_ran_where(|process| {
            process
                .command()
                .contains("SET FOREIGN_KEY_CHECKS=0;DROP TABLE IF EXISTS `users`;")
                && process.command().contains(&format!("\nsource {}", dump.display()))
                && process.command().ends_with(" site")
                && !process.command().contains("secret")
        });
    let _ = std::fs::remove_dir_all(folder);
}

#[laravel::test]
async fn restoring_mysql_replaces_the_tables_of_the_site_database(_app: Application) {
    use laravel::process;

    let processes = process::fake()
        .with("mysql *", process::result())
        .prevent_stray_processes();
    let restored = backups::load_database_for("mysql", std::path::Path::new("/tmp/dump.sql")).await;

    if backups::driver_name().unwrap() == "mysql" {
        restored.unwrap();
        processes.assert_ran_where(|process| process.command().contains("DROP TABLE IF EXISTS `users`;"));
    } else {
        assert!(restored.is_err());
        processes.assert_nothing_ran();
    }
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_failed_backup_is_posted_to_slack_and_a_mail_problem_is_only_logged(_app: Application) {
    use laravel::http::client;

    let logs = support::capture_logs();
    settings::update([
        ("contact_email".to_owned(), json!("owner@example.com")),
        ("mail_host".to_owned(), json!("127.0.0.1")),
        ("mail_port".to_owned(), json!(9)),
        ("mail_username".to_owned(), json!("postmaster")),
        ("mail_password".to_owned(), json!("secret-12345678")),
        ("mail_from_address".to_owned(), json!("site@example.com")),
        (
            "slack_webhook_url".to_owned(),
            json!("https://93.184.216.34/services/T/B/x"),
        ),
    ])
    .await
    .unwrap();
    let http = client::fake()
        .with(
            "https://93.184.216.34/*",
            client::sequence()
                .push(client::response())
                .push(client::response().status(500)),
        )
        .prevent_stray_requests();
    let current = app::services::site_settings::SiteSettings::current().await.unwrap();

    backups::notify_failure(&current, "disk <full> & gone", true).await;
    backups::notify_failure(&current, "disk full", false).await;

    let posted = http.sent();
    assert_eq!(posted.len(), 2);
    let payload: Value = serde_json::from_slice(posted[0].body()).unwrap();
    assert_eq!(payload["blocks"][1]["text"]["text"], "disk &lt;full&gt; &amp; gone");
    assert!(
        payload["text"]
            .as_str()
            .unwrap()
            .starts_with("The off-site copy of the ")
    );
    assert_eq!(
        logs.lines_containing("the backup failure email could not be sent")
            .len(),
        2
    );
    assert_eq!(
        logs.lines_containing("the backup failure could not be posted to Slack")
            .len(),
        1
    );
}

fn typed_database_app() -> Application {
    app::testing::configure_on_sqlite()
        .with_config(|config, _| {
            let default = config.database.default.clone();
            if let Some(connection) = config.database.connections.get_mut(&default) {
                connection.source = laravel::config::database::Source::Sqlite(
                    laravel::config::database::SqliteOptions::new().in_memory(true),
                );
            }
        })
        .create()
}

#[laravel::test(app = typed_database_app)]
async fn postgres_tools_need_the_connection_as_a_url(_app: Application) {
    let path = std::env::temp_dir().join("wireup-typed.sql");

    assert_eq!(backups::postgres_url(), None);
    assert_eq!(
        backups::dump_database_for("pgsql", &path)
            .await
            .unwrap_err()
            .to_string(),
        "Backups need the PostgreSQL connection given as DATABASE_URL."
    );
    assert_eq!(
        backups::load_database_for("pgsql", &path).await.unwrap_err(),
        "Restoring needs the PostgreSQL connection given as DATABASE_URL."
    );
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn restored_backups_bring_their_database_up_to_date(_app: Application) {
    use laravel::process;

    let processes = process::fake()
        .with(
            "* migrate --force",
            process::sequence([
                process::result(),
                process::result().error_output("no such table").exit_code(1),
            ]),
        )
        .prevent_stray_processes();

    backups::run_pending_migrations().await.unwrap();
    let error = backups::run_pending_migrations().await.unwrap_err();

    assert_eq!(
        error.to_string(),
        "The backup was restored, but bringing its database up to date failed: no such table"
    );
    processes.assert_ran_where(|process| process.command().ends_with(" migrate --force"));
}

fn blocked_archive_app() -> Application {
    app_with_folder("blocked-archive")
}

#[laravel::test(app = blocked_archive_app)]
async fn a_backup_that_cannot_be_written_leaves_nothing_behind(app: Application) {
    let folder = fresh_folder();
    app.travel_to("2026-12-10T03:15:00Z".parse::<laravel::time::Timestamp>().unwrap());
    let archive = folder.join(format!(
        "backup-{}-manual.zip",
        backups::stamp(laravel::now().timestamp())
    ));
    std::fs::create_dir_all(archive.join("taken")).unwrap();

    let error = backups::create(false).await.unwrap_err();

    assert_eq!(
        error.to_string(),
        format!("The backup file could not be created in {}.", folder.display())
    );
    assert!(backups::all().is_empty());
    assert!(
        std::fs::read_dir(&folder)
            .unwrap()
            .filter_map(Result::ok)
            .all(|entry| !entry.file_name().to_string_lossy().starts_with(".backup-"))
    );
}

fn remote_media_app() -> Application {
    app::testing::configure_on_sqlite()
        .with_env("WIREUP_BACKUP_PATH", "storage/framework/testing/backups/remote-media")
        .with_config(|config, _| {
            config.filesystems.disks.insert(
                "public".into(),
                laravel::config::filesystems::DiskConfig::S3(laravel::config::filesystems::S3Disk::new(
                    "media", "auto",
                )),
            );
        })
        .create()
}

#[laravel::test(app = remote_media_app)]
async fn media_kept_in_cloud_storage_is_left_out_of_the_archive(_app: Application) {
    fresh_folder();
    settings::update([("backup_include_files".to_owned(), json!(true))])
        .await
        .unwrap();

    let archive = backups::create(false).await.unwrap();

    let zip = zip::ZipArchive::new(std::fs::File::open(&archive).unwrap()).unwrap();
    assert!(zip.file_names().all(|name| !name.unwrap().starts_with("files/")));
    assert!(read_entry(&archive, "manifest.json").is_some());
}

fn zip_of(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, contents) in entries {
        zip.start_file(
            *name,
            zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
        std::io::Write::write_all(&mut zip, contents).unwrap();
    }
    zip.finish().unwrap();
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_database_entry_that_is_empty_or_damaged_is_not_restored(_app: Application) {
    let folder = std::env::temp_dir().join(format!("wireup-extract-{}", laravel::str::random(8)));
    std::fs::create_dir_all(&folder).unwrap();
    let target = folder.join("restored.sqlite");

    let empty = folder.join("empty.zip");
    zip_of(&empty, &[("database.sqlite", b"")]);
    assert_eq!(
        backups::extract_database(&empty, &target).unwrap_err(),
        "The database in this backup is empty or cannot be read, so nothing was restored."
    );

    let damaged = folder.join("damaged.zip");
    zip_of(&damaged, &[("database.sqlite", b"SQLite format 3 original")]);
    let mut bytes = std::fs::read(&damaged).unwrap();
    let at = bytes.windows(8).position(|window| window == b"original").unwrap();
    bytes[at] = b'O';
    std::fs::write(&damaged, bytes).unwrap();
    assert!(
        backups::extract_database(&damaged, &target)
            .unwrap_err()
            .starts_with("The database in this backup could not be unpacked, so nothing was restored: ")
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn restoring_files_skips_folders_and_paths_that_leave_the_disk(_app: Application) {
    let public = storage::fake("public").unwrap();
    let archive = std::env::temp_dir().join(format!("wireup-files-{}.zip", laravel::str::random(8)));
    zip_of(
        &archive,
        &[
            ("files/2026/logo.png", b"png"),
            ("files/2026/", b""),
            ("files/../escape.txt", b"nope"),
            ("manifest.json", b"{}"),
        ],
    );

    let restored = backups::restore_files(&archive).await.unwrap();

    assert_eq!(restored, 1);
    assert_eq!(public.get("2026/logo.png").await.unwrap(), "png".as_bytes());

    std::fs::write(&archive, b"not a zip").unwrap();
    assert!(backups::restore_files(&archive).await.is_err());
    let _ = std::fs::remove_file(archive);
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn an_archive_is_not_written_without_a_database_dump(_app: Application) {
    let folder = std::env::temp_dir().join(format!("wireup-archive-{}", laravel::str::random(8)));
    std::fs::create_dir_all(&folder).unwrap();
    let archive = folder.join("backup.zip");

    let error = backups::write_archive(&archive, &folder.join("missing.sql"), "sql", "manual")
        .await
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "The database dump came out empty, so the backup was stopped."
    );
    assert!(!archive.exists());
    let _ = std::fs::remove_dir_all(folder);
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_database_without_counters_is_restored_as_it_was_saved(_app: Application) {
    let folder = std::env::temp_dir().join(format!("wireup-plain-{}", laravel::str::random(8)));
    std::fs::create_dir_all(&folder).unwrap();
    let saved = folder.join("plain.sqlite");
    let source = laravel::db::manager()
        .connect(laravel::config::database::ConnectionConfig::new(format!(
            "sqlite://{}?mode=rwc",
            saved.display()
        )))
        .unwrap();
    source
        .query(laravel::db::AssertSqlSafe(
            "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT); INSERT INTO notes (body) VALUES ('kept')"
                .to_owned(),
        ))
        .unprepared()
        .await
        .unwrap();
    drop(source);

    backups::load_database_for("sqlite", &saved).await.unwrap();

    let live = laravel::db::default_connection().unwrap();
    let body = live
        .query(laravel::db::AssertSqlSafe("SELECT body FROM notes".to_owned()))
        .scalar::<String>()
        .await
        .unwrap();
    let tables = live
        .query(laravel::db::AssertSqlSafe(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'".to_owned(),
        ))
        .scalar::<i64>()
        .await
        .unwrap();
    assert_eq!(body.as_deref(), Some("kept"));
    assert_eq!(tables, Some(1));
    let _ = std::fs::remove_dir_all(folder);
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_failure_notice_is_emailed_when_mail_works(_app: Application) {
    settings::update([("contact_email".to_owned(), json!("owner@example.com"))])
        .await
        .unwrap();
    let mail = mail::fake();
    let current = app::services::site_settings::SiteSettings::current().await.unwrap();

    backups::notify_failure(&current, "disk full", false).await;

    mail.assert_sent_times::<BackupFailedEmail>(1);
    let brand = current.brand_name();
    mail.assert_sent_where::<BackupFailedEmail>(|sent| {
        let html = sent.html().unwrap_or_default();
        sent.subject() == format!("The automatic backup of {brand} failed")
            && html.contains("did not finish, so no new backup was made")
            && html.contains("Reason: disk full")
            && html.contains(&backups::settings_url())
    });

    settings::update([("contact_email".to_owned(), json!(""))])
        .await
        .unwrap();
    let without_contact = app::services::site_settings::SiteSettings::current().await.unwrap();
    backups::notify_failure(&without_contact, "disk full", false).await;

    mail.assert_sent_times::<BackupFailedEmail>(1);
}

fn migrations_lost_app() -> Application {
    app_with_folder("migrations-lost")
}

#[laravel::test(app = migrations_lost_app)]
async fn a_restore_cannot_be_planned_without_the_migration_history(_app: Application) {
    let folder = fresh_folder();
    zip_of(
        &folder.join("backup-2026-12-10-031500-manual.zip"),
        &[
            (
                "manifest.json",
                json!({ "database": "sqlite", "migrations": 1 }).to_string().as_bytes(),
            ),
            ("database.sqlite", b"SQLite format 3"),
        ],
    );
    laravel::db::default_connection()
        .unwrap()
        .query(laravel::db::AssertSqlSafe("DROP TABLE migrations".to_owned()))
        .unprepared()
        .await
        .unwrap();

    let error = backups::plan_restore("backup-2026-12-10-031500-manual.zip")
        .await
        .err()
        .unwrap();

    assert!(error.contains("migrations"), "{error}");
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn backup_settings_take_a_typed_number_and_a_finished_state_can_be_dismissed(app: Application) {
    let owner = owner().await;

    app.put("/admin/settings/backups")
        .acting_as(&owner)
        .json(json!({ "enabled": true, "frequency": "daily", "keep": " 4 ", "include_files": true }))
        .await
        .assert_redirect();
    assert_eq!(
        settings::uncached(&["backups_to_keep"]).await.unwrap()["backups_to_keep"],
        4
    );
    app.put("/admin/settings/backups")
        .acting_as(&owner)
        .json(json!({ "enabled": true, "frequency": "daily", "keep": null }))
        .await
        .assert_invalid_messages(&[("keep", "Keep between 1 and 30 backups.")]);

    backups::mark_pending().await.unwrap();
    assert_eq!(backups::state().await.status, "pending");
    app.delete("/admin/settings/backups/state")
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(backups::state().await.status, "idle");
}

fn job_app() -> Application {
    app_with_folder("job")
}

#[laravel::test(app = job_app)]
async fn the_backup_job_only_runs_a_requested_backup(app: Application) {
    fresh_folder();

    app.job(app::jobs::RunBackup { user_id: None }).await.assert_succeeded();

    assert!(backups::all().is_empty());
    assert_eq!(backups::state().await.status, "idle");
}

#[laravel::test(app = failing_app)]
async fn a_backup_job_that_fails_is_marked_failed_and_logged(_: Application) {
    backups::mark_pending().await.unwrap();

    app::jobs::RunBackup { user_id: None }.dispatch().await.ok();

    let state = backups::state().await;
    assert_eq!(state.status, "failed");
    assert!(state.output.is_some_and(|output| !output.is_empty()));
    assert!(logged("system.backup_failed").await);
}

fn restore_choices_app() -> Application {
    app_with_folder("restore-choices")
}

fn restore_damaged_app() -> Application {
    app_with_folder("restore-damaged")
}

fn restore_behind_app() -> Application {
    app_with_folder("restore-behind")
}

fn restore_blocked_app() -> Application {
    app_with_folder("restore-blocked")
}

async fn brand_name() -> Value {
    settings::uncached(&["brand_name"]).await.unwrap()["brand_name"].clone()
}

#[laravel::test(app = restore_choices_app)]
async fn a_restore_can_be_declined(app: Application) {
    fresh_folder();
    let archive = backups::create(false).await.unwrap();
    let file = archive.file_name().unwrap().to_string_lossy().into_owned();
    settings::update([("brand_name".to_owned(), json!("Kept"))])
        .await
        .unwrap();

    app.command(&format!("wireup:backup:restore {file}"))
        .expects_confirmation(
            format!("Replace this site's database and uploaded files with {file}?"),
            false,
        )
        .await
        .assert_successful()
        .assert_error_output_contains("Nothing was restored.");

    assert_eq!(brand_name().await, "Kept");
}

#[laravel::test(app = restore_damaged_app)]
async fn a_damaged_database_in_a_backup_is_rolled_back(app: Application) {
    let folder = fresh_folder();
    settings::update([("brand_name".to_owned(), json!("Kept"))])
        .await
        .unwrap();
    let migrations = app::services::site_bundle::applied_migrations().await.unwrap();
    zip_of(
        &folder.join("backup-2026-12-10-031500-manual.zip"),
        &[
            (
                "manifest.json",
                json!({ "database": "sqlite", "migrations": migrations })
                    .to_string()
                    .as_bytes(),
            ),
            (
                "database.sqlite",
                &[b"SQLite format 3\0".as_slice(), &[7_u8; 4096]].concat(),
            ),
        ],
    );

    app.command("wireup:backup:restore backup-2026-12-10-031500-manual.zip --force")
        .await
        .assert_failed()
        .assert_error_output_contains("The backup could not be restored, so the database was put back as it was.");

    assert_eq!(brand_name().await, "Kept");
    assert!(!folder.join(".restore.sqlite").exists());
}

#[laravel::test(app = restore_behind_app)]
async fn restoring_an_older_backup_runs_the_newer_migrations(app: Application) {
    fresh_folder();
    let processes = laravel::process::fake();
    let archive = backups::create(false).await.unwrap();
    let file = archive.file_name().unwrap().to_string_lossy().into_owned();
    laravel::db::table("migrations")
        .insert(laravel::db::values! { migration: "2099_01_01_000000_from_the_future", batch: 99 })
        .await
        .unwrap();

    app.command(&format!("wireup:backup:restore {file} --force"))
        .await
        .assert_successful();

    processes.assert_ran_where(|process| process.arguments() == ["migrate", "--force"]);
}

#[laravel::test(app = restore_blocked_app)]
async fn a_restore_stops_before_touching_the_database_when_it_cannot_unpack(app: Application) {
    let folder = fresh_folder();
    let archive = backups::create(false).await.unwrap();
    let file = archive.file_name().unwrap().to_string_lossy().into_owned();
    settings::update([("brand_name".to_owned(), json!("Kept"))])
        .await
        .unwrap();
    app.freeze_time();
    std::fs::create_dir_all(folder.join(".restore.sqlite")).unwrap();
    std::fs::create_dir_all(folder.join(format!(
        "db-backup-{}.sqlite",
        backups::stamp(laravel::now().timestamp())
    )))
    .unwrap();

    app.command(&format!("wireup:backup:restore {file} --force"))
        .await
        .assert_failed();

    assert_eq!(brand_name().await, "Kept");
}

fn damaged_dump_app() -> Application {
    app_with_folder("damaged-dump")
}

#[laravel::test(app = damaged_dump_app)]
async fn a_damaged_database_dump_is_not_restored(app: Application) {
    let folder = fresh_folder();
    let name = "db-backup-2026-12-11-120000-before-v0.1.0.sqlite";
    std::fs::write(folder.join(name), [7_u8; 4096]).unwrap();

    app.command(&format!("wireup:backup:restore-database {name} --force"))
        .await
        .assert_exit_code(1)
        .assert_error_output_missing("There is no sqlite database backup")
        .assert_error_output_missing("Restored the database");
}

fn weekly_app() -> Application {
    app_with_folder("weekly")
}

#[laravel::test(app = weekly_app)]
async fn a_weekly_backup_waits_until_six_days_have_passed(app: Application) {
    let folder = fresh_folder();
    settings::update([
        ("backups_enabled".to_owned(), json!(true)),
        ("backup_frequency".to_owned(), json!("weekly")),
    ])
    .await
    .unwrap();
    let recent = format!(
        "backup-{}-automatic.zip",
        backups::stamp(laravel::now().timestamp() - 48.hours())
    );
    std::fs::write(folder.join(&recent), b"recent").unwrap();

    app.command("wireup:backup:create --scheduled")
        .await
        .assert_successful();

    assert_eq!(backups::all().len(), 1);
}

#[laravel::test(app = failing_app)]
async fn a_failed_manual_backup_is_logged_without_an_email(app: Application) {
    settings::update([("contact_email".to_owned(), json!("owner@example.com"))])
        .await
        .unwrap();
    let mail = mail::fake();

    app.command("wireup:backup:create").await.assert_failed();

    mail.assert_nothing_sent();
    assert!(logged("system.backup_failed").await);
}

#[laravel::test]
async fn a_backup_copy_or_import_already_on_the_queue_is_not_queued_again(_app: Application) {
    use app::jobs::{CopyBackupOffsite, RunBackup, RunSiteImport};
    use laravel::queue;

    let queue = queue::fake();
    let import = || RunSiteImport {
        path: "bundle.zip".to_owned(),
        owner_id: None,
        delete_bundle: false,
    };

    for _ in 0..2 {
        RunBackup { user_id: None }.dispatch().await.unwrap();
        CopyBackupOffsite {
            file: "backup-2026-12-16-031500-automatic.zip".to_owned(),
        }
        .dispatch()
        .await
        .unwrap();
        import().dispatch().await.unwrap();
    }

    queue.assert_pushed_times::<RunBackup>(1);
    queue.assert_pushed_times::<CopyBackupOffsite>(1);
    queue.assert_pushed_times::<RunSiteImport>(1);
}

fn without_files_app() -> Application {
    app_with_folder("without-files")
}

#[laravel::test(app = without_files_app)]
async fn a_backup_without_files_holds_only_the_database(_app: Application) {
    fresh_folder();
    let public = storage::fake("public").unwrap();
    public.put("2026/12/hero.jpg", "jpeg bytes").await.unwrap();
    let private = storage::fake("local").unwrap();
    private.put("media/contract.pdf", "pdf bytes").await.unwrap();
    settings::update([("backup_include_files".to_owned(), json!(false))])
        .await
        .unwrap();

    let archive = backups::create(false).await.unwrap();

    let zip = zip::ZipArchive::new(std::fs::File::open(&archive).unwrap()).unwrap();
    let mut names = zip
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, ["database.sqlite", "manifest.json"]);
    let manifest: Value = serde_json::from_str(&read_entry(&archive, "manifest.json").unwrap()).unwrap();
    assert_eq!(manifest["files"], json!({ "count": 0, "bytes": 0 }));
}

fn private_files_app() -> Application {
    app_with_folder("private-files")
}

#[laravel::test(app = private_files_app)]
async fn private_documents_are_backed_up_and_restored_to_the_private_disk(app: Application) {
    fresh_folder();
    let public = storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    private.put("media/contract.pdf", "pdf bytes").await.unwrap();
    private.put("elsewhere/notes.txt", "not media").await.unwrap();
    settings::update([("backup_include_files".to_owned(), json!(true))])
        .await
        .unwrap();
    let archive = backups::create(false).await.unwrap();
    let file = archive.file_name().unwrap().to_string_lossy().into_owned();

    assert_eq!(
        read_entry(&archive, "private-files/media/contract.pdf").unwrap(),
        "pdf bytes"
    );
    assert_eq!(read_entry(&archive, "private-files/elsewhere/notes.txt"), None);
    assert_eq!(read_entry(&archive, "files/media/contract.pdf"), None);

    private.delete("media/contract.pdf").await.unwrap();
    app.command(&format!("wireup:backup:restore {file} --force"))
        .await
        .assert_successful();

    assert_eq!(private.get("media/contract.pdf").await.unwrap(), "pdf bytes".as_bytes());
    assert!(!public.exists("media/contract.pdf").await.unwrap());
}

fn remote_private_app() -> Application {
    app::testing::configure_on_sqlite()
        .with_env("WIREUP_BACKUP_PATH", "storage/framework/testing/backups/remote-private")
        .with_config(|config, _| {
            config.filesystems.disks.insert(
                "local".into(),
                laravel::config::filesystems::DiskConfig::S3(laravel::config::filesystems::S3Disk::new(
                    "private", "auto",
                )),
            );
        })
        .create()
}

#[laravel::test(app = remote_private_app)]
async fn private_documents_in_cloud_storage_are_left_out_of_the_archive(_app: Application) {
    fresh_folder();
    let public = storage::fake("public").unwrap();
    public.put("2026/12/hero.jpg", "jpeg bytes").await.unwrap();
    settings::update([("backup_include_files".to_owned(), json!(true))])
        .await
        .unwrap();

    let archive = backups::create(false).await.unwrap();

    let zip = zip::ZipArchive::new(std::fs::File::open(&archive).unwrap()).unwrap();
    assert!(
        zip.file_names()
            .all(|name| !name.unwrap().starts_with("private-files/"))
    );
    assert_eq!(read_entry(&archive, "files/2026/12/hero.jpg").unwrap(), "jpeg bytes");
}

fn command_line_app() -> Application {
    app_with_folder("command-line")
}

#[laravel::test(app = command_line_app)]
async fn a_backup_made_from_the_command_line_is_logged_and_says_where_it_went(app: Application) {
    let folder = fresh_folder();
    let mail = mail::fake();

    app.command("wireup:backup:create")
        .await
        .assert_successful()
        .assert_error_output_contains("Backed up to ");

    let made = backups::all();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].kind, "manual");
    assert!(folder.join(&made[0].file).is_file());
    assert!(logged("system.backup_created").await);
    mail.assert_nothing_sent();
}

fn nightly_app() -> Application {
    app_with_folder("nightly")
}

#[laravel::test(app = nightly_app)]
async fn the_automatic_backup_runs_at_three_at_the_sites_own_minute(app: Application) {
    fresh_folder();
    settings::update([("backups_enabled".to_owned(), json!(true))])
        .await
        .unwrap();
    let minute = app::console::stagger_minute(&laravel::config().app.base_path);
    let due: laravel::time::Timestamp = format!("2030-06-15T03:{minute:02}:00Z").parse().unwrap();

    app.travel_to(due - 1.minutes());
    app.command("schedule:run").await.assert_successful();
    assert!(backups::all().is_empty());

    app.travel(1.minutes());
    app.command("schedule:run").await.assert_successful();
    let made = backups::all();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].kind, "automatic");
}

fn restore_unsaved_app() -> Application {
    app_with_folder("restore-unsaved")
}

#[laravel::test(app = restore_unsaved_app)]
async fn a_restore_changes_nothing_when_the_current_database_cannot_be_saved_first(app: Application) {
    let folder = fresh_folder();
    let archive = backups::create(false).await.unwrap();
    let file = archive.file_name().unwrap().to_string_lossy().into_owned();
    settings::update([("brand_name".to_owned(), json!("Kept"))])
        .await
        .unwrap();
    app.freeze_time();
    std::fs::create_dir_all(folder.join(format!(
        "db-backup-{}.sqlite",
        backups::stamp(laravel::now().timestamp())
    )))
    .unwrap();

    app.command(&format!("wireup:backup:restore {file} --force"))
        .await
        .assert_failed()
        .assert_error_output_contains("The current database could not be saved first, so nothing was restored");

    assert_eq!(brand_name().await, "Kept");
    assert!(!folder.join(".restore.sqlite").exists());
}
