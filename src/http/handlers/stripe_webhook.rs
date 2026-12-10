use laravel::prelude::*;
use serde_json::Value;

use crate::services::site_settings::SiteSettings;
use crate::services::stripe;

pub async fn handle(request: Request) -> laravel::Result<Response> {
    let secret = stripe::keys(&SiteSettings::current().await?).webhook_secret;
    if secret.is_empty() {
        return Err(laravel::abort(403));
    }
    let payload = request.content().map(|bytes| bytes.to_vec()).unwrap_or_default();
    let signature = request.header("stripe-signature").unwrap_or_default();
    if !stripe::verify_signature(&payload, signature, &secret, laravel::now().timestamp().as_second()) {
        return Err(laravel::abort(403));
    }
    let event: Value = serde_json::from_slice(&payload).unwrap_or(Value::Null);
    stripe::handle_event(&event).await?;

    Ok("Webhook Handled".into_response())
}
