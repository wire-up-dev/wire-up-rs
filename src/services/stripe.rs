use std::fmt;

use laravel::http::client::{self, PendingRequest};
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::localization;
use crate::models::Order;
use crate::services::image_service;
use crate::services::orders;
use crate::services::site_settings::SiteSettings;
use crate::services::subscriptions;

pub const API: &str = "https://api.stripe.com";
pub const API_VERSION: &str = "2026-08-26.dahlia";
pub const WEBHOOK_PATH: &str = "/stripe/webhook";
pub const SIGNATURE_TOLERANCE_SECONDS: i64 = 300;

pub const PAGE_LANGUAGES: [&str; 40] = [
    "bg", "cs", "da", "de", "el", "en", "en-GB", "es", "es-419", "et", "fi", "fil", "fr", "fr-CA", "hr", "hu", "id",
    "it", "ja", "ko", "lt", "lv", "ms", "mt", "nb", "nl", "pl", "pt", "pt-BR", "ro", "ru", "sk", "sl", "sv", "th",
    "tr", "vi", "zh", "zh-HK", "zh-TW",
];

pub const WEBHOOK_EVENTS: [&str; 12] = [
    "checkout.session.completed",
    "checkout.session.async_payment_succeeded",
    "checkout.session.async_payment_failed",
    "checkout.session.expired",
    "charge.refunded",
    "customer.subscription.created",
    "customer.subscription.updated",
    "customer.subscription.deleted",
    "customer.updated",
    "customer.deleted",
    "invoice.payment_action_required",
    "invoice.payment_succeeded",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripeError {
    pub message: String,
    pub status: Option<u16>,
}

impl fmt::Display for StripeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for StripeError {}

pub struct Keys {
    pub publishable: String,
    pub secret: String,
    pub webhook_secret: String,
}

pub fn keys(settings: &SiteSettings) -> Keys {
    Keys {
        publishable: settings.string("stripe_publishable_key").trim().to_owned(),
        secret: settings.string("stripe_secret_key").trim().to_owned(),
        webhook_secret: settings.string("stripe_webhook_secret").trim().to_owned(),
    }
}

pub fn configured(settings: &SiteSettings) -> bool {
    let keys = keys(settings);

    !keys.publishable.is_empty() && !keys.secret.is_empty() && !keys.webhook_secret.is_empty()
}

pub fn is_live_key(key: &str) -> bool {
    key.contains("_live_")
}

pub fn page_language() -> String {
    let locale = localization::current_locale();
    if locale == "no" {
        return "nb".to_owned();
    }

    if PAGE_LANGUAGES.contains(&locale.as_str()) {
        locale
    } else {
        "auto".to_owned()
    }
}

pub fn webhook_url() -> String {
    format!("{}{WEBHOOK_PATH}", laravel::config().app.url.trim_end_matches('/'))
}

pub fn secret_hint(saved: &str) -> String {
    if saved.is_empty() {
        return String::new();
    }
    let mut parts = saved.splitn(3, '_');
    let kind = parts.next().unwrap_or_default();
    let mode = parts.next().unwrap_or_default();
    let tail: String = saved
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    format!("{kind}_{mode}_…{tail}")
}

pub fn form_pairs(params: &Value) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    flatten("", params, &mut pairs);

    pairs
}

fn flatten(prefix: &str, value: &Value, pairs: &mut Vec<(String, String)>) {
    let key = |name: &str| {
        if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}[{name}]")
        }
    };
    match value {
        Value::Object(map) => {
            for (name, nested) in map {
                flatten(&key(name), nested, pairs);
            }
        }
        Value::Array(items) => {
            for (index, nested) in items.iter().enumerate() {
                flatten(&key(&index.to_string()), nested, pairs);
            }
        }
        Value::Null => {}
        Value::Bool(flag) => pairs.push((prefix.to_owned(), flag.to_string())),
        Value::Number(number) => pairs.push((prefix.to_owned(), number.to_string())),
        Value::String(text) => pairs.push((prefix.to_owned(), text.clone())),
    }
}

fn request(secret_key: &str, method: &str, path: &str, params: &Value) -> PendingRequest {
    let url = format!("{API}{path}");
    let pairs = form_pairs(params);
    let request = match method {
        "GET" => client::get(url).query(pairs),
        "DELETE" => client::delete(url),
        _ => client::post(url).form(pairs),
    };

    request
        .token(secret_key)
        .header("stripe-version", API_VERSION)
        .header("accept", "application/json")
        .user_agent("Wire Up")
        .timeout(30.seconds())
}

pub async fn call(secret_key: &str, method: &str, path: &str, params: &Value) -> Result<Value, StripeError> {
    send(request(secret_key, method, path, params)).await
}

async fn send(request: PendingRequest) -> Result<Value, StripeError> {
    let response = request.send().await.map_err(|error| StripeError {
        message: error.to_string(),
        status: None,
    })?;
    let body: Value = response.json().unwrap_or(Value::Null);

    if response.successful() {
        return Ok(body);
    }
    let status = response.status().as_u16();
    let message = body["error"]["message"]
        .as_str()
        .map_or_else(|| format!("Stripe answered with status {status}."), str::to_owned);

    Err(StripeError {
        message,
        status: Some(status),
    })
}

fn text(value: &Value) -> Option<String> {
    value.as_str().filter(|text| !text.is_empty()).map(str::to_owned)
}

pub async fn account_name(secret_key: &str) -> Result<String, StripeError> {
    let account = call(secret_key, "GET", "/v1/account", &json!({})).await?;

    Ok(text(&account["business_profile"]["name"])
        .or_else(|| text(&account["settings"]["dashboard"]["display_name"]))
        .or_else(|| text(&account["email"]))
        .unwrap_or_else(|| account["id"].as_str().unwrap_or_default().to_owned()))
}

pub struct WebhookEndpoint {
    pub id: String,
    pub secret: String,
}

pub async fn create_webhook_endpoint(secret_key: &str, url: &str) -> Result<WebhookEndpoint, StripeError> {
    let existing = call(secret_key, "GET", "/v1/webhook_endpoints", &json!({ "limit": 100 })).await?;
    for endpoint in existing["data"].as_array().into_iter().flatten() {
        if endpoint["url"] == url
            && let Some(id) = endpoint["id"].as_str()
        {
            call(secret_key, "DELETE", &format!("/v1/webhook_endpoints/{id}"), &json!({})).await?;
        }
    }
    let endpoint = call(
        secret_key,
        "POST",
        "/v1/webhook_endpoints",
        &json!({ "url": url, "enabled_events": WEBHOOK_EVENTS, "api_version": API_VERSION }),
    )
    .await?;

    Ok(WebhookEndpoint {
        id: endpoint["id"].as_str().unwrap_or_default().to_owned(),
        secret: endpoint["secret"].as_str().unwrap_or_default().to_owned(),
    })
}

pub async fn delete_webhook_endpoint(secret_key: &str, endpoint_id: &str) -> Result<(), StripeError> {
    match call(
        secret_key,
        "DELETE",
        &format!("/v1/webhook_endpoints/{endpoint_id}"),
        &json!({}),
    )
    .await
    {
        Err(StripeError {
            status: Some(400 | 404),
            ..
        })
        | Ok(_) => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn verify_signature(payload: &[u8], header: &str, secret: &str, now: i64) -> bool {
    let Ok(payload) = std::str::from_utf8(payload) else {
        return false;
    };
    let mut timestamp = None;
    let mut signatures = Vec::new();
    for item in header.split(',') {
        match item.trim().split_once('=') {
            Some(("t", value)) => timestamp = value.parse::<i64>().ok(),
            Some(("v1", value)) => signatures.push(value),
            _ => {}
        }
    }
    let Some(timestamp) = timestamp else {
        return false;
    };
    if signatures.is_empty() || (now - timestamp).abs() > SIGNATURE_TOLERANCE_SECONDS {
        return false;
    }
    let expected = image_service::signature(secret.as_bytes(), &format!("{timestamp}.{payload}"));

    signatures
        .iter()
        .any(|signature| image_service::constant_time_eq(&expected, signature))
}

pub async fn secret_key() -> laravel::Result<String> {
    Ok(keys(&SiteSettings::current().await?).secret)
}

pub async fn create_checkout_session(params: &Value) -> laravel::Result<Value> {
    Ok(call(&secret_key().await?, "POST", "/v1/checkout/sessions", params).await?)
}

pub async fn retrieve_checkout_session(session_id: &str) -> laravel::Result<Value> {
    Ok(call(
        &secret_key().await?,
        "GET",
        &format!("/v1/checkout/sessions/{session_id}"),
        &json!({ "expand": ["shipping_cost.shipping_rate"] }),
    )
    .await?)
}

pub async fn expire_checkout_session(session_id: &str) -> laravel::Result<Value> {
    Ok(call(
        &secret_key().await?,
        "POST",
        &format!("/v1/checkout/sessions/{session_id}/expire"),
        &json!({}),
    )
    .await?)
}

pub async fn refund(payment_intent: &str, amount: i64, already_refunded: i64) -> laravel::Result<Value> {
    let params = json!({ "payment_intent": payment_intent, "amount": amount });
    let request = request(&secret_key().await?, "POST", "/v1/refunds", &params).header(
        "idempotency-key",
        format!("wireup-refund-{payment_intent}-{already_refunded}-{amount}"),
    );

    Ok(send(request).await?)
}

pub fn is_stripe_error(error: &laravel::Error) -> bool {
    error.is::<StripeError>()
}

pub async fn handle_event(event: &Value) -> laravel::Result<()> {
    let object = &event["data"]["object"];
    let session_id = object["id"].as_str().unwrap_or_default();

    match event["type"].as_str().unwrap_or_default() {
        "checkout.session.completed" | "checkout.session.async_payment_succeeded" if !session_id.is_empty() => {
            orders::fulfil(session_id).await?;
        }
        "checkout.session.expired" | "checkout.session.async_payment_failed" if !session_id.is_empty() => {
            if let Some(order) = Order::query()
                .filter(Order::stripe_session_id.eq(session_id.to_owned()))
                .first()
                .await?
            {
                orders::release(&order).await?;
            }
        }
        "charge.refunded" => {
            if let Some(payment_intent) = object["payment_intent"].as_str() {
                orders::record_refund(
                    payment_intent,
                    object["amount_refunded"].as_i64().unwrap_or_default(),
                    object["refunded"].as_bool().unwrap_or_default(),
                )
                .await?;
            }
        }
        "customer.subscription.created" => subscriptions::record_created(object).await?,
        "customer.subscription.updated" => subscriptions::record_updated(object).await?,
        "customer.subscription.deleted" => subscriptions::record_deleted(object).await?,
        "customer.deleted" => subscriptions::customer_deleted(object).await?,
        _ => {}
    }

    Ok(())
}
