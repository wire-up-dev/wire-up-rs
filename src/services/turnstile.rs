use laravel::http::client;
use laravel::time::ToSpan;
use serde_json::Value;

use crate::services::site_settings::SiteSettings;

pub const VERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
pub const TOKEN_FIELD: &str = "cf-turnstile-response";

pub fn site_key(settings: &SiteSettings) -> String {
    settings.string("turnstile_site_key").trim().to_owned()
}

pub fn enabled(settings: &SiteSettings) -> bool {
    !site_key(settings).is_empty() && !settings.string("turnstile_secret_key").trim().is_empty()
}

pub async fn verify(settings: &SiteSettings, token: &str, ip: &str) -> bool {
    if !enabled(settings) {
        return true;
    }
    if token.is_empty() {
        return false;
    }

    let secret = settings.string("turnstile_secret_key").trim().to_owned();
    let response = client::post(VERIFY_URL)
        .form([("secret", secret.as_str()), ("response", token), ("remoteip", ip)])
        .timeout(8.seconds())
        .send()
        .await;

    match response {
        Ok(response) if response.status().is_server_error() => {
            tracing::warn!(
                status = response.status().as_u16(),
                "Cloudflare Turnstile answered with a server error, so the form was let through."
            );
            true
        }
        Ok(response) => response
            .json::<Value>()
            .is_ok_and(|body| body.get("success") == Some(&Value::Bool(true))),
        Err(error) => {
            tracing::warn!(%error, "Cloudflare Turnstile could not be reached, so the form was let through.");
            true
        }
    }
}
