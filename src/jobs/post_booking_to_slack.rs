use laravel::queue::{Queueable, job};

use crate::models::Booking;
use crate::services::booking_messages::{self, Alert};
use crate::services::public_url_guard;
use crate::services::site_settings::SiteSettings;
use crate::services::submissions;

#[derive(Queueable)]
pub struct PostBookingToSlack {
    pub booking_id: i64,
    pub kind: Alert,
}

#[job(tries = 3, backoff = 1.minutes(), timeout = 30.seconds())]
impl PostBookingToSlack {
    async fn handle(self) -> laravel::Result<()> {
        let settings = SiteSettings::current().await?;
        let (Some(booking), Some(url)) = (
            Booking::find(self.booking_id).await?,
            submissions::slack_webhook_url(&settings),
        ) else {
            return Ok(());
        };

        public_url_guard::post_json(&url, &booking_messages::slack_payload(&booking, self.kind).await?, 10)
            .await
            .map_err(|error| laravel::Error::msg(format!("Slack webhook failed: {error}")))
    }
}
