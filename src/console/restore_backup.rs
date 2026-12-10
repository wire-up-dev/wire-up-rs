use laravel::console::{Console, command};

use crate::services::{backups, site_bundle};

/// Replace this site's database and uploaded files with a backup
#[command("wireup:backup:restore")]
async fn restore_backup(
    /// The backup's file name, from the backups folder
    file: String,
    /// Restore without asking first
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let plan = match backups::plan_restore(&file).await {
        Ok(plan) => plan,
        Err(problem) => return Err(laravel::Error::msg(problem)),
    };
    let name = plan
        .archive
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    if !force
        && !console
            .confirm(format!("Replace this site's database and uploaded files with {name}?"))
            .default(false)
            .await?
    {
        console.info("Nothing was restored.");

        return Ok(());
    }

    let directory = backups::directory();
    let extension = backups::dump_extension()?;
    let unpacked = directory.join(format!(".restore.{extension}"));
    let safety = directory.join(format!(
        "db-backup-{}.{extension}",
        backups::stamp(laravel::now().timestamp())
    ));

    let prepared =
        backups::extract_database(&plan.archive, &unpacked).and(backups::dump_database(&safety).await.map_err(
            |error| format!("The current database could not be saved first, so nothing was restored: {error}"),
        ));

    if let Err(problem) = prepared {
        let _ = std::fs::remove_file(&unpacked);

        return Err(laravel::Error::msg(problem));
    }

    let applied_before = site_bundle::applied_migrations().await?;
    let loaded = backups::load_database(&unpacked).await;
    let _ = std::fs::remove_file(&unpacked);

    if let Err(problem) = loaded {
        console.error(&problem);

        return Err(laravel::Error::msg(match backups::load_database(&safety).await {
            Ok(()) => "The backup could not be restored, so the database was put back as it was.".to_owned(),
            Err(put_back) => format!(
                "Putting the database back failed too: {put_back}. The database from before the restore is in {}.",
                safety.display()
            ),
        }));
    }

    let files = backups::restore_files(&plan.archive).await?;

    laravel::db::table("jobs").delete().await?;
    if site_bundle::applied_migrations().await? < applied_before {
        backups::run_pending_migrations().await?;
    }
    laravel::cache::flush().await?;

    console.info(format!(
        "Restored {name}: the database and {files} uploaded files. The database from before is in {}.",
        safety
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));

    Ok(())
}
