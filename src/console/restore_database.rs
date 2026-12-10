use laravel::console::{Console, command};

use crate::services::backups;

/// Replace this site's database with a database backup, such as one taken before an update
#[command("wireup:backup:restore-database")]
async fn restore_database(
    /// The backup's file name, e.g. db-backup-2026-11-06-120000.sqlite
    file: String,
    /// Restore without asking first
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let name = std::path::Path::new(&file)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let directory = backups::directory();
    let extension = backups::dump_extension()?;
    let path = directory.join(&name);

    if !name.starts_with("db-backup-") || !name.ends_with(&format!(".{extension}")) || !path.is_file() {
        console.error(format!(
            "There is no {} database backup called {name} in {}.",
            backups::driver_name()?,
            directory.display()
        ));

        return Ok(1);
    }

    if !force
        && !console
            .confirm(format!("Replace this site's database with {name}?"))
            .default(false)
            .await?
    {
        console.info("Nothing was restored.");

        return Ok(0);
    }

    if let Err(problem) = backups::load_database(&path).await {
        console.error(problem);

        return Ok(1);
    }
    laravel::cache::flush().await?;

    console.info(format!("Restored the database from {name}."));

    Ok(0)
}
