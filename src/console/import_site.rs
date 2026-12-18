use std::path::Path;

use laravel::console::{Console, command};
use serde_json::Value;

use crate::models::User;
use crate::services::site_importer::{self, Report};

/// Import a site bundle, replacing this site
#[command("wireup:import")]
async fn import_site(
    /// Path to the bundle
    path: String,
    /// Report what the bundle holds without writing
    #[arg(long)]
    dry_run: bool,
    /// User id to credit imported content to
    #[arg(long)]
    owner: Option<i64>,
    /// Skip the confirmation prompt
    #[arg(long)]
    force: bool,
    /// Import a bundle from a newer version of this app
    #[arg(long)]
    skip_version_check: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let bundle = Path::new(&path);

    if !bundle.is_file() {
        console.error(format!("No bundle at {path}."));

        return Ok(1);
    }

    let report = if skip_version_check {
        site_importer::inspect_any_version(bundle).await?
    } else {
        site_importer::inspect(bundle, false).await?
    };

    summarize(console, &report);

    if !report.problems.is_empty() {
        for problem in &report.problems {
            console.error(problem);
        }

        return Ok(1);
    }

    if dry_run {
        console.info("Dry run only — nothing was written.");

        return Ok(0);
    }

    if !force
        && !console
            .confirm(if report.accounts {
                "This replaces every page, record, media item, setting and account on this site, and signs everyone out. Continue?"
            } else {
                "This replaces every page, record, media item and setting on this site. Continue?"
            })
            .default(false)
            .await?
    {
        console.warn("Import cancelled.");

        return Ok(0);
    }

    let owner = match owner {
        Some(owner) => Some(owner),
        None => User::query()
            .order_by(User::id.asc())
            .first()
            .await?
            .map(|user| user.id),
    };

    if skip_version_check {
        site_importer::import_any_version(bundle, owner, false).await?;
    } else {
        site_importer::import(bundle, owner, false).await?;
    }
    console.success("Site imported.");

    Ok(0)
}

fn summarize(console: &mut Console, report: &Report) {
    let detail = |label: &str, value: String| format!("{label:<14} {value}");
    let text = |key: &str| {
        report
            .manifest
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_owned()
    };

    console.line(detail("Exported", text("exported_at")));
    console.line(detail("From version", text("app_version")));

    for (table, count) in &report.tables {
        console.line(detail(table, count.to_string()));
    }

    console.line(detail(
        "media files",
        format!("{} of {}", report.media.present, report.media.expected),
    ));
}
