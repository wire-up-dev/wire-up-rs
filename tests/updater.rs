use std::path::{Path, PathBuf};
use std::process::Command;

use app::jobs::RunSystemUpdate;
use app::services::settings;
use app::services::updater::{self, UpdateCompletedEmail};
use app::services::updates::{self, CHECKSUMS, SIGNATURE};
use laravel::http::client::{self, HttpFake, Request};
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;
use sha2::{Digest, Sha256};

const TAG: &str = "v99.0.0";

fn folder(name: &str) -> String {
    format!("storage/framework/testing/updater/{name}")
}

fn app_in(name: &str) -> Application {
    let root = folder(name);

    app::testing::configure()
        .with_env("WIREUP_BINARY_PATH", format!("{root}/install/wireup"))
        .with_env("WIREUP_BUILD_PATH", format!("{root}/install/public/build"))
        .with_env("WIREUP_VIEWS_PATH", format!("{root}/install/resources/views"))
        .with_env("WIREUP_UPDATES_PATH", format!("{root}/work"))
        .with_env("WIREUP_SERVER_UPDATE_LOCK", format!("{root}/update.lock"))
        .with_env("WIREUP_RELEASE_SIGNERS", format!("{root}/allowed_signers"))
        .with_env("WIREUP_BACKUP_PATH", format!("{root}/backups"))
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
    let root = root();
    let trusted = key(&root, "trusted");
    trust(&root, &trusted);

    let package = root.join("package");
    write(&package.join("wireup"), &format!("#!/bin/sh\n{script}\n"));
    write(&package.join("public/build/manifest.json"), "{\"new\":true}");
    write(&package.join("resources/views/new.html"), "new");
    let archive = root.join(updates::archive_name());
    run(Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(&package)
        .arg("."));
    let archive = std::fs::read(archive).unwrap();
    let checksums = format!(
        "{}  {}\n",
        hex::encode(Sha256::digest(&archive)),
        updates::archive_name()
    );
    let signer = if signed_by_trusted_key {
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

fn github(release: Release) -> HttpFake {
    let url = |name: &str| format!("https://downloads.example.test/{name}");
    let assets = [updates::archive_name(), CHECKSUMS.to_owned(), SIGNATURE.to_owned()]
        .map(|name| json!({ "name": name, "browser_download_url": url(&name) }));
    let archive_url = url(&updates::archive_name());

    client::fake()
        .with(
            &format!("https://api.github.com/repos/wire-up-dev/wire-up-rs/releases/tags/{TAG}"),
            move |_: &Request| {
                client::response()
                    .status(200)
                    .json(json!({ "tag_name": TAG, "assets": assets }))
            },
        )
        .with(&archive_url, move |_: &Request| {
            client::response().status(200).body(release.archive.clone())
        })
        .with(&url(CHECKSUMS), move |_: &Request| {
            client::response().status(200).body(release.checksums.clone())
        })
        .with(&url(SIGNATURE), move |_: &Request| {
            client::response().status(200).body(release.signature.clone())
        })
        .prevent_stray_requests()
}

async fn prepare() -> laravel::mail::MailFake {
    let _ = std::fs::remove_dir_all(root());
    install_current();
    settings::update([("contact_email".to_owned(), json!("owner@example.com"))])
        .await
        .unwrap();
    updates::write_state("pending", TAG, None, None, false, None)
        .await
        .unwrap();

    mail::fake()
}

#[laravel::test(app = installed_app)]
async fn a_signed_release_replaces_the_binary_assets_and_views_and_emails_the_owner(_app: Application) {
    let mail = prepare().await;
    let _http = github(release(0, true));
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
    assert!(
        std::fs::read_dir(app::services::backups::directory())
            .unwrap()
            .any(|entry| entry.unwrap().file_name().to_string_lossy().contains("-before-v"))
    );
    mail.assert_sent_where::<UpdateCompletedEmail>(|sent| sent.subject().contains("has been updated to v99.0.0"));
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

#[laravel::test(app = job_app)]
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

    app::testing::configure()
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
