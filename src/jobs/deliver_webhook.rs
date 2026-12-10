use laravel::model::update;
use laravel::queue::{Attempt, Queueable, job};
use laravel::str::Str;
use laravel::time::ToSpan;
use serde_json::json;

use crate::localization::t;
use crate::models::{Webhook, WebhookDelivery};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::public_url_guard::{self, UrlError};
use crate::services::webhooks;

pub const BACKOFF_SECONDS: [i64; 4] = [60, 300, 900, 3600];
pub const TRIES: u32 = 5;

#[derive(Queueable)]
pub struct DeliverWebhook {
    pub delivery_id: i64,
}

async fn record(
    delivery: &WebhookDelivery,
    status: Option<u32>,
    error: Option<String>,
    excerpt: Option<String>,
) -> laravel::Result<()> {
    update!(WebhookDelivery::query().filter(WebhookDelivery::id.eq(delivery.id)) {
        status_code: status,
        error: error.clone(),
        response_excerpt: excerpt,
    })
    .await?;
    update!(Webhook::query().filter(Webhook::id.eq(delivery.webhook_id)) {
        last_status: status,
        last_error: error,
    })
    .await?;

    Ok(())
}

async fn retry_or_fail(
    delivery: &WebhookDelivery,
    attempt: &Attempt,
    status: Option<u32>,
    error: String,
    excerpt: Option<String>,
) -> laravel::Result<()> {
    record(delivery, status, Some(error.clone()), excerpt).await?;

    if attempt.number() >= TRIES {
        attempt.fail(laravel::Error::msg(error));
    } else {
        let index = usize::try_from(attempt.number()).unwrap_or(1).saturating_sub(1);
        attempt.release(BACKOFF_SECONDS.get(index).copied().unwrap_or(3600).seconds());
    }

    Ok(())
}

#[job(tries = 5, timeout = 30.seconds())]
impl DeliverWebhook {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let Some(delivery) = WebhookDelivery::find(self.delivery_id).await? else {
            return Ok(());
        };
        let Some(webhook) = Webhook::find(delivery.webhook_id).await? else {
            return Ok(());
        };
        if delivery.succeeded() {
            return Ok(());
        }

        update!(WebhookDelivery::query().filter(WebhookDelivery::id.eq(delivery.id)) {
            attempts: delivery.attempts + 1,
        })
        .await?;

        let request = match public_url_guard::pinned_post(&webhook.url).await {
            Ok(request) => request,
            Err(error) => {
                let reason = match error {
                    UrlError::Private => t("The address points to a private network, so it was not called.").await,
                    other => other.to_string(),
                };
                record(&delivery, None, Some(reason.clone()), None).await?;
                attempt.fail(laravel::Error::msg(reason));
                return Ok(());
            }
        };

        let body = serde_json::to_string(&delivery.payload)?;
        let timestamp = laravel::now().timestamp().as_second().to_string();
        let signature = webhooks::sign(&webhook.plain_secret(), &format!("{timestamp}.{body}"));

        let response = request
            .body(body, "application/json")
            .user_agent("Wire Up webhooks")
            .header("X-Wire-Up-Event", &delivery.event)
            .header("X-Wire-Up-Delivery", &delivery.uuid)
            .header("X-Wire-Up-Timestamp", &timestamp)
            .header("X-Wire-Up-Signature", format!("sha256={signature}"))
            .timeout(10.seconds())
            .send()
            .await;

        let response = match response {
            Ok(response) => response,
            Err(error) => {
                return retry_or_fail(&delivery, attempt, None, error.to_string().limit(500), None).await;
            }
        };
        let status = u32::from(response.status().as_u16());
        let excerpt = Some(response.text().limit(500));

        if response.successful() {
            record(&delivery, Some(status), None, excerpt).await?;
            update!(WebhookDelivery::query().filter(WebhookDelivery::id.eq(delivery.id)) {
                delivered_at: Some(laravel::now()),
            })
            .await?;
            update!(Webhook::query().filter(Webhook::id.eq(webhook.id)) {
                last_delivered_at: Some(laravel::now()),
            })
            .await?;

            return Ok(());
        }

        let error = t("The endpoint answered with HTTP :status.")
            .await
            .replace(":status", &status.to_string());
        retry_or_fail(&delivery, attempt, Some(status), error, excerpt).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        let delivery = WebhookDelivery::find(self.delivery_id).await?;
        let webhook = match &delivery {
            Some(delivery) => Webhook::find(delivery.webhook_id).await?,
            None => None,
        };
        let reason = delivery
            .as_ref()
            .and_then(|delivery| delivery.error.clone())
            .unwrap_or_else(|| error.to_string());
        let mut activity = entry(ActivityEvent::WebhookFailed).properties(json!({
            "event": delivery.as_ref().map(|delivery| delivery.event.clone()),
            "reason": reason,
        }));
        if let Some(webhook) = &webhook {
            activity = activity.subject("webhook", webhook.id, &webhook.name);
        }
        activity.record().await;

        Ok(())
    }
}
