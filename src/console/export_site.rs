use std::path::PathBuf;

use laravel::console::{Console, command};

use crate::services::site_exporter;

/// Export this site to a transferable bundle
#[command("wireup:export")]
async fn export_site(
    /// Where to write the bundle
    #[arg(long)]
    path: Option<String>,
    /// Include API keys and mail credentials
    #[arg(long)]
    with_secrets: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let path = match path.filter(|path| !path.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => laravel::config()
            .app
            .storage_path("app/transfers")
            .join(site_exporter::bundle_name(None).await?),
    };
    let manifest = site_exporter::export(&path, with_secrets).await?;
    let detail = |label: &str, value: String| format!("{label:<14} {value}");

    console.line(detail("Bundle", path.display().to_string()));
    console.line(detail(
        "Version",
        manifest["app_version"].as_str().unwrap_or("unknown").to_owned(),
    ));
    console.line(detail(
        "Secrets",
        if with_secrets { "included" } else { "excluded" }.to_owned(),
    ));

    if let Some(tables) = manifest["tables"].as_object() {
        for (table, count) in tables {
            console.line(detail(table, count.to_string()));
        }
    }

    let media = &manifest["media"];

    console.line(detail(
        "media files",
        format!(
            "{} ({})",
            media["count"].as_u64().unwrap_or(0),
            human_bytes(media["bytes"].as_u64().unwrap_or(0))
        ),
    ));

    let missing = media["missing"].as_array().cloned().unwrap_or_default();

    if !missing.is_empty() {
        console.warn(format!(
            "{} media file(s) are recorded but missing on disk:",
            missing.len()
        ));

        for source in missing {
            let source = source.as_str().unwrap_or_default();

            console.line(format!(
                "  • {}",
                if source.is_empty() { "(blank source)" } else { source }
            ));
        }
    }

    console.success("Site exported.");

    Ok(())
}

fn human_bytes(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;

    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{value} {}", units[unit])
    } else {
        format!("{} {}", (value * 10.0).round() / 10.0, units[unit])
    }
}
