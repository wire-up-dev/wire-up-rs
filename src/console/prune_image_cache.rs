use laravel::console::{Console, command};

use crate::services::image_service;

/// Prune the transformed image cache down to its size cap
#[command("wireup:prune-image-cache")]
async fn prune_image_cache(console: &mut Console) -> laravel::Result<()> {
    let deleted = prune().await?;

    console.line(if deleted == 0 {
        "Image cache is within its size cap.".to_owned()
    } else {
        format!("Pruned {deleted} cached image variants.")
    });

    Ok(())
}

async fn prune() -> laravel::Result<usize> {
    let megabytes = image_service::cache_megabytes();
    let root = image_service::cache_root();

    Ok(
        tokio::task::spawn_blocking(move || image_service::prune_in(&root, megabytes))
            .await
            .map_err(|_| laravel::abort(500))??,
    )
}
