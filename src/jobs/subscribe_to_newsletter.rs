use laravel::queue::{Attempt, Queueable, job};
use laravel::time::ToSpan;

use crate::models::Submission;
use crate::services::newsletter::{self, Outcome};
use crate::services::site_settings::SiteSettings;
use crate::services::submissions::mark_newsletter;

pub const BACKOFF_SECONDS: [i64; 4] = [60, 300, 900, 3600];
pub const TRIES: u32 = 5;

#[derive(Queueable)]
pub struct SubscribeToNewsletter {
    pub submission_id: i64,
}

#[job(tries = 5, timeout = 30.seconds())]
impl SubscribeToNewsletter {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let settings = SiteSettings::current().await?;
        let submission = Submission::find(self.submission_id).await?;
        let provider = newsletter::provider(&settings);

        let (Some(submission), Some(provider)) = (submission, provider) else {
            return Ok(());
        };
        let Some(email) = submission.email.clone() else {
            return Ok(());
        };
        if submission.newsletter_status() == Some("synced") {
            return Ok(());
        }

        let outcome =
            newsletter::subscribe(&settings, &email, submission.name.as_deref(), submission.ip.as_deref()).await;

        match outcome {
            Outcome::Synced => mark_newsletter(&submission, provider, "synced", None).await,
            Outcome::Failed { message, retryable } if retryable && attempt.number() < TRIES => {
                mark_newsletter(&submission, provider, "retrying", Some(&message)).await?;
                let index = usize::try_from(attempt.number()).unwrap_or(1).saturating_sub(1);
                attempt.release(BACKOFF_SECONDS.get(index).copied().unwrap_or(3600).seconds());
                Ok(())
            }
            Outcome::Failed { message, .. } => {
                mark_newsletter(&submission, provider, "failed", Some(&message)).await?;
                attempt.fail(laravel::Error::msg(message));
                Ok(())
            }
        }
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        let Some(submission) = Submission::find(self.submission_id).await? else {
            return Ok(());
        };
        let Some(status) = submission
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("newsletter"))
        else {
            return Ok(());
        };
        if matches!(
            status.get("status").and_then(serde_json::Value::as_str),
            Some("synced" | "failed")
        ) {
            return Ok(());
        }
        let provider = status
            .get("provider")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();

        mark_newsletter(&submission, &provider, "failed", Some(&error.to_string())).await
    }
}
