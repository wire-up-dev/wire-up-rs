use laravel::model::{create, update};
use laravel::queue;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::http::handlers::content_list::{slugs, titles};
use crate::jobs::DeliverWebhook;
use crate::localization::{self, t};
use crate::models::{Page, Submission, Webhook, WebhookDelivery};
use crate::services::site_settings::SiteSettings;
use crate::services::submissions::inbox_url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookEvent {
    SubmissionCreated,
    NewsletterSubscribed,
    OrderPaid,
    OrderFulfilled,
    OrderRefunded,
    OrderCancelled,
    BookingConfirmed,
    BookingRescheduled,
    BookingCancelled,
    Ping,
}

impl WebhookEvent {
    pub const SUBSCRIBABLE: [Self; 9] = [
        Self::SubmissionCreated,
        Self::NewsletterSubscribed,
        Self::OrderPaid,
        Self::OrderFulfilled,
        Self::OrderRefunded,
        Self::OrderCancelled,
        Self::BookingConfirmed,
        Self::BookingRescheduled,
        Self::BookingCancelled,
    ];

    pub const fn value(self) -> &'static str {
        match self {
            Self::SubmissionCreated => "submission.created",
            Self::NewsletterSubscribed => "newsletter.subscribed",
            Self::OrderPaid => "order.paid",
            Self::OrderFulfilled => "order.fulfilled",
            Self::OrderRefunded => "order.refunded",
            Self::OrderCancelled => "order.cancelled",
            Self::BookingConfirmed => "booking.confirmed",
            Self::BookingRescheduled => "booking.rescheduled",
            Self::BookingCancelled => "booking.cancelled",
            Self::Ping => "ping",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::SubmissionCreated => "Form submitted",
            Self::NewsletterSubscribed => "Newsletter sign-up",
            Self::OrderPaid => "Order paid",
            Self::OrderFulfilled => "Order fulfilled",
            Self::OrderRefunded => "Order refunded",
            Self::OrderCancelled => "Order cancelled",
            Self::BookingConfirmed => "Booking confirmed",
            Self::BookingRescheduled => "Booking moved",
            Self::BookingCancelled => "Booking cancelled",
            Self::Ping => "Test",
        }
    }

    pub fn from_value(value: &str) -> Option<Self> {
        Self::SUBSCRIBABLE
            .into_iter()
            .chain([Self::Ping])
            .find(|event| event.value() == value)
    }
}

pub async fn label_of(value: &str) -> String {
    match WebhookEvent::from_value(value) {
        Some(event) => t(event.label()).await,
        None => value.to_owned(),
    }
}

pub fn generate_secret() -> String {
    format!("whsec_{}", laravel::str::random(40))
}

pub fn sign(secret: &str, message: &str) -> String {
    const BLOCK: usize = 64;
    let mut key = if secret.len() > BLOCK {
        Sha256::digest(secret.as_bytes()).to_vec()
    } else {
        secret.as_bytes().to_vec()
    };
    key.resize(BLOCK, 0);

    let mut inner = Sha256::new();
    inner.update(key.iter().map(|byte| byte ^ 0x36).collect::<Vec<u8>>());
    inner.update(message.as_bytes());
    let mut outer = Sha256::new();
    outer.update(key.iter().map(|byte| byte ^ 0x5c).collect::<Vec<u8>>());
    outer.update(inner.finalize());

    hex::encode(outer.finalize())
}

pub fn encrypted_secret(secret: &str) -> laravel::Result<String> {
    laravel::crypt::encrypt_string(secret)
}

pub async fn dispatch(event: WebhookEvent, data: Value) -> laravel::Result<()> {
    for webhook in Webhook::query().filter(Webhook::active.eq(true)).get().await? {
        if webhook.subscribes_to(event) {
            queue_delivery(&webhook, event, data.clone()).await?;
        }
    }

    Ok(())
}

pub async fn queue_delivery(webhook: &Webhook, event: WebhookEvent, data: Value) -> laravel::Result<WebhookDelivery> {
    let delivery = record(webhook, event, data).await?;
    queue::dispatch(DeliverWebhook {
        delivery_id: delivery.id,
    })
    .await?;

    Ok(delivery)
}

pub async fn test(webhook: &Webhook) -> laravel::Result<WebhookDelivery> {
    let brand = SiteSettings::current().await?.brand_name();
    let message = t("A test from :site. Your webhook is working.")
        .await
        .replace(":site", &brand);
    let delivery = record(webhook, WebhookEvent::Ping, json!({ "message": message })).await?;
    if let Err(error) = DeliverWebhook::dispatch_sync(DeliverWebhook {
        delivery_id: delivery.id,
    })
    .await
    {
        tracing::info!(%error, "webhook test did not go through");
    }

    WebhookDelivery::find(delivery.id)
        .await?
        .ok_or_else(|| laravel::abort(404))
}

pub async fn redeliver(delivery: &WebhookDelivery) -> laravel::Result<()> {
    update!(WebhookDelivery::query().filter(WebhookDelivery::id.eq(delivery.id)) {
        status_code: None,
        response_excerpt: None,
        error: None,
        attempts: 0,
        delivered_at: None,
    })
    .await?;
    queue::dispatch(DeliverWebhook {
        delivery_id: delivery.id,
    })
    .await?;

    Ok(())
}

fn atom(timestamp: laravel::time::Timestamp) -> String {
    timestamp.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

fn site_url() -> String {
    laravel::config().app.url.trim_end_matches('/').to_owned()
}

async fn page_data(page_id: i64, locale: &str) -> laravel::Result<Option<Value>> {
    if Page::find(page_id).await?.is_none() {
        return Ok(None);
    }
    let title = titles::<Page>(&[page_id]).await?.remove(&page_id).unwrap_or_default();
    let home = SiteSettings::current().await?.home_page_id().await?;
    let slug = slugs::<Page>(&[page_id]).await?.remove(&page_id).unwrap_or_default();
    let url = if home == Some(page_id) {
        Some(format!(
            "{}{}",
            site_url(),
            localization::localized_url("/", locale).await
        ))
    } else if slug.is_empty() {
        None
    } else {
        Some(format!(
            "{}{}",
            site_url(),
            localization::localized_url(&format!("/{slug}"), locale).await
        ))
    };

    Ok(Some(json!({ "id": page_id, "title": title, "url": url })))
}

pub async fn submission_data(submission: &Submission) -> laravel::Result<Value> {
    let fields: Vec<Value> = submission
        .ordered_metadata()
        .into_iter()
        .filter_map(|(_, field)| {
            let label = field.get("label")?;
            Some(json!({ "label": label, "value": field.get("value").cloned().unwrap_or(Value::Null) }))
        })
        .collect();
    let locale = submission.locale.clone().unwrap_or_else(localization::default_locale);
    let page = match submission.page_id {
        Some(page_id) => page_data(page_id, &locale).await?,
        None => None,
    };

    Ok(json!({
        "id": submission.id,
        "type": submission.r#type,
        "form": submission.form_name,
        "name": submission.name,
        "email": submission.email,
        "phone": submission.phone,
        "subject": submission.subject,
        "message": submission.message,
        "fields": fields,
        "page": page,
        "locale": submission.locale,
        "country": submission.country,
        "created_at": atom(submission.created_at),
        "admin_url": inbox_url(submission),
    }))
}

async fn record(webhook: &Webhook, event: WebhookEvent, data: Value) -> laravel::Result<WebhookDelivery> {
    let uuid = laravel::str::uuid().to_string();
    let delivery = create!(WebhookDelivery {
        uuid: uuid.clone(),
        webhook_id: webhook.id,
        event: event.value(),
        attempts: 0,
        payload: json!({
            "id": uuid,
            "event": event.value(),
            "created_at": laravel::now().strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
            "site": site_url(),
            "data": data,
        }),
    })
    .await?;

    let kept: Vec<i64> = WebhookDelivery::query()
        .filter(WebhookDelivery::webhook_id.eq(webhook.id))
        .order_by(WebhookDelivery::id.desc())
        .limit(Webhook::DELIVERIES_KEPT)
        .get()
        .await?
        .into_iter()
        .map(|delivery| delivery.id)
        .collect();
    WebhookDelivery::query()
        .filter(WebhookDelivery::webhook_id.eq(webhook.id) & WebhookDelivery::id.is_not_in(kept))
        .delete()
        .await?;

    Ok(delivery)
}
