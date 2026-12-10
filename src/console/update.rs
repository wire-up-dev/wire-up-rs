use laravel::console::{Console, command};

use crate::services::{updater, updates};

pub const WAITING: u8 = 75;

/// Install a signed Wire Up release now
#[command("wireup:update")]
async fn update(
    /// The release tag to install, instead of the newest one
    #[arg(long)]
    tag: Option<String>,
    /// Run even when already on that version
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let current = updates::current_version();
    let tag = match tag.map(|tag| tag.trim().to_owned()).filter(|tag| !tag.is_empty()) {
        Some(tag) => tag,
        None => {
            if updates::available().await.is_none() {
                updates::check().await;
            }
            match updates::available().await {
                Some(tag) => tag,
                None if force => current.clone(),
                None => {
                    console.info("Already up to date.");

                    return Ok(0);
                }
            }
        }
    };

    if updates::parse_version(&tag).is_none() {
        console.error(format!("{tag} is not a release tag like v1.2.3."));

        return Ok(1);
    }

    if tag == current && !force {
        console.info("Already up to date.");

        return Ok(0);
    }

    if matches!(updates::state().await.status.as_str(), "pending" | "running") {
        console.error("Another update is already running.");

        return Ok(1);
    }

    console.info(format!("Update Wire Up to {tag}"));

    if !updater::run_if_server_free(&tag).await {
        console.warn("Another site on this server is updating, so this one waits for its turn.");

        return Ok(WAITING);
    }

    let state = updates::state().await;
    if state.status == "finished" {
        console.success(format!(
            "Wire Up is now on {tag}. The running server restarts on it within a few seconds."
        ));

        return Ok(0);
    }

    console.error(format!(
        "The update stopped at the step \"{}\".",
        state.step.as_deref().unwrap_or_default()
    ));
    if let Some(output) = state.output.as_deref().filter(|output| !output.is_empty()) {
        console.line(output);
    }
    match state.rolled_back_to {
        Some(version) => console.warn(format!(
            "The update failed, so Wire Up was put back on {version}. The site is live again."
        )),
        None => console.warn("The site is still live on the version it had."),
    }

    Ok(1)
}
