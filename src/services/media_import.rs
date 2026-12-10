use std::path::{Path, PathBuf};

use serde_json::json;

use crate::models::Media;
use crate::services::media_store::{self, IncomingFile, UploadDetails, UploadError};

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
