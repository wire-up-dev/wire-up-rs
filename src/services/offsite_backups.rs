use std::path::Path;

use laravel::cache;
use laravel::config::filesystems::{DiskConfig, S3Disk};
use laravel::storage::{self, Bytes, Disk, ReadFile};
use laravel::stream::{StreamExt as _, TryStreamExt as _, try_stream};
use laravel::time::ToSpan;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use crate::localization::t_with;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::backups::{self, Backup};
use crate::services::site_settings::SiteSettings;

pub const STATE_KEY: &str = "wireup:backup:offsite";

const FILES_KEY: &str = "wireup:offsite:files";

const TEST_DISK: &str = "offsite";

const PROBE: &str = ".wire-up-connection-test";

pub const CONNECT_TIMEOUT_SECONDS: i64 = 10;

pub const REQUEST_TIMEOUT_MINUTES: i64 = 5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Connection {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub folder: String,
    pub access_key: String,
    pub secret_key: String,
}

impl Connection {
    pub fn saved(settings: &SiteSettings) -> Self {
        let text = |key: &str| settings.string(key).trim().to_owned();

        Self {
            endpoint: text("offsite_endpoint"),
            region: text("offsite_region"),
            bucket: text("offsite_bucket"),
            folder: text("offsite_folder").trim_matches('/').to_owned(),
            access_key: text("offsite_access_key"),
            secret_key: text("offsite_secret_key"),
        }
    }

    pub fn connected(&self) -> bool {
        !self.bucket.is_empty() && !self.access_key.is_empty() && !self.secret_key.is_empty()
    }

    pub fn location(&self) -> String {
        format!("{}/{}", self.bucket, self.folder)
            .trim_end_matches('/')
            .to_owned()
    }

    pub fn path(&self, file: &str) -> String {
        format!("{}/{file}", self.folder).trim_start_matches('/').to_owned()
    }

    pub fn disk(&self) -> laravel::Result<Disk> {
        if laravel::config().filesystems.disks.contains_key(TEST_DISK) {
            return storage::disk(TEST_DISK);
        }

        let region = if self.region.is_empty() { "auto" } else { &self.region };
        let mut disk = S3Disk::new(&self.bucket, region)
            .credentials(&self.access_key, &self.secret_key)
            .connect_timeout(CONNECT_TIMEOUT_SECONDS.seconds())
            .timeout(REQUEST_TIMEOUT_MINUTES.minutes());

        if !self.endpoint.is_empty() {
            disk = disk.endpoint(&self.endpoint).path_style();
        }

        storage::build(DiskConfig::S3(disk))
    }

    fn files_key(&self) -> String {
        let digest = Sha256::digest(format!("{}|{}", self.endpoint, self.location()));

        format!("{FILES_KEY}:{}", &hex::encode(digest)[..32])
    }
}

pub fn reason(error: &laravel::Error) -> String {
    let text = error.to_string();
    let text = text.trim();

    if text.chars().count() > 300 {
        format!("{}…", text.chars().take(299).collect::<String>())
    } else {
        text.to_owned()
    }
}

pub async fn listing(connection: &Connection) -> laravel::Result<Vec<Backup>> {
    let disk = connection.disk()?;
    let paths = disk.files(&connection.folder).try_collect::<Vec<_>>().await?;
    let mut found = Vec::new();

    for path in paths {
        let file = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let Some((kind, created_at)) = backups::describe(&file) else {
            continue;
        };

        if kind == backups::BEFORE_UPDATE {
            continue;
        }

        found.push(Backup {
            bytes: disk.size(&path).await?,
            file,
            kind,
            created_at,
        });
    }

    found.sort_by(|a, b| (b.created_at, &b.file).cmp(&(a.created_at, &a.file)));

    Ok(found)
}

pub async fn files(connection: &Connection) -> Option<Vec<Backup>> {
    if !connection.connected() {
        return Some(Vec::new());
    }

    let key = connection.files_key();

    if let Ok(Some(cached)) = cache::get::<Vec<Backup>>(&key).await {
        return Some(cached);
    }

    match listing(connection).await {
        Ok(found) => {
            let _ = cache::put(&key, &found, 10.minutes()).await;

            Some(found)
        }
        Err(error) => {
            tracing::warn!(reason = %reason(&error), "off-site backups could not be listed");

            None
        }
    }
}

pub async fn copy(connection: &Connection, settings: &SiteSettings, archive: &Path) -> laravel::Result<()> {
    let file = archive
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut source = tokio::fs::File::open(archive).await?;
    let chunks = try_stream! {
        let mut buffer = vec![0; 1024 * 1024];
        loop {
            let count = source.read(&mut buffer).await?;
            if count == 0 {
                break;
            }
            yield Bytes::copy_from_slice(&buffer[..count]);
        }
    };
    let disk = connection.disk()?;

    disk.write_stream::<_, std::io::Error>(&connection.path(&file), chunks)
        .await?;

    let keep = usize::try_from(settings.offsite_backups_to_keep()).unwrap_or(14);

    for old in listing(connection).await?.into_iter().skip(keep) {
        disk.delete(&connection.path(&old.file)).await?;
    }

    Ok(())
}

pub async fn copy_new_backup(settings: &SiteSettings, archive: &Path) -> Option<String> {
    let connection = Connection::saved(settings);

    if !connection.connected() {
        return None;
    }

    let file = archive
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let _ = mark_copying(&file).await;
    let result = copy(&connection, settings, archive).await;
    let _ = cache::forget(&connection.files_key()).await;

    match result {
        Ok(()) => {
            let _ = clear_state().await;

            None
        }
        Err(error) => {
            let reason = reason(&error);
            let _ = mark_failed(&file, &reason).await;

            entry(ActivityEvent::BackupOffsiteFailed)
                .label(&file)
                .properties(json!({ "reason": reason }))
                .record()
                .await;

            Some(reason)
        }
    }
}

pub async fn read(connection: &Connection, file: &str) -> laravel::Result<ReadFile> {
    let Some((kind, _)) = backups::describe(file) else {
        return Err(laravel::Error::msg("That is not a backup file."));
    };

    if kind == backups::BEFORE_UPDATE {
        return Err(laravel::Error::msg("That is not a backup file."));
    }

    connection.disk()?.read_stream(&connection.path(file)).await
}

pub async fn fetch(connection: &Connection, file: Option<&str>) -> Result<String, String> {
    let found = listing(connection).await.map_err(|error| reason(&error))?;
    let Some(chosen) = found
        .into_iter()
        .find(|backup| file.is_none_or(|file| backup.file == file))
    else {
        return Err(match file {
            None => "There are no backups in off-site storage yet.".to_owned(),
            Some(file) => format!("There is no backup called {file} in off-site storage."),
        });
    };

    let directory = backups::directory();
    let unsaved = || format!("The backup could not be saved in {}.", directory.display());
    let destination = directory.join(&chosen.file);
    let partial = directory.join(format!("{}.part", chosen.file));

    tokio::fs::create_dir_all(&directory).await.map_err(|_| unsaved())?;

    let mut source = read(connection, &chosen.file)
        .await
        .map_err(|error| reason(&error))?
        .stream;
    let mut target = tokio::fs::File::create(&partial).await.map_err(|_| unsaved())?;

    while let Some(chunk) = source.next().await {
        let chunk = chunk.map_err(|error| {
            let _ = std::fs::remove_file(&partial);
            reason(&error)
        })?;
        target.write_all(&chunk).await.map_err(|_| unsaved())?;
    }

    target.flush().await.map_err(|_| unsaved())?;
    drop(target);

    tokio::fs::rename(&partial, &destination).await.map_err(|_| unsaved())?;

    Ok(chosen.file)
}

pub async fn test(connection: &Connection) -> Result<String, String> {
    let probe = connection.path(PROBE);
    let outcome = async {
        let disk = connection.disk()?;
        disk.put(&probe, "Wire Up connection test").await?;
        disk.files(&connection.folder).try_collect::<Vec<_>>().await?;
        disk.delete(&probe).await?;

        laravel::Result::Ok(())
    }
    .await;

    match outcome {
        Ok(()) => Ok(t_with(
            "Connected. Backups will be copied to :location.",
            &[("location", &connection.location())],
        )
        .await),
        Err(error) => Err(t_with("The storage refused the test: :reason", &[("reason", &reason(&error))]).await),
    }
}

pub async fn state() -> Option<Value> {
    let Ok(Some(Value::Object(raw))) = cache::get::<Value>(STATE_KEY).await else {
        return None;
    };

    let text = |key: &str| raw.get(key).and_then(Value::as_str).map(str::to_owned);
    let mut status = text("status").unwrap_or_else(|| "failed".to_owned());
    let at = text("at").and_then(|at| at.parse::<laravel::time::Timestamp>().ok());
    let now = laravel::now().timestamp();
    let stalled_before = now.checked_sub(70.minutes()).unwrap_or(now);

    if status == "copying" && at.is_some_and(|at| at < stalled_before) {
        status = "stalled".to_owned();
    }

    Some(json!({ "status": status, "file": text("file"), "output": text("output") }))
}

pub async fn mark_copying(file: &str) -> laravel::Result<()> {
    write_state("copying", file, None).await
}

pub async fn mark_failed(file: &str, reason: &str) -> laravel::Result<()> {
    write_state("failed", file, Some(reason)).await
}

pub async fn clear_state() -> laravel::Result<()> {
    cache::forget(STATE_KEY).await?;

    Ok(())
}

async fn write_state(status: &str, file: &str, output: Option<&str>) -> laravel::Result<()> {
    let state = json!({
        "status": status,
        "file": file,
        "output": output,
        "at": laravel::now().timestamp().to_string(),
    });

    cache::put(STATE_KEY, &state, 3650.days()).await?;

    Ok(())
}
