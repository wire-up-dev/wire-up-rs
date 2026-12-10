use laravel::queue::{Queueable, job};

use crate::models::Submission;
use crate::services::public_url_guard;
use crate::services::site_settings::SiteSettings;
use crate::services::submissions;

#[derive(Queueable)]
pub struct PostSubmissionToSlack {
    pub submission_id: i64,
}

#[job(tries = 3, backoff = 1.minutes(), timeout = 30.seconds())]
impl PostSubmissionToSlack {
    async fn handle(self) -> laravel::Result<()> {
        let settings = SiteSettings::current().await?;
        let (Some(submission), Some(url)) = (
            Submission::find(self.submission_id).await?,
            submissions::slack_webhook_url(&settings),
        ) else {
            return Ok(());
        };

        public_url_guard::post_json(&url, &submissions::slack_payload(&submission).await, 10)
            .await
            .map_err(|error| laravel::Error::msg(format!("Slack webhook failed: {error}")))
    }
}
