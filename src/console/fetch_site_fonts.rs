use laravel::console::{Console, command};

use crate::services::site_fonts;

/// Copy the site's Google fonts to this server and remove the ones no longer used
#[command("wireup:fonts:fetch")]
async fn fetch_site_fonts(console: &mut Console) -> laravel::Result<()> {
    if !site_fonts::enabled() {
        console.warn("Local fonts are turned off with WIREUP_LOCAL_FONTS.");

        return Ok(());
    }

    let refreshed = site_fonts::refresh().await?;

    for family in &refreshed.added {
        console.info(format!("Copied {family}."));
    }
    for family in &refreshed.matched {
        console.info(format!("Measured {family} for its fallback font."));
    }
    for (family, error) in &refreshed.failed {
        console.warn(format!("{family}: {error}"));
    }
    if refreshed.removed > 0 {
        console.line(format!("Removed {} unused fonts.", refreshed.removed));
    }
    if refreshed.added.is_empty() && refreshed.matched.is_empty() && refreshed.failed.is_empty() {
        console.line("The site's fonts are up to date.");
    }

    Ok(())
}
