use std::path::{Path, PathBuf};
use std::process::Command;

use app::jobs::RunSystemUpdate;
use app::models::{Role, User};
use app::services::settings;
use app::services::updater::{self, UpdateCompletedEmail};
use app::services::updates::{self, CHECKSUMS, SIGNATURE};
use laravel::http::client::{self, FakeHandler, HttpFake};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::support;

const TAG: &str = "v99.0.0";

fn folder(name: &str) -> String {
    format!("storage/framework/testing/updater/{name}")
}

fn app_in(name: &str) -> Application {
    app_with(name, &[])
}

fn app_with(name: &str, overrides: &[(&str, &str)]) -> Application {
    let root = folder(name);
    let mut env = vec![
        ("WIREUP_BINARY_PATH", format!("{root}/install/wireup")),
        ("WIREUP_BUILD_PATH", format!("{root}/install/public/build")),
        ("WIREUP_VIEWS_PATH", format!("{root}/install/resources/views")),
        ("WIREUP_UPDATES_PATH", format!("{root}/work")),
        ("WIREUP_SERVER_UPDATE_LOCK", format!("{root}/update.lock")),
        ("WIREUP_RELEASE_SIGNERS", format!("{root}/allowed_signers")),
        ("WIREUP_BACKUP_PATH", format!("{root}/backups")),
    ];
    for (key, value) in overrides {
        env.retain(|(existing, _)| existing != key);
        env.push((key, (*value).to_owned()));
    }

    env.into_iter()
        .fold(app::testing::configure_on_sqlite(), |builder, (key, value)| {
            builder.with_env(key, value)
        })
        .create()
}

fn installed_app() -> Application {
    app_in("installed")
}

fn unsigned_app() -> Application {
    app_in("unsigned")
}

fn broken_app() -> Application {
    app_in("broken")
}

fn root() -> PathBuf {
    updater::work_path().parent().unwrap().to_path_buf()
}

fn write(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

fn run(command: &mut Command) {
    assert!(command.status().unwrap().success());
}

fn key(root: &Path, name: &str) -> PathBuf {
    let key = root.join(name);
    run(Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", name, "-f"])
        .arg(&key));

    key
}

fn trust(root: &Path, key: &Path) {
    let public = std::fs::read_to_string(key.with_extension("pub")).unwrap();
    write(
        &root.join("allowed_signers"),
        &format!("{} namespaces=\"{}\" {public}", updater::PRINCIPAL, updater::NAMESPACE),
    );
}

fn sign(root: &Path, key: &Path, checksums: &str) -> String {
    let message = root.join("message");
    write(&message, &updater::signed_message(TAG, checksums));
    run(Command::new("ssh-keygen")
        .args(["-q", "-Y", "sign", "-n", updater::NAMESPACE, "-f"])
        .arg(key)
        .arg(&message));

    std::fs::read_to_string(message.with_extension("sig")).unwrap()
}

struct Release {
    archive: Vec<u8>,
    checksums: String,
    signature: String,
}

fn install_current() {
    write(&updater::binary_path(), "old binary");
    write(&updater::build_path().join("manifest.json"), "{\"old\":true}");
    write(&updater::views_path().join("old.html"), "old");
}

fn release(migrate_exit: u8, signed_by_trusted_key: bool) -> Release {
    release_running(
        &format!("echo \"migrations ran: $*\"\nexit {migrate_exit}"),
        signed_by_trusted_key,
    )
}

fn release_running(script: &str, signed_by_trusted_key: bool) -> Release {
    let archive = package(&[
        ("wireup", &format!("#!/bin/sh\n{script}\n")),
        ("public/build/manifest.json", "{\"new\":true}"),
        ("public/build/assets/app.js", "new script"),
        ("resources/views/new.html", "new"),
    ]);
    let checksums = checksum_line(&archive);

    signed(archive, checksums, signed_by_trusted_key)
}

fn package_folder(files: &[(&str, &str)]) -> PathBuf {
    let package = root().join("package");
    let _ = std::fs::remove_dir_all(&package);
    for (name, contents) in files {
        write(&package.join(name), contents);
    }

    package
}

fn pack(package: &Path) -> Vec<u8> {
    let archive = root().join(updates::archive_name());
    run(Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(package)
        .arg("."));

    std::fs::read(archive).unwrap()
}

fn package(files: &[(&str, &str)]) -> Vec<u8> {
    pack(&package_folder(files))
}

fn checksum_line(archive: &[u8]) -> String {
    format!(
        "{}  {}\n",
        hex::encode(Sha256::digest(archive)),
        updates::archive_name()
    )
}

fn signed(archive: Vec<u8>, checksums: String, by_trusted_key: bool) -> Release {
    let root = root();
    let trusted = key(&root, "trusted");
    trust(&root, &trusted);
    let signer = if by_trusted_key {
        trusted
    } else {
        key(&root, "stranger")
    };
    let signature = sign(&root, &signer, &checksums);

    Release {
        archive,
        checksums,
        signature,
    }
}

fn download_url(name: &str) -> String {
    format!("https://downloads.example.test/{name}")
}

fn release_listing() -> FakeHandler {
    let assets = [updates::archive_name(), CHECKSUMS.to_owned(), SIGNATURE.to_owned()]
        .map(|name| json!({ "name": name, "browser_download_url": download_url(&name) }));

    client::response()
        .status(200)
        .json(json!({ "tag_name": TAG, "assets": assets }))
        .into()
}

fn github_answering(
    listing: impl Into<FakeHandler>,
    archive: impl Into<FakeHandler>,
    checksums: impl Into<FakeHandler>,
    signature: impl Into<FakeHandler>,
) -> HttpFake {
    client::fake()
        .with(
            &format!("https://api.github.com/repos/wire-up-dev/wire-up-rs/releases/tags/{TAG}"),
            listing,
        )
        .with(&download_url(&updates::archive_name()), archive)
        .with(&download_url(CHECKSUMS), checksums)
        .with(&download_url(SIGNATURE), signature)
        .prevent_stray_requests()
}

fn github(release: Release) -> HttpFake {
    github_answering(
        release_listing(),
        client::response().status(200).body(release.archive),
        client::response().status(200).body(release.checksums),
        client::response().status(200).body(release.signature),
    )
}

struct Prepared {
    mail: laravel::mail::MailFake,
    _disk: laravel::process::ProcessFake,
}

impl std::ops::Deref for Prepared {
    type Target = laravel::mail::MailFake;

    fn deref(&self) -> &Self::Target {
        &self.mail
    }
}

fn roomy_disk() -> laravel::process::ProcessFake {
    disk_with_free_kilobytes(100_000_000)
}

fn disk_with_free_kilobytes(available: u64) -> laravel::process::ProcessFake {
    laravel::process::fake().with(
        "df *",
        laravel::process::result().output(format!(
            "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk1 200000000 1000 {available} 1% /\n"
        )),
    )
}

async fn prepare() -> Prepared {
    reset().await;

    Prepared {
        mail: mail::fake(),
        _disk: roomy_disk(),
    }
}

async fn reset() {
    let _ = std::fs::remove_dir_all(root());
    install_current();
    settings::update([("contact_email".to_owned(), json!("owner@example.com"))])
        .await
        .unwrap();
    updates::write_state("pending", TAG, None, None, false, None)
        .await
        .unwrap();
}

#[laravel::test(app = installed_app)]
async fn a_signed_release_replaces_the_binary_assets_and_views_and_emails_the_owner(_app: Application) {
    let mail = prepare().await;
    let http = github(release(0, true));
    let dumps = app::services::backups::directory();
    for day in 1..=5 {
        write(&dumps.join(format!("db-backup-2020-01-0{day}-000000.sqlite")), "");
    }

    updater::run(TAG).await.unwrap();

    let state = updates::state().await;
    assert_eq!(state.status, "finished", "{:?}", state.output);
    assert!(!updater::work_path().join("previous").exists());
    let kept = std::fs::read_dir(&dumps)
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("db-backup-")
        })
        .count();
    assert_eq!(kept, 5);
    assert!(!dumps.join("db-backup-2020-01-01-000000.sqlite").exists());
    assert!(
        std::fs::read_to_string(updater::binary_path())
            .unwrap()
            .contains("migrations ran")
    );
    assert_eq!(
        std::fs::read_to_string(updater::build_path().join("manifest.json")).unwrap(),
        "{\"new\":true}"
    );
    assert!(updater::views_path().join("new.html").is_file());
    assert!(!updater::views_path().join("old.html").exists());
    assert_eq!(
        std::fs::read_to_string(updater::build_path().join("assets/app.js")).unwrap(),
        "new script"
    );
    assert!(
        std::fs::read_dir(app::services::backups::directory())
            .unwrap()
            .any(|entry| entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(&format!("-before-{TAG}.")))
    );
    mail.assert_sent_where::<UpdateCompletedEmail>(|sent| sent.subject().contains("has been updated to v99.0.0"));
    http.assert_sent(|request| {
        request.url().ends_with(&format!("/releases/tags/{TAG}"))
            && request.has_header("accept", "application/vnd.github+json")
    });
}

#[laravel::test(app = unsigned_app)]
async fn a_release_signed_by_an_unknown_key_is_refused_before_anything_changes(_app: Application) {
    let mail = prepare().await;
    let http = github(release(0, false));

    updater::run(TAG).await.unwrap();

    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.step.as_deref(), Some("Checking the signature"));
    assert!(state.output.unwrap_or_default().contains("not signed by a trusted key"));
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");
    assert!(!http.sent().iter().any(|sent| sent.url().ends_with(".tar.gz")));
    mail.assert_sent_where::<UpdateCompletedEmail>(|sent| sent.subject().contains("update to v99.0.0 failed"));
}

#[laravel::test(app = broken_app)]
async fn a_failed_migration_puts_the_previous_version_back(_app: Application) {
    let _mail = prepare().await;
    let _http = github(release(1, true));

    updater::run(TAG).await.unwrap();

    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.step.as_deref(), Some("Updating the database"));
    assert!(state.output.unwrap_or_default().contains("migrations ran"));
    assert_eq!(state.rolled_back_to, Some(updates::current_version()));
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");
    assert!(updater::views_path().join("old.html").is_file());
    assert!(!updater::views_path().join("new.html").exists());
}

#[test]
fn checksums_are_read_per_file_and_only_long_running_processes_restart() {
    let hash = "a".repeat(64);
    let checksums = format!(
        "{hash}  wireup-x86_64-linux.tar.gz\n{}  *other.tar.gz\n",
        "b".repeat(64)
    );

    assert_eq!(
        updater::expected_checksum(&checksums, "wireup-x86_64-linux.tar.gz"),
        Some(hash)
    );
    assert_eq!(
        updater::expected_checksum(&checksums, "other.tar.gz"),
        Some("b".repeat(64))
    );
    assert_eq!(updater::expected_checksum(&checksums, "missing.tar.gz"), None);

    let arguments = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert!(updater::restarts_on_update(&arguments("wireup")));
    assert!(updater::restarts_on_update(&arguments("wireup serve")));
    assert!(updater::restarts_on_update(&arguments(
        "wireup queue:work --queue=system"
    )));
    assert!(!updater::restarts_on_update(&arguments(
        "wireup queue:work --stop-when-empty"
    )));
    assert!(!updater::restarts_on_update(&arguments("wireup migrate --force")));
    assert!(updater::restarts_on_update(&arguments("wireup schedule:work")));
    assert!(updater::restarts_on_update(&arguments("wireup --verbose")));
    assert!(!updater::restarts_on_update(&arguments("wireup --verbose migrate")));
}

fn command_app() -> Application {
    app_in("command")
}

fn busy_app() -> Application {
    app_in("busy")
}

#[laravel::test(app = command_app)]
async fn the_update_command_installs_a_tag_and_says_when_it_is_already_current(app: Application) {
    let _mail = prepare().await;
    updates::clear_state().await.unwrap();
    let _http = github(release(0, true));

    app.command(&format!("wireup:update --tag {}", updates::current_version()))
        .await
        .assert_successful()
        .assert_error_output_contains("Already up to date.");
    app.command("wireup:update --tag latest")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("latest is not a release tag like v1.2.3.");

    app.command(&format!("wireup:update --tag {TAG}"))
        .await
        .assert_successful()
        .assert_error_output_contains("Wire Up is now on v99.0.0.");
    assert!(
        std::fs::read_to_string(updater::binary_path())
            .unwrap()
            .contains("migrations ran")
    );
}

#[laravel::test(app = busy_app)]
async fn the_update_command_waits_its_turn_when_another_site_is_updating(app: Application) {
    let _mail = prepare().await;
    updates::clear_state().await.unwrap();
    let _http = client::fake().prevent_stray_requests();
    let held = updater::ServerLock::try_acquire().unwrap();
    assert!(held.is_some());

    app.command(&format!("wireup:update --tag {TAG}"))
        .await
        .assert_exit_code(75)
        .assert_error_output_contains("Another site on this server is updating");
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");

    drop(held);
    updates::write_state("running", TAG, None, None, false, None)
        .await
        .unwrap();
    app.command(&format!("wireup:update --tag {TAG}"))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("Another update is already running.");
}

fn job_app() -> Application {
    app_in("job")
}

fn job_failure_app() -> Application {
    app_in("job-failure")
}

fn early_job_failure_app() -> Application {
    app_in("early-job-failure")
}

fn unsent_email_app() -> Application {
    app_in("unsent-email")
}

#[laravel::test(app = job_app)]
async fn the_update_job_skips_a_tag_that_is_no_longer_pending(_: Application) {
    let mail = prepare().await;
    let _http = client::fake().prevent_stray_requests();

    RunSystemUpdate::dispatch_sync(RunSystemUpdate {
        tag: "v98.0.0".to_owned(),
    })
    .await
    .unwrap();

    assert_eq!(updates::state().await.status, "pending");
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");
    mail.assert_nothing_sent();
}

#[laravel::test(app = job_failure_app)]
async fn a_failed_update_job_is_reported_once_and_only_when_nothing_else_handled_it(_: Application) {
    let mail = prepare().await;

    updates::write_state("running", TAG, Some("Downloading the release"), None, false, None)
        .await
        .unwrap();
    let held = updater::ServerLock::try_acquire().unwrap();
    updater::record_job_failure(TAG, "timed out").await;
    assert_eq!(updates::state().await.status, "running");
    drop(held);

    updater::record_job_failure(TAG, "timed out").await;
    let failed = updates::state().await;
    assert_eq!(failed.status, "failed");
    assert_eq!(failed.step.as_deref(), Some("Downloading the release"));
    assert_eq!(failed.output.as_deref(), Some("timed out"));
    mail.assert_sent_where::<UpdateCompletedEmail>(|sent| sent.subject().contains("update to v99.0.0 failed"));

    updater::record_job_failure(TAG, "a later retry").await;
    assert_eq!(updates::state().await.output.as_deref(), Some("timed out"));
    mail.assert_sent_times::<UpdateCompletedEmail>(1);

    updates::write_state("pending", &updates::current_version(), None, None, false, None)
        .await
        .unwrap();
    updater::record_job_failure(&updates::current_version(), "leftover retry").await;
    assert_eq!(updates::state().await.status, "pending");
    mail.assert_sent_times::<UpdateCompletedEmail>(1);
}

fn stalled_app() -> Application {
    app_in("stalled")
}

#[laravel::test(app = stalled_app)]
async fn a_long_update_is_not_called_stalled_while_it_holds_the_lock(app: Application) {
    let _mail = prepare().await;
    updates::write_state("running", TAG, Some("Running database migrations"), None, false, None)
        .await
        .unwrap();
    app.travel(31.minutes());

    let held = updater::ServerLock::try_acquire().unwrap();
    assert_eq!(updates::state().await.status, "running");

    drop(held);
    assert_eq!(updates::state().await.status, "stalled");
}

fn slow_app() -> Application {
    let root = folder("slow");

    app::testing::configure_on_sqlite()
        .with_env("WIREUP_BINARY_PATH", format!("{root}/install/wireup"))
        .with_env("WIREUP_BUILD_PATH", format!("{root}/install/public/build"))
        .with_env("WIREUP_VIEWS_PATH", format!("{root}/install/resources/views"))
        .with_env("WIREUP_UPDATES_PATH", format!("{root}/work"))
        .with_env("WIREUP_SERVER_UPDATE_LOCK", format!("{root}/update.lock"))
        .with_env("WIREUP_RELEASE_SIGNERS", format!("{root}/allowed_signers"))
        .with_env("WIREUP_BACKUP_PATH", format!("{root}/backups"))
        .with_env("WIREUP_UPDATE_STEP_SECONDS", "1")
        .create()
}

#[laravel::test(app = slow_app)]
async fn a_migration_that_runs_out_of_time_is_rolled_back(_: Application) {
    let _mail = prepare().await;
    let _http = github(release_running("sleep 5", true));

    updater::run(TAG).await.unwrap();

    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.step.as_deref(), Some("Updating the database"));
    assert!(state.output.unwrap_or_default().contains("was stopped"));
    assert_eq!(state.rolled_back_to, Some(updates::current_version()));
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn install_paths_default_to_the_folders_of_the_running_site(_app: Application) {
    let base = &laravel::config().app.base_path;

    assert_eq!(updater::binary_path(), std::env::current_exe().unwrap());
    assert_eq!(updater::build_path(), base.join("public/build"));
    assert_eq!(updater::views_path(), base.join("resources/views"));
    assert_eq!(updater::work_path(), base.join("storage/app/updates"));
    assert_eq!(updater::lock_path(), std::env::temp_dir().join("wireup-update.lock"));
}

fn signers_app() -> Application {
    app_in("signers")
}

#[laravel::test(app = signers_app)]
async fn signatures_are_checked_against_the_signers_file_or_the_built_in_key(_app: Application) {
    let _ = std::fs::remove_dir_all(root());
    std::fs::create_dir_all(root()).unwrap();
    let checksums = "abc  wireup.tar.gz\n";
    let site_key = key(&root(), "site");
    let signature = sign(&root(), &site_key, checksums);

    assert_eq!(
        updater::verify_signature(TAG, checksums, &signature).await,
        Err("The v99.0.0 release is not signed by a trusted key, so the update did not start.".to_owned())
    );

    trust(&root(), &site_key);
    assert_eq!(updater::verify_signature(TAG, checksums, &signature).await, Ok(()));
    assert!(
        updater::verify_signature("v99.0.1", checksums, &signature)
            .await
            .is_err()
    );
    assert!(
        updater::verify_signature(TAG, "abd  wireup.tar.gz\n", &signature)
            .await
            .is_err()
    );
    let message = root().join("other-namespace");
    write(&message, &updater::signed_message(TAG, checksums));
    run(Command::new("ssh-keygen")
        .args(["-q", "-Y", "sign", "-n", "file", "-f"])
        .arg(&site_key)
        .arg(&message));
    let other_namespace = std::fs::read_to_string(message.with_extension("sig")).unwrap();
    assert!(
        updater::verify_signature(TAG, checksums, &other_namespace)
            .await
            .is_err()
    );
    assert_eq!(
        updater::verify_signature(TAG, checksums, " \n").await,
        Err("The v99.0.0 release is not signed by a trusted key, so the update did not start.".to_owned())
    );
    assert!(std::fs::read_dir(updater::work_path()).unwrap().next().is_none());
}

fn unwritable_app() -> Application {
    app_with("unwritable", &[("WIREUP_UPDATES_PATH", "Cargo.toml/work")])
}

#[laravel::test(app = unwritable_app)]
async fn an_update_stops_before_downloading_when_its_folder_cannot_be_made(_app: Application) {
    let mail = mail::fake();
    let _disk = roomy_disk();
    let http = client::fake().prevent_stray_requests();
    let _ = std::fs::remove_dir_all(folder("unwritable"));
    install_current();
    updates::write_state("pending", TAG, None, None, false, None)
        .await
        .unwrap();

    let refused = updater::verify_signature(TAG, "abc", "signature").await.unwrap_err();
    updater::run(TAG).await.unwrap();

    assert!(refused.contains("Not a directory"), "{refused}");
    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.step.as_deref(), Some("Preparing"));
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");
    http.assert_nothing_sent();
    mail.assert_nothing_sent();
}

fn read_only_app() -> Application {
    app_in("read-only")
}

#[laravel::test(app = read_only_app)]
async fn a_signature_cannot_be_checked_in_a_folder_that_cannot_be_written(_app: Application) {
    use std::os::unix::fs::PermissionsExt as _;

    let work = updater::work_path();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o555)).unwrap();

    let refused = updater::verify_signature(TAG, "abc", "signature").await.unwrap_err();

    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(refused.contains("Permission denied"), "{refused}");
}

fn lockless_app() -> Application {
    app_with("lockless", &[("WIREUP_SERVER_UPDATE_LOCK", "Cargo.toml/update.lock")])
}

#[laravel::test(app = lockless_app)]
async fn without_a_usable_lock_file_updates_go_ahead_unlocked(_app: Application) {
    let lock = updater::ServerLock::try_acquire();

    assert!(matches!(lock, Some(None)));
}

fn shared_lock_app() -> Application {
    app_in("shared-lock")
}

#[laravel::test(app = shared_lock_app)]
async fn a_lock_file_the_site_cannot_write_still_keeps_updates_apart(_app: Application) {
    use std::os::unix::fs::PermissionsExt as _;

    let _ = std::fs::remove_dir_all(root());
    write(&updater::lock_path(), "");
    std::fs::set_permissions(updater::lock_path(), std::fs::Permissions::from_mode(0o444)).unwrap();

    let held = updater::ServerLock::try_acquire();
    let second = updater::ServerLock::try_acquire();

    assert!(matches!(held, Some(Some(_))));
    assert!(second.is_none());
}

fn full_disk_app() -> Application {
    app_in("full-disk")
}

#[laravel::test(app = full_disk_app)]
async fn an_update_does_not_start_without_enough_free_space(_app: Application) {
    reset().await;
    let mail = mail::fake();
    let http = client::fake().prevent_stray_requests();
    let disk = disk_with_free_kilobytes(100);

    updater::run(TAG).await.unwrap();

    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.step.as_deref(), Some("Checking free disk space"));
    assert_eq!(
        state.output.as_deref(),
        Some("Only 100 KB is free on the server. An update needs at least 500 MB, so it did not start.")
    );
    http.assert_nothing_sent();
    disk.assert_ran_where(|process| process.command().starts_with("df -Pk "));
    mail.assert_sent_times::<UpdateCompletedEmail>(1);
}

fn downloads_app() -> Application {
    app_in("downloads")
}

async fn failure_after(http: HttpFake) -> (String, String) {
    updater::run(TAG).await.unwrap();
    drop(http);
    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");

    (state.step.unwrap_or_default(), state.output.unwrap_or_default())
}

#[laravel::test(app = downloads_app)]
async fn a_release_that_cannot_be_downloaded_or_trusted_changes_nothing(_app: Application) {
    let ok = |body: &str| client::response().status(200).body(body.to_owned());
    let archive_name = updates::archive_name();
    let _mail = mail::fake();
    let _disk = roomy_disk();

    reset().await;
    let (step, output) = failure_after(github_answering(404, 404, 404, 404)).await;
    assert_eq!(step, "Downloading the release");
    assert_eq!(
        output,
        format!("https://api.github.com/repos/wire-up-dev/wire-up-rs/releases/tags/{TAG} answered 404 Not Found.")
    );

    reset().await;
    let (step, output) = failure_after(github_answering(client::failed_connection(), 404, 404, 404)).await;
    assert_eq!(step, "Downloading the release");
    assert!(!output.is_empty());

    reset().await;
    let (_, output) = failure_after(github_answering(ok("not json"), 404, 404, 404)).await;
    assert!(output.starts_with("expected ident"), "{output}");

    reset().await;
    let (_, output) = failure_after(github_answering(json!({ "assets": [] }), 404, 404, 404)).await;
    assert_eq!(output, format!("The {TAG} release has no {archive_name}."));

    reset().await;
    let (_, output) = failure_after(github_answering(release_listing(), 404, 500, 404)).await;
    assert_eq!(
        output,
        format!("{} answered 500 Internal Server Error.", download_url(CHECKSUMS))
    );

    reset().await;
    let (_, output) = failure_after(github_answering(
        release_listing(),
        404,
        ok("checksums"),
        client::failed_connection(),
    ))
    .await;
    assert!(!output.is_empty());

    reset().await;
    let unlisted = signed(Vec::new(), format!("{}  other.tar.gz\n", "a".repeat(64)), true);
    let (step, output) = failure_after(github_answering(
        release_listing(),
        404,
        ok(&unlisted.checksums),
        ok(&unlisted.signature),
    ))
    .await;
    assert_eq!(step, "Checking the signature");
    assert_eq!(output, format!("{CHECKSUMS} has no line for {archive_name}."));

    for archive in [client::response().status(404).into(), client::failed_connection()] {
        reset().await;
        let listed = release(0, true);
        let (step, output) = failure_after(github_answering(
            release_listing(),
            archive,
            ok(&listed.checksums),
            ok(&listed.signature),
        ))
        .await;
        assert_eq!(step, "Downloading the release");
        assert!(!output.is_empty());
    }

    reset().await;
    let mut tampered = release(0, true);
    tampered.archive.push(0);
    let (step, output) = failure_after(github(tampered)).await;
    assert_eq!(step, "Checking the signature");
    assert_eq!(output, format!("{archive_name} does not match its signed checksum."));

    reset().await;
    let (step, output) = failure_after(github(signed(
        b"not a tarball".to_vec(),
        checksum_line(b"not a tarball"),
        true,
    )))
    .await;
    assert_eq!(step, "Unpacking the release");
    assert!(!output.is_empty());

    reset().await;
    let incomplete = package(&[
        ("public/build/manifest.json", "{}"),
        ("resources/views/new.html", "new"),
    ]);
    let checksums = checksum_line(&incomplete);
    let (step, output) = failure_after(github(signed(incomplete, checksums, true))).await;
    assert_eq!(step, "Unpacking the release");
    assert_eq!(
        output,
        format!("{archive_name} does not hold wireup, public/build and resources/views.")
    );

    reset().await;
    let unbuilt = package(&[
        ("wireup", "#!/bin/sh\n"),
        ("public/build/assets/app.js", "new script"),
        ("resources/views/new.html", "new"),
    ]);
    let checksums = checksum_line(&unbuilt);
    let (step, output) = failure_after(github(signed(unbuilt, checksums, true))).await;
    assert_eq!(step, "Unpacking the release");
    assert_eq!(
        output,
        format!("{archive_name} does not hold wireup, public/build and resources/views.")
    );
    assert_eq!(
        std::fs::read_to_string(updater::build_path().join("manifest.json")).unwrap(),
        "{\"old\":true}"
    );
}

fn locked_folder_app() -> Application {
    app_in("locked-folder")
}

#[laravel::test(app = locked_folder_app)]
async fn an_update_whose_files_cannot_be_written_stops_before_installing(_app: Application) {
    use std::os::unix::fs::PermissionsExt as _;

    let lock_folder = |mode: u32| {
        std::fs::set_permissions(updater::work_path().join(TAG), std::fs::Permissions::from_mode(mode)).unwrap();
    };

    let _mail = prepare().await;
    let first = release(0, true);
    write(&updater::work_path().join(TAG).join("left-over"), "");
    lock_folder(0o555);
    let (step, output) = failure_after(github(first)).await;
    lock_folder(0o755);
    assert_eq!(step, "Downloading the release");
    assert!(output.contains("Permission denied"), "{output}");

    reset().await;
    let second = release(0, true);
    let unpacked = updater::work_path().join(TAG);
    write(&unpacked.join(updates::archive_name()), "");
    write(&unpacked.join("release"), "not a folder");
    lock_folder(0o555);
    let (step, output) = failure_after(github(second)).await;
    lock_folder(0o755);
    assert_eq!(step, "Unpacking the release");
    assert!(!output.is_empty());
}

fn no_backup_folder_app() -> Application {
    app_with("no-backup-folder", &[("WIREUP_BACKUP_PATH", "Cargo.toml/backups")])
}

#[laravel::test(app = no_backup_folder_app)]
async fn an_update_stops_when_the_database_cannot_be_backed_up_first(_app: Application) {
    let _mail = prepare().await;

    let (step, output) = failure_after(github(release(0, true))).await;

    assert_eq!(step, "Backing up the database");
    assert!(output.contains("Not a directory"), "{output}");
}

fn dump_taken_app() -> Application {
    app_in("dump-taken")
}

#[laravel::test(app = dump_taken_app)]
async fn an_update_stops_when_the_database_dump_cannot_be_written(app: Application) {
    let _mail = prepare().await;
    app.travel_to("2026-12-10T03:15:00Z".parse::<laravel::time::Timestamp>().unwrap());
    write(
        &app::services::backups::directory().join(format!(
            "db-backup-{}-before-{}.sqlite",
            app::services::backups::stamp(laravel::now().timestamp()),
            TAG
        )),
        "taken",
    );

    let (step, output) = failure_after(github(release(0, true))).await;

    assert_eq!(step, "Backing up the database");
    assert!(!output.is_empty());
}

fn no_binary_app() -> Application {
    app_in("no-binary")
}

#[laravel::test(app = no_binary_app)]
async fn an_update_stops_when_the_current_version_cannot_be_kept_aside(_app: Application) {
    let _mail = prepare().await;
    let _http = github(release(0, true));
    std::fs::remove_file(updater::binary_path()).unwrap();

    updater::run(TAG).await.unwrap();

    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.step.as_deref(), Some("Installing the new version"));
    assert_eq!(state.rolled_back_to, None);
    assert!(!updater::binary_path().exists());
    assert!(updater::views_path().join("old.html").is_file());
    assert!(!updater::views_path().join("new.html").exists());
}

fn first_install_app() -> Application {
    app_in("first-install")
}

#[laravel::test(app = first_install_app)]
async fn a_site_without_built_assets_or_views_receives_them_from_the_update(_app: Application) {
    let _mail = prepare().await;
    std::fs::remove_dir_all(updater::build_path()).unwrap();
    std::fs::remove_dir_all(updater::views_path()).unwrap();
    let _http = github(release(0, true));

    updater::run(TAG).await.unwrap();

    assert_eq!(updates::state().await.status, "finished");
    assert_eq!(
        std::fs::read_to_string(updater::build_path().join("manifest.json")).unwrap(),
        "{\"new\":true}"
    );
    assert!(updater::views_path().join("new.html").is_file());
}

fn broken_link_app() -> Application {
    app_in("broken-link")
}

#[laravel::test(app = broken_link_app)]
async fn a_release_that_cannot_be_copied_into_place_is_rolled_back(_app: Application) {
    let _mail = prepare().await;
    let package = package_folder(&[
        ("wireup", "#!/bin/sh\nexit 0\n"),
        ("public/build/manifest.json", "{\"new\":true}"),
        ("resources/views/new.html", "new"),
    ]);
    std::os::unix::fs::symlink("missing.js", package.join("public/build/broken.js")).unwrap();
    let archive = pack(&package);
    let checksums = checksum_line(&archive);

    let (step, _) = failure_after(github(signed(archive, checksums, true))).await;

    let state = updates::state().await;
    assert_eq!(step, "Installing the new version");
    assert_eq!(state.rolled_back_to, Some(updates::current_version()));
    assert_eq!(
        std::fs::read_to_string(updater::build_path().join("manifest.json")).unwrap(),
        "{\"old\":true}"
    );
    assert!(updater::views_path().join("old.html").is_file());
}

fn unstartable_app() -> Application {
    app_in("unstartable")
}

#[laravel::test(app = unstartable_app)]
async fn a_new_binary_that_cannot_start_is_rolled_back_with_the_database(_app: Application) {
    let _mail = prepare().await;
    let archive = package(&[
        ("wireup", "#!/nonexistent/interpreter\n"),
        ("public/build/manifest.json", "{\"new\":true}"),
        ("resources/views/new.html", "new"),
    ]);
    let checksums = checksum_line(&archive);
    laravel::db::default_connection()
        .unwrap()
        .query(laravel::db::AssertSqlSafe("DROP TABLE migrations".to_owned()))
        .unprepared()
        .await
        .unwrap();

    let (step, output) = failure_after(github(signed(archive, checksums, true))).await;

    assert_eq!(step, "Updating the database");
    assert!(output.contains("could not start"), "{output}");
    assert_eq!(updates::state().await.rolled_back_to, Some(updates::current_version()));
    assert_eq!(
        settings::get("contact_email").await.unwrap(),
        Some(json!("owner@example.com"))
    );
}

#[laravel::test(app = early_job_failure_app)]
async fn a_job_that_failed_before_the_update_began_is_reported_as_the_update(_: Application) {
    let mail = prepare().await;

    updater::record_job_failure(TAG, "worker lost").await;

    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.step.as_deref(), Some("update"));
    mail.assert_sent_times::<UpdateCompletedEmail>(1);

    settings::update([("contact_email".to_owned(), json!(""))])
        .await
        .unwrap();
    updates::write_state("pending", TAG, None, None, false, None)
        .await
        .unwrap();
    updater::record_job_failure(TAG, "worker lost").await;
    assert_eq!(updates::state().await.status, "failed");
    mail.assert_sent_times::<UpdateCompletedEmail>(1);

    updates::write_state("running", TAG, None, None, false, None)
        .await
        .unwrap();
    updater::record_job_failure(TAG, "worker lost").await;
    assert_eq!(updates::state().await.step.as_deref(), Some("update"));
}

#[laravel::test(app = unsent_email_app)]
async fn an_update_email_that_cannot_be_sent_is_only_logged(_: Application) {
    let logs = support::capture_logs();
    settings::update([
        ("contact_email".to_owned(), json!("owner@example.com")),
        ("mail_host".to_owned(), json!("127.0.0.1")),
        ("mail_port".to_owned(), json!(9)),
        ("mail_username".to_owned(), json!("postmaster")),
        ("mail_password".to_owned(), json!("secret-12345678")),
        ("mail_from_address".to_owned(), json!("site@example.com")),
    ])
    .await
    .unwrap();
    updates::write_state("pending", TAG, None, None, false, None)
        .await
        .unwrap();

    updater::record_job_failure(TAG, "worker lost").await;

    assert_eq!(updates::state().await.status, "failed");
    assert_eq!(logs.lines_containing("the update email could not be sent").len(), 1);
}

fn waiting_app() -> Application {
    app_in("waiting")
}

#[laravel::test(app = waiting_app)]
async fn an_update_gives_up_after_waiting_two_hours_for_another_site(app: Application) {
    let mail = prepare().await;
    let http = client::fake().prevent_stray_requests();
    let held = updater::ServerLock::try_acquire().unwrap();

    let (outcome, ()) = tokio::join!(updater::run(TAG), async {
        app.travel(3.hours());
    });

    drop(held);
    outcome.unwrap();
    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.step.as_deref(), Some("Waiting for the server"));
    assert_eq!(
        state.output.as_deref(),
        Some("Another site on this server held the update lock for over two hours.")
    );
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");
    http.assert_nothing_sent();
    mail.assert_sent_times::<UpdateCompletedEmail>(1);
}

fn polling_app() -> Application {
    app_with("polling", &[("WIREUP_UPDATE_LOCK_POLL_SECONDS", "1")])
}

#[laravel::test(app = polling_app)]
async fn an_update_waiting_for_another_site_goes_ahead_once_the_lock_is_free(_app: Application) {
    let _mail = prepare().await;
    let _http = github(release(0, true));
    let held = updater::ServerLock::try_acquire().unwrap();

    let (outcome, ()) = tokio::join!(updater::run(TAG), async move {
        while updates::state().await.step.is_none() {
            tokio::task::yield_now().await;
        }
        drop(held);
    });

    outcome.unwrap();
    assert_eq!(updates::state().await.status, "finished");
    assert!(
        std::fs::read_to_string(updater::binary_path())
            .unwrap()
            .contains("migrations ran")
    );
}

#[test]
fn a_watched_file_reports_its_first_change_and_a_missing_file_is_not_watched() {
    let folder = std::env::temp_dir().join(format!("wireup-watch-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let watched = folder.join("wireup");
    std::fs::write(&watched, "old").unwrap();
    let (changed, heard) = std::sync::mpsc::channel();

    assert!(updater::watch_file(
        watched.clone(),
        std::time::Duration::from_millis(20),
        move || changed.send(()).unwrap()
    ));
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(heard.try_recv().is_err());
    std::fs::write(&watched, "a longer new binary").unwrap();

    assert!(heard.recv_timeout(std::time::Duration::from_secs(5)).is_ok());
    assert!(!updater::watch_file(
        folder.join("missing"),
        std::time::Duration::from_millis(20),
        || {}
    ));
    let _ = std::fs::remove_dir_all(folder);
}

fn job_run_app() -> Application {
    app_in("job-run")
}

#[laravel::test(app = job_run_app)]
async fn the_update_job_runs_the_pending_tag(_: Application) {
    let mail = prepare().await;
    let _http = github_answering(404, 404, 404, 404);

    RunSystemUpdate::dispatch_sync(RunSystemUpdate { tag: TAG.to_owned() })
        .await
        .unwrap();

    let state = updates::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.tag.as_deref(), Some(TAG));
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");
    mail.assert_sent_where::<UpdateCompletedEmail>(|sent| sent.subject().contains("update to v99.0.0 failed"));
}

fn refused_command_app() -> Application {
    app_in("refused-command")
}

fn rolled_back_command_app() -> Application {
    app_in("rolled-back-command")
}

#[laravel::test(app = refused_command_app)]
async fn the_update_command_installs_the_newest_tag_and_explains_a_refusal(app: Application) {
    let _mail = prepare().await;
    updates::clear_state().await.unwrap();
    let assets =
        [updates::archive_name(), CHECKSUMS.to_owned(), SIGNATURE.to_owned()].map(|name| json!({ "name": name }));
    let _http = github(release(0, false)).with(
        "https://api.github.com/repos/wire-up-dev/wire-up-rs/releases*",
        client::response().status(200).json(json!([{
            "tag_name": TAG,
            "body": "",
            "draft": false,
            "prerelease": false,
            "assets": assets,
        }])),
    );

    app.command("wireup:update")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("Update Wire Up to v99.0.0")
        .assert_error_output_contains("The update stopped at the step \"Checking the signature\".")
        .assert_output_contains("not signed by a trusted key")
        .assert_error_output_contains("The site is still live on the version it had.");
    assert_eq!(std::fs::read_to_string(updater::binary_path()).unwrap(), "old binary");
}

#[laravel::test(app = rolled_back_command_app)]
async fn the_update_command_says_when_a_failed_update_was_rolled_back(app: Application) {
    let _mail = prepare().await;
    updates::clear_state().await.unwrap();
    let _http = github(release(1, true));

    app.command(&format!("wireup:update --tag {TAG}"))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains(&format!(
            "The update failed, so Wire Up was put back on {}. The site is live again.",
            updates::current_version()
        ));
}

fn run_locked_app() -> Application {
    app_in("run-locked")
}

#[laravel::test(app = run_locked_app)]
async fn update_now_waits_while_another_site_on_the_server_is_updating(app: Application) {
    let _mail = prepare().await;
    updates::clear_state().await.unwrap();
    laravel::cache::put(
        updates::LATEST_KEY,
        &updates::Latest {
            version: Some(TAG.to_owned()),
            ..updates::Latest::default()
        },
        1.hours(),
    )
    .await
    .unwrap();
    let queue = laravel::queue::fake();
    let owner = create!(User::factory().role(&Role::preset("owner").await.unwrap()) {})
        .await
        .unwrap();
    let held = updater::ServerLock::try_acquire().unwrap();
    assert!(held.is_some());

    let refused = app.post("/admin/settings/updates/run").acting_as(&owner).await;
    assert_eq!(
        refused.session("toast").unwrap()["text"],
        "An update is already running."
    );
    queue.assert_nothing_pushed();
    assert_eq!(updates::state().await.status, "idle");

    drop(held);
    app.post("/admin/settings/updates/run")
        .acting_as(&owner)
        .await
        .assert_redirect();
    queue.assert_pushed_where::<RunSystemUpdate>(|job| job.tag == TAG);
}

fn failure_email_app() -> Application {
    app_in("failure-email")
}

#[laravel::test(app = failure_email_app)]
async fn the_failure_email_names_the_step_and_shows_only_the_end_of_the_output(_: Application) {
    let mail = prepare().await;
    updates::write_state("running", TAG, Some("Downloading the release"), None, false, None)
        .await
        .unwrap();

    updater::record_job_failure(TAG, "").await;
    mail.assert_sent_where::<UpdateCompletedEmail>(|sent| {
        let html = sent.html().unwrap_or_default();
        html.contains("Downloading the release")
            && html.contains("your site is still live on the version it had")
            && !html.contains("Last output:")
    });

    updates::write_state("pending", TAG, None, None, false, None)
        .await
        .unwrap();
    updater::record_job_failure(TAG, &format!("{}the real error", "x".repeat(3000))).await;

    let output = updates::state().await.output.unwrap_or_default();
    assert_eq!(output.chars().count(), 2000);
    assert!(output.ends_with("the real error"));
    mail.assert_sent_where::<UpdateCompletedEmail>(|sent| {
        let html = sent.html().unwrap_or_default();
        html.contains("Last output:") && html.contains("the real error") && !html.contains(&"x".repeat(587))
    });
}

fn rollback_email_app() -> Application {
    app_in("rollback-email")
}

#[laravel::test(app = rollback_email_app)]
async fn the_failure_email_says_the_site_was_put_back_after_a_rollback(_app: Application) {
    let mail = prepare().await;
    let _http = github(release(1, true));

    updater::run(TAG).await.unwrap();

    let version = updates::current_version();
    mail.assert_sent_where::<UpdateCompletedEmail>(|sent| {
        let html = sent.html().unwrap_or_default();
        html.contains(&format!("so your site was put back on {version} and is live again"))
            && !html.contains("still live on the version it had")
    });
}
