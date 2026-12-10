use std::path::{Path, PathBuf};

use laravel::prelude::*;
use serde_json::json;

use crate::models::Media;
use crate::services::media_store::{self, IncomingFile, UploadDetails, UploadError};
use crate::services::public_url_guard::{self, UrlError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFile {
    pub path: String,
    pub bytes: u64,
}

pub fn root() -> std::io::Result<PathBuf> {
    let root = laravel::config().app.storage_path("app/import");
    std::fs::create_dir_all(&root)?;

    root.canonicalize()
}

pub fn files(root: &Path, extension: Option<&str>) -> std::io::Result<Vec<ImportFile>> {
    let extension = extension
        .map(|extension| extension.trim_start_matches('.').to_lowercase())
        .filter(|extension| !extension.is_empty());
    let mut files = Vec::new();
    let mut folders = vec![root.to_owned()];

    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }

            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push(path);
                continue;
            }
            if !kind.is_file() {
                continue;
            }

            let matches = extension.as_deref().is_none_or(|wanted| {
                path.extension()
                    .is_some_and(|actual| actual.to_string_lossy().to_lowercase() == wanted)
            });
            if matches && let Ok(relative) = path.strip_prefix(root) {
                files.push(ImportFile {
                    path: relative.to_string_lossy().into_owned(),
                    bytes: entry.metadata()?.len(),
                });
            }
        }
    }

    files.sort_by(|first, second| first.path.cmp(&second.path));

    Ok(files)
}

pub fn resolve_within(root: &Path, path: &str) -> Option<PathBuf> {
    let candidate = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        root.join(path)
    };
    let resolved = candidate.canonicalize().ok()?;

    (resolved.is_file() && resolved.starts_with(root) && resolved != root).then_some(resolved)
}

pub async fn import_file(
    path: &Path,
    alt_text: Option<String>,
    private: bool,
    from_import_folder: bool,
) -> Result<Media, UploadError> {
    let file = IncomingFile::local(path).await?;
    let details = UploadDetails {
        alt_text: alt_text.filter(|alt| !alt.trim().is_empty()),
        metadata: from_import_folder.then(|| json!({ "source": "import" })),
        ..UploadDetails::default()
    };

    media_store::store(&file, details, private).await
}

const URL_MAX_BYTES: u64 = 20 * 1024 * 1024;
const URL_TIMEOUT_SECONDS: i64 = 20;

#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    #[error(transparent)]
    Url(#[from] UrlError),
    #[error(transparent)]
    Upload(#[from] UploadError),
    #[error("The URL returned an empty response.")]
    Empty,
    #[error("Unsupported file type. Supported types: JPEG, PNG, WebP, GIF, and PDF.")]
    Unsupported,
}

pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    match imagesize::image_type(bytes) {
        Ok(imagesize::ImageType::Jpeg) => return Some("image/jpeg"),
        Ok(imagesize::ImageType::Png) => return Some("image/png"),
        Ok(imagesize::ImageType::Gif) => return Some("image/gif"),
        Ok(imagesize::ImageType::Webp) => return Some("image/webp"),
        _ => {}
    }

    if bytes.starts_with(b"%PDF-") {
        return Some("application/pdf");
    }
    if bytes.get(4..8) == Some(b"ftyp") {
        return Some(if bytes.get(8..12) == Some(b"qt  ") {
            "video/quicktime"
        } else {
            "video/mp4"
        });
    }

    None
}

pub fn extension_for(mime_type: &str) -> &'static str {
    match mime_type {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "application/pdf" => "pdf",
        "video/quicktime" => "mov",
        "video/mp4" => "mp4",
        _ => "bin",
    }
}

pub struct TemporaryFile(PathBuf);

impl TemporaryFile {
    pub async fn write(bytes: &[u8]) -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!("wireup-remote-{}", laravel::str::uuid()));
        tokio::fs::write(&path, bytes).await?;

        Ok(Self(path))
    }

    pub fn incoming(&self, name: String, mime_type: &str, size: usize) -> IncomingFile {
        IncomingFile::new(self.0.clone(), name, mime_type, size as u64)
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).ok();
    }
}

pub async fn import_from_url(url: &str, alt_text: Option<String>) -> Result<Media, RemoteError> {
    let fetched = public_url_guard::get(url, URL_TIMEOUT_SECONDS, URL_MAX_BYTES).await?;
    if fetched.bytes.is_empty() {
        return Err(RemoteError::Empty);
    }

    let mime_type = sniff(&fetched.bytes)
        .filter(|mime_type| !mime_type.starts_with("video/"))
        .ok_or(RemoteError::Unsupported)?;
    let stem = laravel::http::client::reqwest::Url::parse(url.trim())
        .ok()
        .and_then(|parsed| {
            Path::new(parsed.path())
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .filter(|stem| !stem.slug().is_empty())
        .unwrap_or_else(|| "imported".to_owned());

    let temporary = TemporaryFile::write(&fetched.bytes).await.map_err(UploadError::from)?;
    let file = temporary.incoming(
        format!("{stem}.{}", extension_for(mime_type)),
        mime_type,
        fetched.bytes.len(),
    );
    let details = UploadDetails {
        alt_text: alt_text.filter(|alt| !alt.trim().is_empty()),
        metadata: Some(json!({ "source": "url", "origin_url": url })),
        ..UploadDetails::default()
    };

    Ok(media_store::store(&file, details, false).await?)
}
