use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization::{t, t_with};
use crate::models::User;
use crate::services::site_settings::SiteSettings;
use crate::services::stripe::{self, StripeError, WebhookEndpoint};
use crate::services::{public_url_guard, settings};

const SETTINGS: [&str; 4] = [
    "stripe_publishable_key",
    "stripe_secret_key",
    "stripe_webhook_secret",
    "stripe_webhook_endpoint_id",
];

fn saved(settings: &SiteSettings, key: &str) -> String {
    settings.string(key).trim().to_owned()
}

pub fn props(settings: &SiteSettings) -> Value {
    let publishable = saved(settings, "stripe_publishable_key");

    json!({
        "connected": !publishable.is_empty(),
        "live": stripe::is_live_key(&publishable),
        "publishable_key": publishable,
        "hint": stripe::secret_hint(&saved(settings, "stripe_secret_key")),
        "webhook_automatic": !saved(settings, "stripe_webhook_endpoint_id").is_empty(),
        "webhook_url": stripe::webhook_url(),
    })
}

#[laravel::input]
#[validate(anyone)]
pub struct StripeForm {
    stripe_publishable_key: Option<String>,
    stripe_secret_key: Option<String>,
    stripe_webhook_secret: Option<String>,
}

fn typed(value: Option<&String>) -> String {
    value.map(|text| text.trim().to_owned()).unwrap_or_default()
}

fn has_prefix(key: &str, kinds: &[&str]) -> bool {
    kinds.iter().any(|kind| {
        key.strip_prefix(kind)
            .and_then(|rest| rest.strip_prefix('_'))
            .is_some_and(|rest| rest.starts_with("test_") || rest.starts_with("live_"))
    })
}

async fn validate(form: &StripeForm) -> Result<(String, String, String), InvalidInput> {
    let mut errors = InvalidInput::new();
    let publishable = typed(form.stripe_publishable_key.as_ref());
    let secret = typed(form.stripe_secret_key.as_ref());
    let webhook_secret = typed(form.stripe_webhook_secret.as_ref());
    let too_long = t("The key is too long.").await;

    if publishable.is_empty() {
        errors.add("stripe_publishable_key", t("Enter your Stripe publishable key.").await);
    } else if publishable.chars().count() > 255 {
        errors.add("stripe_publishable_key", too_long.clone());
    } else if !has_prefix(&publishable, &["pk"]) {
        errors.add(
            "stripe_publishable_key",
            t("The publishable key starts with pk_test_ or pk_live_.").await,
        );
    }
    if secret.chars().count() > 255 {
        errors.add("stripe_secret_key", too_long.clone());
    } else if !secret.is_empty() && !has_prefix(&secret, &["sk", "rk"]) {
        errors.add(
            "stripe_secret_key",
            t("The secret key starts with sk_ or rk_, followed by test_ or live_.").await,
        );
    }
    if webhook_secret.chars().count() > 255 {
        errors.add("stripe_webhook_secret", too_long);
    } else if !webhook_secret.is_empty() && !webhook_secret.starts_with("whsec_") {
        errors.add(
            "stripe_webhook_secret",
            t("The signing secret starts with whsec_.").await,
        );
    }

    if errors.is_empty() {
        Ok((publishable, secret, webhook_secret))
    } else {
        Err(errors)
    }
}

fn invalid_secret(message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("stripe_secret_key", message);

    errors.into()
}

async fn stripe_said(error: &StripeError) -> laravel::Error {
    let reason: String = error.message.chars().take(200).collect();

    invalid_secret(t_with("Stripe said: :reason", &[("reason", &reason)]).await)
}

async fn webhook(
    settings: &SiteSettings,
    secret_key: &str,
    typed_secret: String,
) -> Result<WebhookEndpoint, StripeError> {
    let url = stripe::webhook_url();
    if public_url_guard::assert_public(&url).await.is_err() {
        return Ok(WebhookEndpoint {
            id: String::new(),
            secret: if typed_secret.is_empty() {
                saved(settings, "stripe_webhook_secret")
            } else {
                typed_secret
            },
        });
    }
    let previous_secret = saved(settings, "stripe_secret_key");
    let previous_endpoint = saved(settings, "stripe_webhook_endpoint_id");
    if !previous_secret.is_empty() && !previous_endpoint.is_empty() {
        stripe::delete_webhook_endpoint(&previous_secret, &previous_endpoint).await?;
    }

    stripe::create_webhook_endpoint(secret_key, &url).await
}

pub async fn connect(auth: Auth<User>, form: ValidRequest<StripeForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let settings = SiteSettings::current().await?;
    let (publishable, typed_secret, typed_webhook_secret) = validate(&form).await?;
    let secret = if typed_secret.is_empty() {
        saved(&settings, "stripe_secret_key")
    } else {
        typed_secret
    };
    if secret.is_empty() {
        return Err(invalid_secret(t("Enter your Stripe secret key.").await));
    }
    if stripe::is_live_key(&publishable) != stripe::is_live_key(&secret) {
        return Err(invalid_secret(
            t("Both keys must be test keys, or both live keys.").await,
        ));
    }
    let account = match stripe::account_name(&secret).await {
        Ok(account) => account,
        Err(error) => return Err(stripe_said(&error).await),
    };
    let endpoint = match webhook(&settings, &secret, typed_webhook_secret).await {
        Ok(endpoint) => endpoint,
        Err(error) => return Err(stripe_said(&error).await),
    };

    settings::update([
        ("stripe_publishable_key".to_owned(), json!(publishable)),
        ("stripe_secret_key".to_owned(), json!(secret)),
        ("stripe_webhook_secret".to_owned(), json!(endpoint.secret)),
        ("stripe_webhook_endpoint_id".to_owned(), json!(endpoint.id)),
    ])
    .await?;

    Ok(Redirect::back().with(
        "toast",
        toast(
            t_with("Stripe connected to :account.", &[("account", &account)]).await,
            "success",
            None,
        ),
    ))
}

pub async fn disconnect(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let settings = SiteSettings::current().await?;
    let secret = saved(&settings, "stripe_secret_key");
    let endpoint = saved(&settings, "stripe_webhook_endpoint_id");
    let removed =
        secret.is_empty() || endpoint.is_empty() || stripe::delete_webhook_endpoint(&secret, &endpoint).await.is_ok();

    settings::update(SETTINGS.iter().map(|key| ((*key).to_owned(), json!("")))).await?;

    let message = if removed {
        toast(t("Disconnected.").await, "success", None)
    } else {
        toast(
            t("Disconnected, but the webhook could not be removed from Stripe. Delete it in your Stripe dashboard.")
                .await,
            "warning",
            None,
        )
    };

    Ok(Redirect::back().with("toast", message))
}
