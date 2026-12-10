use laravel::console::{Console, command};

use crate::models::behaviours::HasPublishing;
use crate::models::{Page, Record};
use crate::services::breadcrumbs::Crumbable;
use crate::services::share_images;

/// Generate the fallback share images for every published page and record
#[command("wireup:og:generate")]
async fn generate_share_images(
    /// Rebuild images that are already current
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let mut made = 0;
    let mut skipped = 0;

    for page in Page::query().get().await? {
        if force {
            share_images::forget("page", page.id);
        }
        for locale in page.published_locales() {
            if share_images::generate(Crumbable::Page(&page), &locale).await? {
                made += 1;
            } else {
                skipped += 1;
            }
        }
    }

    for record in Record::query().get().await? {
        if force {
            share_images::forget("record", record.id);
        }
        for locale in record.published_locales() {
            if share_images::generate(Crumbable::Record(&record), &locale).await? {
                made += 1;
            } else {
                skipped += 1;
            }
        }
    }

    console.info(format!("Generated or confirmed {made} share images."));
    if skipped > 0 {
        console.warn(format!(
            "Skipped {skipped} without a usable title, or because the server has no fonts installed."
        ));
    }

    Ok(0)
}
