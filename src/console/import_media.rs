use std::path::Path;

use laravel::console::{Console, command};

use crate::services::media_import;

/// Import a local file into the media library
#[command("wireup:media:import")]
async fn import_media(
    /// One or more files to import
    #[arg(required = true)]
    path: Vec<String>,
    /// Alt text for the imported file
    #[arg(long)]
    alt: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let mut failed = false;

    for path in path {
        let Some(resolved) = Path::new(&path)
            .canonicalize()
            .ok()
            .filter(|resolved| resolved.is_file())
        else {
            console.error(format!("No file at \"{path}\"."));
            failed = true;
            continue;
        };
        let name = resolved
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();

        match media_import::import_file(&resolved, alt.clone(), false, false).await {
            Ok(media) => console.line(format!("{}  id {}", media.source, media.id)),
            Err(error) => {
                console.error(format!("{name}: {error}"));
                failed = true;
            }
        }
    }

    Ok(u8::from(failed))
}
