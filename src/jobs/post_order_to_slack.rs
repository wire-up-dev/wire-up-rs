use laravel::queue::{Queueable, job};

use crate::models::Order;
use crate::services::order_messages;
use crate::services::public_url_guard;
use crate::services::site_settings::SiteSettings;
use crate::services::submissions;

#[derive(Queueable)]
pub struct PostOrderToSlack {
    pub order_id: i64,
}

#[job(tries = 3, backoff = 1.minutes(), timeout = 30.seconds())]
impl PostOrderToSlack {
    async fn handle(self) -> laravel::Result<()> {
        let settings = SiteSettings::current().await?;
        let (Some(order), Some(url)) = (
            Order::find(self.order_id).await?,
            submissions::slack_webhook_url(&settings),
        ) else {
            return Ok(());
        };

        public_url_guard::post_json(&url, &order_messages::slack_payload(&order).await?, 10)
            .await
            .map_err(|error| laravel::Error::msg(format!("Slack webhook failed: {error}")))
    }
}
