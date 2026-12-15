use std::io::Write as _;
use std::path::{Path, PathBuf};

use laravel::cache;
use laravel::config::database::Source;
use laravel::config::filesystems::DiskConfig;
use laravel::db::{self, Driver};
use laravel::mail::{self, Address, Mailable, Message};
use laravel::process::Process;
use laravel::storage;
use laravel::stream::TryStreamExt as _;
use laravel::time::{Timestamp, ToSpan, civil};
use laravel::view::view;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::config::services::Backups;
use crate::localization::{t, t_with};
use crate::services::mail_frame::{self, MailFrame, with_frame};
use crate::services::site_settings::SiteSettings;
use crate::services::{mailer, public_url_guard, site_bundle, submissions};

pub const AUTOMATIC: &str = "automatic";

pub const MANUAL: &str = "manual";

pub const BEFORE_UPDATE: &str = "update";

pub const CACHE_KEY: &str = "wireup:backup:state";

const STAMP: &str = "%Y-%m-%d-%H%M%S";

const OUTPUT_LIMIT: usize = 2000;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct BackupState {
    pub status: String,
    pub file: Option<String>,
    pub output: Option<String>,
    pub at: Option<Timestamp>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Backup {
    pub file: String,
    pub kind: String,
    pub bytes: u64,
    pub created_at: Timestamp,
}

pub fn directory() -> PathBuf {
    let config = laravel::config();

    config
        .section::<Backups>()
        .path
        .clone()
        .filter(|path| !path.trim().is_empty())
        .map_or_else(
            || config.app.storage_path("app/backups"),
            |path| config.app.base_path.join(path),
        )
}

pub fn enabled(settings: &SiteSettings) -> bool {
    settings.flag("backups_enabled", false)
}

pub fn frequency(settings: &SiteSettings) -> &'static str {
    if settings.string("backup_frequency") == "weekly" {
        "weekly"
    } else {
        "daily"
    }
}

pub fn to_keep(settings: &SiteSettings) -> i64 {
    match settings.get("backups_to_keep") {
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        _ => None,
    }
    .map_or(5, |keep| keep.clamp(1, 30))
}

pub fn includes_files(settings: &SiteSettings) -> bool {
    settings.flag("backup_include_files", true)
}

pub async fn state() -> BackupState {
    let Ok(Some(Value::Object(raw))) = cache::get::<Value>(CACHE_KEY).await else {
        return BackupState {
            status: "idle".to_owned(),
            ..BackupState::default()
        };
    };

    let text = |key: &str| raw.get(key).and_then(Value::as_str).map(str::to_owned);
    let mut status = text("status").unwrap_or_else(|| "idle".to_owned());
    let at = text("at").and_then(|at| at.parse::<Timestamp>().ok());

    if let Some(at) = at {
        let now = laravel::now().timestamp();
        let pending_since = now.checked_sub(10.minutes()).unwrap_or(now);
        let running_since = now.checked_sub(60.minutes()).unwrap_or(now);

        if (status == "pending" && at < pending_since) || (status == "running" && at < running_since) {
            status = "stalled".to_owned();
        }
    }

    BackupState {
        status,
        file: text("file"),
        output: text("output"),
        at,
    }
}

pub async fn running() -> bool {
    matches!(state().await.status.as_str(), "pending" | "running")
}

pub async fn mark_pending() -> laravel::Result<()> {
    write_state("pending", None, None).await
}

pub async fn mark_running() -> laravel::Result<()> {
    write_state("running", None, None).await
}

pub async fn mark_finished(file: &str) -> laravel::Result<()> {
    write_state("finished", Some(file), None).await
}

pub async fn mark_failed(output: &str) -> laravel::Result<()> {
    let count = output.chars().count();
    let tail = output
        .chars()
        .skip(count.saturating_sub(OUTPUT_LIMIT))
        .collect::<String>();

    write_state("failed", None, Some(&tail)).await
}

pub async fn clear_state() -> laravel::Result<()> {
    cache::forget(CACHE_KEY).await?;

    Ok(())
}

async fn write_state(status: &str, file: Option<&str>, output: Option<&str>) -> laravel::Result<()> {
    let state = json!({
        "status": status,
        "file": file,
        "output": output,
        "at": laravel::now().timestamp().to_string(),
    });

    cache::put(CACHE_KEY, &state, 3650.days()).await?;

    Ok(())
}

pub fn describe(name: &str) -> Option<(String, Timestamp)> {
    if let Some(rest) = name.strip_prefix("backup-").and_then(|rest| rest.strip_suffix(".zip")) {
        let (stamp, kind) = rest.split_at_checked(17)?;
        let kind = kind
            .strip_prefix('-')
            .filter(|kind| [AUTOMATIC, MANUAL].contains(kind))?;

        return Some((kind.to_owned(), parse_stamp(stamp)?));
    }

    let rest = name.strip_prefix("db-backup-")?;
    let rest = rest.strip_suffix(".sqlite").or_else(|| rest.strip_suffix(".sql"))?;
    let (stamp, tail) = rest.split_at_checked(17)?;
    let version_is_valid = tail.is_empty()
        || tail.strip_prefix("-before-v").is_some_and(|version| {
            !version.is_empty()
                && version
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || "_.-".contains(character))
        });

    version_is_valid.then_some(())?;

    Some((BEFORE_UPDATE.to_owned(), parse_stamp(stamp)?))
}

fn parse_stamp(stamp: &str) -> Option<Timestamp> {
    let shape_is_valid = stamp.len() == 17
        && stamp.char_indices().all(|(index, character)| {
            if [4, 7, 10].contains(&index) {
                character == '-'
            } else {
                character.is_ascii_digit()
            }
        });

    shape_is_valid.then_some(())?;

    let time = civil::DateTime::strptime(STAMP, stamp).ok()?;

    time.to_zoned_datetime(laravel::now().time_zone().clone())
        .ok()
        .map(|zoned| zoned.timestamp())
}

pub fn stamp(time: Timestamp) -> String {
    time.to_zoned_datetime(laravel::now().time_zone().clone())
        .strftime(STAMP)
        .to_string()
}

pub fn is_archive(name: &str) -> bool {
    describe(name).is_some_and(|(kind, _)| kind != BEFORE_UPDATE)
}

pub fn all_in(directory: &Path) -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };

    let mut backups = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
            let file = entry.file_name().into_string().ok()?;
            let (kind, created_at) = describe(&file)?;

            Some(Backup {
                file,
                kind,
                bytes: metadata.len(),
                created_at,
            })
        })
        .collect::<Vec<_>>();

    backups.sort_by(|a, b| (b.created_at, &b.file).cmp(&(a.created_at, &a.file)));

    backups
}

pub const DATABASE_DUMPS_KEPT: usize = 5;

pub fn prune_database_dumps() {
    let Ok(entries) = std::fs::read_dir(directory()) else {
        return;
    };
    let mut dumps = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("db-backup-"))
        })
        .collect::<Vec<_>>();
    dumps.sort();

    for expired in dumps.iter().take(dumps.len().saturating_sub(DATABASE_DUMPS_KEPT)) {
        let _ = std::fs::remove_file(expired);
    }
}

pub fn all() -> Vec<Backup> {
    all_in(&directory())
}

pub fn find(file: &str) -> Option<PathBuf> {
    describe(file)?;

    let path = directory().join(file);

    path.is_file().then_some(path)
}

pub fn delete(file: &str) -> bool {
    is_archive(file) && find(file).is_some_and(|path| std::fs::remove_file(path).is_ok())
}

pub fn total_bytes() -> u64 {
    all().iter().map(|backup| backup.bytes).sum()
}

pub async fn free_bytes() -> Option<u64> {
    let directory = directory();
    let target = if directory.is_dir() {
        directory
    } else {
        laravel::config().app.base_path.clone()
    };
    let output = Process::new(["df".to_owned(), "-Pk".to_owned(), target.to_string_lossy().into_owned()])
        .run()
        .await
        .ok()?;

    output.successful().then_some(())?;

    let text = output.output();
    let available = text.lines().nth(1)?.split_whitespace().nth(3)?;

    available.parse::<u64>().ok().map(|kilobytes| kilobytes * 1024)
}

pub fn last_automatic() -> Option<Timestamp> {
    all()
        .into_iter()
        .find(|backup| backup.kind == AUTOMATIC)
        .map(|backup| backup.created_at)
}

pub fn file_size(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;

    while size >= 1024.0 && unit < units.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.1} {}", units[unit])
    }
}

pub async fn create(automatic: bool) -> laravel::Result<PathBuf> {
    let directory = directory();
    std::fs::create_dir_all(&directory)?;
    ensure_room(&directory).await?;

    let kind = if automatic { AUTOMATIC } else { MANUAL };
    let stamp = stamp(laravel::now().timestamp());
    let extension = dump_extension()?;
    let archive = directory.join(format!("backup-{stamp}-{kind}.zip"));
    let dump = directory.join(format!(".backup-{stamp}.{extension}"));

    let written = async {
        dump_database(&dump).await?;
        write_archive(&archive, &dump, extension, kind).await
    }
    .await;

    let _ = std::fs::remove_file(&dump);

    if let Err(error) = written {
        let _ = std::fs::remove_file(&archive);

        return Err(error);
    }

    if automatic {
        prune().await?;
    }

    Ok(archive)
}

async fn ensure_room(directory: &Path) -> laravel::Result<()> {
    let last = all_in(directory)
        .into_iter()
        .find(|backup| backup.kind != BEFORE_UPDATE);
    let free = free_bytes().await;

    if let (Some(last), Some(free)) = (last, free)
        && (free as f64) < last.bytes as f64 * 1.2
    {
        return Err(laravel::Error::msg(
            t_with(
                "There is not enough free disk space for another backup: :free is free and the last backup took :size.",
                &[("free", &file_size(free)), ("size", &file_size(last.bytes))],
            )
            .await,
        ));
    }

    Ok(())
}

async fn prune() -> laravel::Result<()> {
    let keep = to_keep(&SiteSettings::current().await?);

    for backup in all()
        .into_iter()
        .filter(|backup| backup.kind == AUTOMATIC)
        .skip(usize::try_from(keep).unwrap_or(5))
    {
        let _ = std::fs::remove_file(directory().join(&backup.file));
    }

    Ok(())
}

pub fn driver_name() -> laravel::Result<&'static str> {
    Ok(driver_label(db::default_connection()?.driver()))
}

pub const fn driver_label(driver: Driver) -> &'static str {
    match driver {
        Driver::Sqlite => "sqlite",
        Driver::Postgres => "pgsql",
        Driver::MySql => "mysql",
        Driver::MariaDb => "mariadb",
    }
}

pub fn dump_extension() -> laravel::Result<&'static str> {
    Ok(if driver_name()? == "sqlite" { "sqlite" } else { "sql" })
}

pub async fn dump_database(path: &Path) -> laravel::Result<()> {
    dump_database_for(driver_name()?, path).await
}

pub async fn dump_database_for(driver: &str, path: &Path) -> laravel::Result<()> {
    match driver {
        "sqlite" => {
            let target = path.to_string_lossy().replace('\'', "''");

            db::default_connection()?
                .query(db::AssertSqlSafe(format!("VACUUM INTO '{target}'")))
                .unprepared()
                .await?;

            Ok(())
        }
        "pgsql" => dump_postgres(path).await,
        "mysql" | "mariadb" => dump_mysql(path).await,
        other => Err(laravel::Error::msg(format!(
            "Automatic backups support MySQL, MariaDB, PostgreSQL and SQLite — not \"{other}\". Back up the database manually."
        ))),
    }
}

fn connection_url() -> Option<String> {
    let config = laravel::config();
    let database = &config.database;
    let connection = database.connections.get(&database.default)?;
    let Source::Url(url) = &connection.source else {
        return None;
    };

    Some(url.clone())
}

pub fn postgres_url() -> Option<String> {
    connection_url().map(|url| dump_url(&url))
}

#[derive(Debug, PartialEq, Eq)]
pub struct MysqlTarget {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub database: String,
}

pub fn mysql_target(url: &str) -> Option<MysqlTarget> {
    let url = laravel::http::client::reqwest::Url::parse(url).ok()?;
    let database = decoded(url.path().trim_start_matches('/'));
    if database.is_empty() {
        return None;
    }

    Some(MysqlTarget {
        host: url.host_str().unwrap_or("127.0.0.1").to_owned(),
        port: url.port().unwrap_or(3306),
        user: decoded(url.username()),
        password: decoded(url.password().unwrap_or_default()),
        database,
    })
}

fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        let escaped = (bytes[index] == b'%')
            .then(|| bytes.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                output.push(byte);
                index += 3;
            }
            None => {
                output.push(bytes[index]);
                index += 1;
            }
        }
    }

    String::from_utf8_lossy(&output).into_owned()
}

fn current_mysql_target() -> Option<MysqlTarget> {
    connection_url().and_then(|url| mysql_target(&url))
}

pub fn dump_url(url: &str) -> String {
    let (base, query) = url.split_once('?').unwrap_or((url, ""));
    let kept = query
        .split('&')
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or_default();

            [
                "sslmode",
                "sslrootcert",
                "sslcert",
                "sslkey",
                "application_name",
                "options",
            ]
            .contains(&key)
        })
        .collect::<Vec<_>>()
        .join("&");

    if kept.is_empty() {
        base.to_owned()
    } else {
        format!("{base}?{kept}")
    }
}

async fn dump_postgres(path: &Path) -> laravel::Result<()> {
    let url = postgres_url()
        .ok_or_else(|| laravel::Error::msg("Backups need the PostgreSQL connection given as DATABASE_URL."))?;
    let process = Process::new([
        "pg_dump".to_owned(),
        "--no-owner".to_owned(),
        format!("--file={}", path.display()),
        format!("--dbname={url}"),
    ]);

    run_dump(process, "pg_dump", path).await
}

async fn dump_mysql(path: &Path) -> laravel::Result<()> {
    let target = current_mysql_target()
        .ok_or_else(|| laravel::Error::msg("Backups need the MySQL connection given as DATABASE_URL."))?;

    dump_mysql_with(target, path).await
}

pub async fn dump_mysql_with(target: MysqlTarget, path: &Path) -> laravel::Result<()> {
    let process = Process::new([
        "mysqldump".to_owned(),
        "--single-transaction".to_owned(),
        "--quick".to_owned(),
        "--no-tablespaces".to_owned(),
        format!("--result-file={}", path.display()),
        format!("--host={}", target.host),
        format!("--port={}", target.port),
        format!("--user={}", target.user),
        target.database,
    ])
    .env("MYSQL_PWD", target.password);

    run_dump(process, "mysqldump", path).await
}

async fn run_dump(process: Process, program: &str, path: &Path) -> laravel::Result<()> {
    let existed = path.exists();
    let output = process
        .forever()
        .run()
        .await
        .map_err(|error| laravel::Error::msg(format!("{program} could not start: {error}")))?;

    if output.successful() {
        return Ok(());
    }

    if !existed {
        let _ = std::fs::remove_file(path);
    }

    Err(laravel::Error::msg(
        format!("{}\n{}", output.output(), output.error_output())
            .trim()
            .to_owned(),
    ))
}

fn local_disk(name: &str) -> bool {
    matches!(
        laravel::config().filesystems.disks.get(name),
        Some(DiskConfig::Local(_))
    )
}

pub async fn write_archive(archive: &Path, dump: &Path, extension: &str, kind: &str) -> laravel::Result<()> {
    if !dump.is_file() {
        return Err(laravel::Error::msg(
            t("The database dump came out empty, so the backup was stopped.").await,
        ));
    }

    let include_files = includes_files(&SiteSettings::current().await?);
    let file = std::fs::File::create(archive).map_err(|_| {
        laravel::Error::msg(format!(
            "The backup file could not be created in {}.",
            archive.parent().unwrap_or(archive).display()
        ))
    })?;
    let mut zip = ZipWriter::new(file);
    let compressed = SimpleFileOptions::default().large_file(true);
    let stored = compressed.compression_method(CompressionMethod::Stored);

    zip.start_file(format!("database.{extension}"), compressed)
        .map_err(zip_error)?;
    std::io::copy(&mut std::fs::File::open(dump)?, &mut zip)?;

    let mut count = 0_u64;
    let mut bytes = 0_u64;

    if include_files {
        let roots = [
            ("files/", site_bundle::MEDIA_DISK, ""),
            ("private-files/", site_bundle::PRIVATE_MEDIA_DISK, "media"),
        ];

        for (prefix, disk_name, folder) in roots {
            if !local_disk(disk_name) {
                continue;
            }

            let disk = storage::disk(disk_name)?;

            if !folder.is_empty() && !disk.directory_exists(folder).await? {
                continue;
            }

            let mut files = disk.all_files(folder);

            while let Some(path) = files.try_next().await? {
                zip.start_file(format!("{prefix}{path}"), stored).map_err(zip_error)?;

                let mut read = disk.read_stream(&path).await?;

                while let Some(chunk) = read.stream.try_next().await? {
                    bytes += chunk.len() as u64;
                    zip.write_all(&chunk)?;
                }

                count += 1;
            }
        }
    }

    let manifest = json!({
        "format": 1,
        "app_version": site_bundle::app_version(),
        "migrations": site_bundle::applied_migrations().await?,
        "database": driver_name()?,
        "kind": kind,
        "created_at": laravel::now().timestamp().to_string(),
        "files": { "count": count, "bytes": bytes },
    });

    zip.start_file(site_bundle::MANIFEST_ENTRY, compressed)
        .map_err(zip_error)?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    zip.finish().map_err(zip_error)?;

    Ok(())
}

fn zip_error(error: zip::result::ZipError) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}

pub struct BackupFailedEmail {
    recipient: String,
    from: Address,
    subject: String,
    frame: MailFrame,
    data: Value,
}

impl Mailable for BackupFailedEmail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .from(self.from.clone())
            .to(self.recipient.as_str())
            .subject(self.subject.clone())
            .view(view("mail.backup-failed", with_frame(&self.data, &self.frame))))
    }
}

pub fn settings_url() -> String {
    format!(
        "{}/admin/settings/backups",
        laravel::config().app.url.trim_end_matches('/')
    )
}

pub async fn notify_failure(settings: &SiteSettings, reason: &str, saved_locally: bool) {
    let brand = settings.brand_name();
    let email = settings.contact_email().trim().to_owned();
    let slack = submissions::slack_webhook_url(settings);
    let count = reason.chars().count();
    let reason = reason.chars().skip(count.saturating_sub(600)).collect::<String>();
    let subject = if saved_locally {
        t_with("The off-site copy of the :app backup failed", &[("app", &brand)]).await
    } else {
        t_with("The automatic backup of :app failed", &[("app", &brand)]).await
    };
    let summary = if saved_locally {
        t_with(
            "The automatic backup of :app was saved on the server, but copying it off-site failed.",
            &[("app", &brand)],
        )
        .await
    } else {
        t_with(
            "The automatic backup of :app did not finish, so no new backup was made.",
            &[("app", &brand)],
        )
        .await
    };
    let url = settings_url();

    if !email.is_empty() {
        let message = BackupFailedEmail {
            frame: mail_frame::current().await,
            recipient: email,
            from: Address::new(laravel::config().mail.from.email().to_owned()).with_name(brand.clone()),
            subject: subject.clone(),
            data: json!({
                "greeting": t("Hello,").await,
                "summary": summary,
                "reason": t_with("Reason: :reason", &[("reason", &reason)]).await,
                "action": t("Open Settings → Backups").await,
                "url": url,
            }),
        };

        if let Err(error) = mail::send(message).await {
            tracing::warn!(reason = %mailer::reason(&error), "the backup failure email could not be sent");
        }
    }

    if let Some(webhook) = slack {
        let escaped = reason.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let payload = json!({
            "text": subject,
            "blocks": [
                { "type": "header", "text": { "type": "plain_text", "text": subject, "emoji": true } },
                { "type": "section", "text": { "type": "mrkdwn", "text": escaped } },
                { "type": "actions", "elements": [{
                    "type": "button",
                    "text": { "type": "plain_text", "text": t("Open backups").await, "emoji": true },
                    "url": url,
                }] },
            ],
        });

        if let Err(error) = public_url_guard::post_json(&webhook, &payload, 10).await {
            tracing::warn!(%error, "the backup failure could not be posted to Slack");
        }
    }
}

pub struct RestorePlan {
    pub archive: PathBuf,
    pub manifest: Value,
}

pub async fn plan_restore(file: &str) -> Result<RestorePlan, String> {
    let name = Path::new(file)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(archive) = name.ends_with(".zip").then(|| find(&name)).flatten() else {
        return Err(format!(
            "There is no backup called {name} in {}.",
            directory().display()
        ));
    };
    let manifest = read_manifest(&archive).ok_or_else(|| format!("{name} is not a Wire Up backup."))?;
    let driver = driver_name().map_err(error_text)?;

    if manifest["database"].as_str() != Some(driver) {
        return Err(format!(
            "This backup holds a {} database, but this site runs {driver}. Restore it by hand.",
            manifest["database"].as_str().unwrap_or("different")
        ));
    }

    let applied = site_bundle::applied_migrations().await.map_err(error_text)?;

    if manifest["migrations"]
        .as_i64()
        .is_some_and(|migrations| migrations > applied)
    {
        return Err(
            "This backup comes from a newer version of Wire Up. Update this site first, then restore it.".to_owned(),
        );
    }

    if entry_size(&archive, &database_entry().map_err(error_text)?).is_none() {
        return Err("This backup has no database in it.".to_owned());
    }

    Ok(RestorePlan { archive, manifest })
}

fn read_manifest(archive: &Path) -> Option<Value> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive).ok()?).ok()?;
    let entry = zip.by_name(site_bundle::MANIFEST_ENTRY).ok()?;

    serde_json::from_reader::<_, Value>(entry).ok().filter(Value::is_object)
}

fn entry_size(archive: &Path, name: &str) -> Option<u64> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive).ok()?).ok()?;

    zip.by_name(name).ok().map(|entry| entry.size())
}

fn database_entry() -> laravel::Result<String> {
    Ok(format!("database.{}", dump_extension()?))
}

pub fn extract_database(archive: &Path, target: &Path) -> Result<(), String> {
    let entry = database_entry().map_err(error_text)?;
    let expected = entry_size(archive, &entry).unwrap_or(0);

    if expected == 0 {
        return Err("The database in this backup is empty or cannot be read, so nothing was restored.".to_owned());
    }

    (|| -> Result<u64, String> {
        let file = std::fs::File::open(archive).map_err(error_text)?;
        let mut zip = zip::ZipArchive::new(file).map_err(error_text)?;
        let mut source = zip.by_name(&entry).map_err(error_text)?;
        let mut output = std::fs::File::create(target).map_err(error_text)?;

        std::io::copy(&mut source, &mut output).map_err(error_text)
    })()
    .map(|_| ())
    .map_err(|error| format!("The database in this backup could not be unpacked, so nothing was restored: {error}"))
}

pub async fn load_database(path: &Path) -> Result<(), String> {
    load_database_for(driver_name().map_err(error_text)?, path).await
}

pub async fn load_database_for(driver: &str, path: &Path) -> Result<(), String> {
    match driver {
        "sqlite" => load_sqlite(path).await.map_err(error_text),
        "pgsql" => load_postgres(path).await,
        "mysql" | "mariadb" => load_mysql(path).await,
        other => Err(format!(
            "Restoring supports MySQL, MariaDB, PostgreSQL and SQLite — not \"{other}\". Restore the database manually."
        )),
    }
}

fn error_text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

async fn load_sqlite(path: &Path) -> laravel::Result<()> {
    let source = db::manager().connect(laravel::config::database::ConnectionConfig::new(format!(
        "sqlite://{}?mode=ro",
        path.display()
    )))?;
    let objects = source
        .query(db::AssertSqlSafe(
            "SELECT type, name, sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 ELSE 2 END, rowid"
                .to_owned(),
        ))
        .select_as::<(String, String, String)>()
        .await?;
    let has_sequence = source
        .query(db::AssertSqlSafe(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'sqlite_sequence'".to_owned(),
        ))
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
        > 0;
    drop(source);

    let live = db::default_connection()?;
    let current = live
        .query(db::AssertSqlSafe(
            "SELECT type, name FROM sqlite_master WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%'"
                .to_owned(),
        ))
        .select_as::<(String, String)>()
        .await?;

    let mut script = vec![
        "PRAGMA foreign_keys = OFF".to_owned(),
        format!(
            "ATTACH DATABASE '{}' AS restore_source",
            path.to_string_lossy().replace('\'', "''")
        ),
        "BEGIN IMMEDIATE".to_owned(),
    ];

    for (kind, name) in &current {
        script.push(format!("DROP {} IF EXISTS main.{}", kind.to_uppercase(), quoted(name)));
    }

    for (kind, name, sql) in &objects {
        script.push(sql.clone());

        if kind == "table" {
            script.push(format!(
                "INSERT INTO main.{0} SELECT * FROM restore_source.{0}",
                quoted(name)
            ));
        }
    }

    if has_sequence {
        script.push("DELETE FROM main.sqlite_sequence".to_owned());
        script.push("INSERT INTO main.sqlite_sequence SELECT * FROM restore_source.sqlite_sequence".to_owned());
    }

    script.push("COMMIT".to_owned());
    script.push("DETACH DATABASE restore_source".to_owned());
    script.push("PRAGMA foreign_keys = ON".to_owned());

    live.query(db::AssertSqlSafe(script.join(";\n"))).unprepared().await?;

    Ok(())
}

async fn load_postgres(path: &Path) -> Result<(), String> {
    let url = postgres_url().ok_or("Restoring needs the PostgreSQL connection given as DATABASE_URL.")?;
    let output = Process::new([
        "psql".to_owned(),
        "--quiet".to_owned(),
        "--single-transaction".to_owned(),
        "--set=ON_ERROR_STOP=1".to_owned(),
        "--command=DROP SCHEMA public CASCADE; CREATE SCHEMA public;".to_owned(),
        format!("--file={}", path.display()),
        format!("--dbname={url}"),
    ])
    .forever()
    .run()
    .await
    .map_err(|error| format!("Restoring the database needs the psql command on the server: {error}"))?;

    if output.successful() {
        Ok(())
    } else {
        Err(format!("{}\n{}", output.output(), output.error_output())
            .trim()
            .to_owned())
    }
}

async fn load_mysql(path: &Path) -> Result<(), String> {
    let target = current_mysql_target().ok_or("Restoring needs the MySQL connection given as DATABASE_URL.")?;
    let objects = db::default_connection()
        .map_err(error_text)?
        .query(db::AssertSqlSafe(
            "SELECT table_name, table_type FROM information_schema.tables WHERE table_schema = DATABASE()".to_owned(),
        ))
        .select_as::<(String, String)>()
        .await
        .map_err(error_text)?;

    load_mysql_with(target, &mysql_drops(&objects), path).await
}

pub fn mysql_drops(objects: &[(String, String)]) -> String {
    objects
        .iter()
        .map(|(name, kind)| {
            let object = if kind == "VIEW" { "VIEW" } else { "TABLE" };
            format!("DROP {object} IF EXISTS {};", backticked(name))
        })
        .collect()
}

pub async fn load_mysql_with(target: MysqlTarget, drops: &str, path: &Path) -> Result<(), String> {
    let output = Process::new([
        "mysql".to_owned(),
        format!("--host={}", target.host),
        format!("--port={}", target.port),
        format!("--user={}", target.user),
        format!("--execute=SET FOREIGN_KEY_CHECKS=0;{drops}\nsource {}", path.display()),
        target.database,
    ])
    .env("MYSQL_PWD", target.password)
    .forever()
    .run()
    .await
    .map_err(|error| format!("Restoring the database needs the mysql command on the server: {error}"))?;

    if output.successful() {
        Ok(())
    } else {
        Err(format!("{}\n{}", output.output(), output.error_output())
            .trim()
            .to_owned())
    }
}

fn backticked(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

pub async fn restore_files(archive: &Path) -> laravel::Result<u64> {
    let names = {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?).map_err(zip_error)?;

        (0..zip.len())
            .filter_map(|index| {
                zip.by_index(index)
                    .ok()
                    .and_then(|entry| entry.name().ok().map(std::borrow::Cow::into_owned))
            })
            .collect::<Vec<_>>()
    };
    let disks = [
        ("files/", site_bundle::MEDIA_DISK),
        ("private-files/", site_bundle::PRIVATE_MEDIA_DISK),
    ];
    let mut restored = 0;

    for name in names {
        for (prefix, disk_name) in disks {
            let Some(relative) = name.strip_prefix(prefix) else {
                continue;
            };

            if relative.ends_with('/') || !site_bundle::is_safe_relative_path(relative) {
                continue;
            }

            let contents = {
                let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?).map_err(zip_error)?;
                let mut entry = zip.by_name(&name).map_err(zip_error)?;
                let mut contents = Vec::with_capacity(usize::try_from(entry.size()).unwrap_or(0));
                std::io::Read::read_to_end(&mut entry, &mut contents)?;

                contents
            };

            storage::disk(disk_name)?.put(relative, contents).await?;
            restored += 1;
        }
    }

    Ok(restored)
}

pub async fn run_pending_migrations() -> laravel::Result<()> {
    crate::console::run_self(&["migrate", "--force"])
        .await
        .map_err(|output| {
            laravel::Error::msg(format!(
                "The backup was restored, but bringing its database up to date failed: {output}"
            ))
        })
}
