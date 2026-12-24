use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::Duration;

use laravel::http::client;
use laravel::mail::{self, Address, Mailable, Message};
use laravel::stream::StreamExt as _;
use laravel::time::{SignedDuration, ToSpan};
use laravel::view::view;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt as _;

use crate::config::services::Updates;
use crate::localization::{t, t_with};
use crate::services::mail_frame::{self, MailFrame, with_frame};
use crate::services::media_store::readable_size;
use crate::services::site_settings::SiteSettings;
use crate::services::updates::{self, CHECKSUMS, SIGNATURE};
use crate::services::{backups, mailer, site_bundle};

pub const PRINCIPAL: &str = "release@wire-up.dev";

pub const NAMESPACE: &str = "wireup-release";

const TRUSTED_SIGNERS: &str = include_str!("../../config/allowed_signers");

const OUTPUT_LIMIT: usize = 2000;

pub const MINIMUM_FREE_BYTES: u64 = 500 * 1024 * 1024;

const LOCK_WAIT: SignedDuration = SignedDuration::from_hours(2);

#[derive(Deserialize)]
struct Release {
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

struct Failure {
    step: String,
    output: String,
}

fn failure(step: &str, output: impl Into<String>) -> Failure {
    Failure {
        step: step.to_owned(),
        output: output.into(),
    }
}

fn section() -> Updates {
    laravel::config().section::<Updates>().clone()
}

fn base_relative(value: Option<String>, default: impl FnOnce() -> PathBuf) -> PathBuf {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .map_or_else(default, |value| laravel::config().app.base_path.join(value))
}

pub fn binary_path() -> PathBuf {
    base_relative(section().binary, || {
        std::env::current_exe().unwrap_or(PathBuf::from("wireup"))
    })
}

pub fn build_path() -> PathBuf {
    base_relative(section().build, || laravel::config().app.base_path.join("public/build"))
}

pub fn views_path() -> PathBuf {
    base_relative(section().views, || {
        laravel::config().app.base_path.join("resources/views")
    })
}

pub fn work_path() -> PathBuf {
    base_relative(section().work, || {
        laravel::config().app.base_path.join("storage/app/updates")
    })
}

pub fn lock_path() -> PathBuf {
    base_relative(section().lock, || std::env::temp_dir().join("wireup-update.lock"))
}

fn signers() -> String {
    section()
        .signers
        .map(|path| laravel::config().app.base_path.join(path.trim()))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_else(|| TRUSTED_SIGNERS.to_owned())
}

fn tail(output: &str) -> String {
    let count = output.chars().count();

    output
        .chars()
        .skip(count.saturating_sub(OUTPUT_LIMIT))
        .collect::<String>()
        .trim()
        .to_owned()
}

fn error_text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub struct ServerLock(File);

impl ServerLock {
    pub fn try_acquire() -> Option<Option<Self>> {
        let path = lock_path();
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .or_else(|_| File::open(&path));

        let Ok(file) = file else {
            return Some(None);
        };

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666));
        }

        match file.try_lock() {
            Ok(()) => Some(Some(Self(file))),
            Err(TryLockError::WouldBlock) => None,
            Err(TryLockError::Error(_)) => Some(None),
        }
    }
}

impl Drop for ServerLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub fn signed_message(tag: &str, checksums: &str) -> String {
    format!("{tag}\n{}", checksums.trim_end())
}

pub async fn verify_signature(tag: &str, checksums: &str, signature: &str) -> Result<(), String> {
    let refused = || format!("The {tag} release is not signed by a trusted key, so the update did not start.");

    if signature.trim().is_empty() {
        return Err(refused());
    }

    let folder = work_path();
    tokio::fs::create_dir_all(&folder).await.map_err(error_text)?;
    let stamp = laravel::str::random(16);
    let signers_file = folder.join(format!("signers-{stamp}"));
    let signature_file = folder.join(format!("signature-{stamp}.sig"));
    for (file, contents) in [(&signers_file, signers()), (&signature_file, signature.to_owned())] {
        tokio::fs::write(file, contents).await.map_err(error_text)?;
    }

    let verified = async {
        let mut child = tokio::process::Command::new("ssh-keygen")
            .args(["-Y", "verify", "-f"])
            .arg(&signers_file)
            .args(["-I", PRINCIPAL, "-n", NAMESPACE, "-s"])
            .arg(&signature_file)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok()?;
        let mut stdin = child.stdin.take()?;
        stdin.write_all(signed_message(tag, checksums).as_bytes()).await.ok()?;
        drop(stdin);

        Some(child.wait().await.ok()?.success())
    }
    .await;

    let _ = tokio::fs::remove_file(&signers_file).await;
    let _ = tokio::fs::remove_file(&signature_file).await;

    if verified == Some(true) { Ok(()) } else { Err(refused()) }
}

pub fn expected_checksum(checksums: &str, file: &str) -> Option<String> {
    checksums.lines().find_map(|line| {
        let (hash, name) = line.trim().split_once(char::is_whitespace)?;
        let name = name.trim().trim_start_matches('*');

        (name == file && hash.len() == 64 && hash.chars().all(|character| character.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

async fn fetch_text(url: &str, accept: &str) -> Result<String, String> {
    let response = client::get(url)
        .header("user-agent", "Wire Up")
        .header("accept", accept)
        .timeout(60.seconds())
        .send()
        .await
        .map_err(error_text)?;

    if response.successful() {
        Ok(response.text().into_owned())
    } else {
        Err(format!("{url} answered {}.", response.status()))
    }
}

async fn download(url: &str, target: &Path) -> Result<String, String> {
    let response = client::get(url)
        .header("user-agent", "Wire Up")
        .header("accept", "application/octet-stream")
        .timeout(30.minutes())
        .stream()
        .await
        .map_err(error_text)?;

    if !response.successful() {
        return Err(format!("{url} answered {}.", response.status()));
    }

    let mut file = tokio::fs::File::create(target).await.map_err(error_text)?;
    let mut hasher = Sha256::new();
    let mut chunks = response.chunks();

    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(error_text)?;
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(error_text)?;
    }

    file.flush().await.map_err(error_text)?;

    Ok(hex::encode(hasher.finalize()))
}

async fn applied_migrations() -> Option<i64> {
    site_bundle::applied_migrations().await.ok()
}

async fn run_quiet(program: &Path, args: &[&str]) -> Result<(), String> {
    let limit = Duration::from_secs(section().step_seconds.max(1));
    let running = tokio::process::Command::new(program)
        .args(args)
        .current_dir(&laravel::config().app.base_path)
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(limit, running)
        .await
        .map_err(|_| {
            format!(
                "{} ran for over {} seconds and was stopped.",
                program.display(),
                limit.as_secs()
            )
        })?
        .map_err(|error| format!("{} could not start: {error}", program.display()))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .trim()
        .to_owned())
    }
}

fn replace_file(source: &Path, target: &Path) -> std::io::Result<()> {
    let staged = target.with_extension("incoming");
    std::fs::copy(source, &staged)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))?;
    }

    std::fs::rename(&staged, target)
}

fn copy_dir(source: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target)?;

    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let destination = target.join(entry.file_name());

        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &destination)?;
        } else {
            std::fs::copy(entry.path(), destination)?;
        }
    }

    Ok(())
}

fn replace_dir(source: &Path, target: &Path) -> std::io::Result<()> {
    let staged = target.with_extension("incoming");
    let retired = target.with_extension("retired");
    let _ = std::fs::remove_dir_all(&staged);
    let _ = std::fs::remove_dir_all(&retired);
    copy_dir(source, &staged)?;

    if target.exists() {
        std::fs::rename(target, &retired)?;
    }

    std::fs::rename(&staged, target)?;
    let _ = std::fs::remove_dir_all(&retired);

    Ok(())
}

pub async fn run(tag: &str) -> laravel::Result<()> {
    let started = laravel::now().timestamp();
    let lock = loop {
        match ServerLock::try_acquire() {
            Some(lock) => break lock,
            None => {
                updates::write_state(
                    "pending",
                    tag,
                    Some(&t("Waiting for another site on this server to finish updating").await),
                    None,
                    false,
                    None,
                )
                .await?;

                if laravel::now().timestamp().duration_since(started) > LOCK_WAIT {
                    finish_failed(
                        tag,
                        failure(
                            &t("Waiting for the server").await,
                            "Another site on this server held the update lock for over two hours.",
                        ),
                        None,
                    )
                    .await;

                    return Ok(());
                }

                tokio::time::sleep(Duration::from_secs(section().lock_poll_seconds)).await;
            }
        }
    };

    install_holding(tag, lock).await;

    Ok(())
}

pub async fn run_if_server_free(tag: &str) -> bool {
    let Some(lock) = ServerLock::try_acquire() else {
        return false;
    };

    let _ = updates::write_state("running", tag, None, None, false, None).await;
    install_holding(tag, lock).await;

    true
}

async fn install_holding(tag: &str, lock: Option<ServerLock>) {
    let outcome = install(tag).await;
    drop(lock);

    match outcome {
        Ok(()) => finish_succeeded(tag).await,
        Err((failed, rolled_back_to)) => finish_failed(tag, failed, rolled_back_to).await,
    }
}

async fn step(tag: &str, label: &str) -> String {
    let label = t(label).await;
    let _ = updates::write_state("running", tag, Some(&label), None, false, None).await;

    label
}

async fn install(tag: &str) -> Result<(), (Failure, Option<String>)> {
    let current = updates::current_version();

    let label = step(tag, "Checking free disk space").await;
    if let Some(free) = backups::free_bytes().await
        && free < MINIMUM_FREE_BYTES
    {
        return Err((
            failure(
                &label,
                format!(
                    "Only {} is free on the server. An update needs at least {}, so it did not start.",
                    readable_size(free),
                    readable_size(MINIMUM_FREE_BYTES)
                ),
            ),
            None,
        ));
    }

    let folder = work_path().join(tag);
    let _ = tokio::fs::remove_dir_all(&folder).await;
    tokio::fs::create_dir_all(&folder)
        .await
        .map_err(|error| (failure("Preparing", error.to_string()), None))?;

    let label = step(tag, "Downloading the release").await;
    let url = format!(
        "https://api.github.com/repos/{}/releases/tags/{tag}",
        updates::repository()
    );
    let release = fetch_text(&url, "application/vnd.github+json")
        .await
        .and_then(|text| serde_json::from_str::<Release>(&text).map_err(error_text))
        .map_err(|output| (failure(&label, output), None))?;
    let archive_name = updates::archive_name();
    let asset = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.browser_download_url.clone())
            .ok_or_else(|| (failure(&label, format!("The {tag} release has no {name}.")), None))
    };
    let (archive_url, checksums_url, signature_url) = (asset(&archive_name)?, asset(CHECKSUMS)?, asset(SIGNATURE)?);
    let checksums = fetch_text(&checksums_url, "application/octet-stream")
        .await
        .map_err(|output| (failure(&label, output), None))?;
    let signature = fetch_text(&signature_url, "application/octet-stream")
        .await
        .map_err(|output| (failure(&label, output), None))?;

    let label = step(tag, "Checking the signature").await;
    verify_signature(tag, &checksums, &signature)
        .await
        .map_err(|output| (failure(&label, output), None))?;
    let expected = expected_checksum(&checksums, &archive_name).ok_or_else(|| {
        (
            failure(&label, format!("{CHECKSUMS} has no line for {archive_name}.")),
            None,
        )
    })?;

    let label = step(tag, "Downloading the release").await;
    let archive = folder.join(&archive_name);
    let actual = download(&archive_url, &archive)
        .await
        .map_err(|output| (failure(&label, output), None))?;

    if actual != expected {
        return Err((
            failure(
                &t("Checking the signature").await,
                format!("{archive_name} does not match its signed checksum."),
            ),
            None,
        ));
    }

    let label = step(tag, "Unpacking the release").await;
    let unpacked = folder.join("release");
    tokio::fs::create_dir_all(&unpacked)
        .await
        .map_err(|error| (failure(&label, error.to_string()), None))?;
    run_quiet(
        Path::new("tar"),
        &["-xzf", &archive.to_string_lossy(), "-C", &unpacked.to_string_lossy()],
    )
    .await
    .map_err(|output| (failure(&label, output), None))?;
    let new_binary = unpacked.join("wireup");
    let new_build = unpacked.join("public/build");
    let new_views = unpacked.join("resources/views");

    if !new_binary.is_file() || !new_build.join("manifest.json").is_file() || !new_views.is_dir() {
        return Err((
            failure(
                &label,
                format!("{archive_name} does not hold wireup, public/build and resources/views."),
            ),
            None,
        ));
    }

    let label = step(tag, "Backing up the database").await;
    let dump = async {
        let dump = backups::directory().join(format!(
            "db-backup-{}-before-{tag}.{}",
            backups::stamp(laravel::now().timestamp()),
            backups::dump_extension()?
        ));
        tokio::fs::create_dir_all(backups::directory()).await?;
        backups::dump_database(&dump).await?;

        Ok::<_, laravel::Error>(dump)
    }
    .await
    .map_err(|error| (failure(&label, error.to_string()), None))?;
    backups::prune_database_dumps();

    let migrations_before = applied_migrations().await;

    let label = step(tag, "Installing the new version").await;
    let binary = binary_path();
    let build = build_path();
    let views = views_path();
    let previous = work_path().join("previous");
    let _ = tokio::fs::remove_dir_all(&previous).await;
    let snapshot = std::fs::create_dir_all(&previous)
        .and_then(|()| std::fs::copy(&binary, previous.join("wireup")).map(|_| ()))
        .and_then(|()| {
            if build.is_dir() {
                copy_dir(&build, &previous.join("build"))
            } else {
                Ok(())
            }
        })
        .and_then(|()| {
            if views.is_dir() {
                copy_dir(&views, &previous.join("views"))
            } else {
                Ok(())
            }
        });
    snapshot.map_err(|error| (failure(&label, error.to_string()), None))?;

    let swapped = replace_file(&new_binary, &binary)
        .and_then(|()| replace_dir(&new_build, &build))
        .and_then(|()| replace_dir(&new_views, &views));

    if let Err(error) = swapped {
        let rolled_back = roll_back(&previous, &binary, &build, &views, None, migrations_before).await;

        return Err((failure(&label, error.to_string()), rolled_back.then_some(current)));
    }

    let label = step(tag, "Updating the database").await;
    if let Err(output) = run_quiet(&binary, &["migrate", "--force"]).await {
        let rolled_back = roll_back(&previous, &binary, &build, &views, Some(&dump), migrations_before).await;

        return Err((failure(&label, output), rolled_back.then_some(current)));
    }

    let _ = tokio::fs::remove_dir_all(&folder).await;
    let _ = tokio::fs::remove_dir_all(&previous).await;

    Ok(())
}

async fn roll_back(
    previous: &Path,
    binary: &Path,
    build: &Path,
    views: &Path,
    dump: Option<&Path>,
    migrations_before: Option<i64>,
) -> bool {
    let files_restored = replace_file(&previous.join("wireup"), binary).is_ok()
        && (!previous.join("build").is_dir() || replace_dir(&previous.join("build"), build).is_ok())
        && (!previous.join("views").is_dir() || replace_dir(&previous.join("views"), views).is_ok());

    let database_restored = match dump {
        Some(dump) if migrations_before.is_none() || applied_migrations().await != migrations_before => {
            backups::load_database(dump).await.is_ok()
        }
        _ => true,
    };

    files_restored && database_restored
}

async fn finish_succeeded(tag: &str) {
    let _ = updates::write_state("finished", tag, None, None, false, None).await;
    let _ = laravel::cache::forget(updates::LATEST_KEY).await;

    notify(tag, None, None).await;
}

pub async fn record_job_failure(tag: &str, error: &str) {
    if updates::current_version() == tag {
        return;
    }

    let state = updates::state().await;
    if state.status == "failed" || ServerLock::try_acquire().is_none() {
        return;
    }

    let step = if state.status == "running" {
        state.step.unwrap_or_else(|| "update".to_owned())
    } else {
        "update".to_owned()
    };

    finish_failed(tag, failure(&step, error), None).await;
}

async fn finish_failed(tag: &str, failed: Failure, rolled_back_to: Option<String>) {
    let output = tail(&failed.output);
    let _ = updates::write_state(
        "failed",
        tag,
        Some(&failed.step),
        Some(&output),
        false,
        rolled_back_to.as_deref(),
    )
    .await;

    notify(tag, Some((&failed.step, &output)), rolled_back_to.as_deref()).await;
}

pub struct UpdateCompletedEmail {
    recipient: String,
    from: Address,
    subject: String,
    frame: MailFrame,
    data: Value,
}

impl Mailable for UpdateCompletedEmail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .from(self.from.clone())
            .to(self.recipient.as_str())
            .subject(self.subject.clone())
            .view(view("mail.update-completed", with_frame(&self.data, &self.frame))))
    }
}

async fn notify(tag: &str, failed: Option<(&str, &str)>, rolled_back_to: Option<&str>) {
    let settings = SiteSettings::current_or_empty().await;
    let email = settings.contact_email().trim().to_owned();

    if email.is_empty() {
        return;
    }

    let brand = settings.brand_name();
    let url = format!(
        "{}/admin/settings/updates",
        laravel::config().app.url.trim_end_matches('/')
    );
    let (subject, summary, reason, closing) = match failed {
        None => (
            t_with(":app has been updated to :tag", &[("app", &brand), ("tag", tag)]).await,
            t_with(
                "The update to :tag completed successfully and your site is live again.",
                &[("tag", tag)],
            )
            .await,
            None,
            None,
        ),
        Some((step, output)) => {
            let summary = match rolled_back_to {
                Some(version) => {
                    t_with(
                        "The update stopped at the step \":step\", so your site was put back on :version and is live again.",
                        &[("step", step), ("version", version)],
                    )
                    .await
                }
                None => {
                    t_with(
                        "The update stopped at the step \":step\" and your site is still live on the version it had.",
                        &[("step", step)],
                    )
                    .await
                }
            };
            let count = output.chars().count();
            let last = output.chars().skip(count.saturating_sub(600)).collect::<String>();

            (
                t_with(":app update to :tag failed", &[("app", &brand), ("tag", tag)]).await,
                summary,
                (!last.is_empty()).then_some(last),
                Some(t("Review the error and fix the issue, then start the update again.").await),
            )
        }
    };

    let message = UpdateCompletedEmail {
        frame: mail_frame::current().await,
        recipient: email,
        from: Address::new(laravel::config().mail.from.email().to_owned()).with_name(brand),
        subject,
        data: json!({
            "greeting": t("Hello,").await,
            "summary": summary,
            "output_label": t("Last output:").await,
            "output": reason,
            "closing": closing,
            "action": t("Open Settings → System → Updates").await,
            "url": url,
            "failed": failed.is_some(),
        }),
    };

    if let Err(error) = mail::send(message).await {
        tracing::warn!(reason = %mailer::reason(&error), "the update email could not be sent");
    }
}

pub fn watch_binary() {
    if let Ok(binary) = std::env::current_exe() {
        watch_file(binary, Duration::from_secs(5), || {
            tracing::info!(
                "the Wire Up binary changed, so this process is stopping for its process manager to restart it"
            );
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &std::process::id().to_string()])
                .status();
        });
    }
}

pub fn watch_file(path: PathBuf, every: Duration, on_change: impl FnOnce() + Send + 'static) -> bool {
    let fingerprint = |path: &Path| {
        std::fs::metadata(path)
            .ok()
            .map(|metadata| (metadata.len(), metadata.modified().ok()))
    };
    let Some(started_as) = fingerprint(&path) else {
        return false;
    };

    std::thread::Builder::new()
        .name("wireup-binary-watch".to_owned())
        .spawn(move || {
            loop {
                std::thread::sleep(every);

                if fingerprint(&path).is_some_and(|now| now != started_as) {
                    on_change();

                    return;
                }
            }
        })
        .is_ok()
}

pub fn restarts_on_update(arguments: &[String]) -> bool {
    match arguments.get(1).map(String::as_str) {
        None | Some("serve") => true,
        Some("queue:work") => !arguments.iter().any(|argument| argument == "--stop-when-empty"),
        Some("schedule:work") => true,
        Some(argument) => {
            argument.starts_with('-') && !arguments.iter().skip(1).any(|argument| !argument.starts_with('-'))
        }
    }
}
