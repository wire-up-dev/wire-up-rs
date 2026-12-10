use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::ToSpan;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization::{t, t_with};
use crate::models::User;
use crate::services::google_analytics::{self, Analytics};
use crate::services::site_settings::SiteSettings;
use crate::services::{newsletter, public_url_guard, settings, turnstile};

const TEST_LIMIT: Limit = Limit::per_minute(5);
const SLACK_PREFIX: &str = "https://hooks.slack.com/";
const SLACK_PLACEHOLDER: &str = "https://hooks.slack.com/services/…";
const CODE_LIMIT: usize = 50_000;

pub struct Card {
    pub key: &'static str,
    pub disconnects: &'static [&'static str],
}

pub const CARDS: [Card; 6] = [
    Card {
        key: "pexels",
        disconnects: &["pexels_api_key"],
    },
    Card {
        key: "google-analytics",
        disconnects: &[
            "google_analytics_id",
            "google_analytics_property_id",
            "google_analytics_credentials",
        ],
    },
    Card {
        key: "google-maps",
        disconnects: &["google_maps_api_key"],
    },
    Card {
        key: "slack",
        disconnects: &["slack_webhook_url"],
    },
    Card {
        key: "turnstile",
        disconnects: &["turnstile_site_key", "turnstile_secret_key"],
    },
    Card {
        key: "newsletter",
        disconnects: &["newsletter_provider", "newsletter_api_key", "newsletter_list_id"],
    },
];

pub fn last_four(saved: &str) -> String {
    if saved.is_empty() {
        return String::new();
    }
    let characters: Vec<char> = saved.chars().collect();

    format!(
        "…{}",
        characters[characters.len().saturating_sub(4)..]
            .iter()
            .collect::<String>()
    )
}

fn saved(settings: &SiteSettings, key: &str) -> String {
    settings.string(key).trim().to_owned()
}

fn typed(value: Option<&String>) -> String {
    value.map(|text| text.trim().to_owned()).unwrap_or_default()
}

fn analytics_hint(saved: &str) -> String {
    if saved.is_empty() {
        return String::new();
    }

    google_analytics::credentials(saved).map_or_else(|| "…".to_owned(), |credentials| credentials.client_email)
}

fn slack_hint(saved: &str) -> String {
    if saved.is_empty() {
        return String::new();
    }
    let tail: String = saved
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    format!("{}{tail}", SLACK_PLACEHOLDER)
}

pub fn is_slack_url(url: &str) -> bool {
    url.starts_with(SLACK_PREFIX)
        && url.len() > SLACK_PREFIX.len()
        && !url.chars().any(char::is_whitespace)
        && laravel::http::client::reqwest::Url::parse(url).is_ok()
}

fn is_cloudflare_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

fn is_mailchimp_key(key: &str) -> bool {
    let Some((secret, center)) = key.split_once('-') else {
        return false;
    };
    let letters = center.chars().take_while(char::is_ascii_lowercase).count();
    let digits = &center[letters..];

    secret.len() == 32
        && secret
            .chars()
            .all(|character| matches!(character, '0'..='9' | 'a'..='f'))
        && (2..=4).contains(&letters)
        && (1..=3).contains(&digits.len())
        && digits.chars().all(|character| character.is_ascii_digit())
}

pub async fn props(settings: &SiteSettings) -> Value {
    let provider_saved = saved(settings, "newsletter_provider");
    let provider = if newsletter::provider_name(&provider_saved).is_some() {
        provider_saved.clone()
    } else {
        "mailchimp".to_owned()
    };
    let newsletter_connected = newsletter::provider(settings).is_some();

    json!({
        "stripe": crate::http::handlers::stripe_integration::props(settings),
        "pexels": {
            "connected": !saved(settings, "pexels_api_key").is_empty(),
            "hint": last_four(&saved(settings, "pexels_api_key")),
        },
        "google_analytics": {
            "connected": !saved(settings, "google_analytics_id").is_empty(),
            "measurement_id": saved(settings, "google_analytics_id"),
            "property_id": saved(settings, "google_analytics_property_id"),
            "hint": analytics_hint(&saved(settings, "google_analytics_credentials")),
        },
        "google_maps": {
            "connected": !saved(settings, "google_maps_api_key").is_empty(),
            "hint": last_four(&saved(settings, "google_maps_api_key")),
        },
        "slack": {
            "connected": !saved(settings, "slack_webhook_url").is_empty(),
            "hint": slack_hint(&saved(settings, "slack_webhook_url")),
        },
        "turnstile": {
            "connected": !saved(settings, "turnstile_secret_key").is_empty(),
            "hint": last_four(&saved(settings, "turnstile_secret_key")),
            "site_key": saved(settings, "turnstile_site_key"),
        },
        "newsletter": {
            "connected": newsletter_connected,
            "provider_name": newsletter::provider(settings).and_then(newsletter::provider_name),
            "saved_provider": if newsletter_connected { Some(provider_saved) } else { None },
            "hint": last_four(&saved(settings, "newsletter_api_key")),
            "providers": newsletter::PROVIDERS.iter().map(|(value, label)| json!({ "value": value, "label": label })).collect::<Vec<_>>(),
            "double_opt_in_providers": newsletter::DOUBLE_OPT_IN_PROVIDERS,
            "form": {
                "provider": provider,
                "list_id": saved(settings, "newsletter_list_id"),
                "double_opt_in": settings.flag("newsletter_double_opt_in", true),
            },
        },
        "custom_code": {
            "head_scripts": settings.head_scripts(),
            "body_scripts": settings.body_scripts(),
        },
    })
}

async fn connected(message: String) -> laravel::Result<Redirect> {
    Ok(Redirect::back().with("toast", toast(message, "success", None)))
}

pub async fn allows_another_test(user: &User) -> laravel::Result<Option<Redirect>> {
    let key = format!("integration-test:{}", user.id);

    if rate_limit::check(&key, TEST_LIMIT).await?.is_err() {
        return Ok(Some(Redirect::back().with(
            "toast",
            toast(
                t("That’s a lot of tests. Please wait a moment and try again.").await,
                "warning",
                None,
            ),
        )));
    }
    rate_limit::hit(&key, TEST_LIMIT).await?;

    Ok(None)
}

pub fn report(result: Result<String, String>) -> Redirect {
    let (text, variant) = match result {
        Ok(text) => (text, "success"),
        Err(text) => (text, "danger"),
    };

    Redirect::back().with("toast", toast(text, variant, None))
}

#[laravel::input]
#[validate(anyone)]
pub struct SecretKeyForm {
    key: Option<String>,
}

async fn secret_key(
    form: &SecretKeyForm,
    settings: &SiteSettings,
    setting: &str,
    missing: &str,
) -> laravel::Result<String> {
    let key = typed(form.key.as_ref());
    if key.chars().count() > 255 {
        return Err(invalid_one("key", t("The key is too long.").await));
    }
    let key = if key.is_empty() { saved(settings, setting) } else { key };
    if key.is_empty() {
        return Err(invalid_one("key", t(missing).await));
    }

    Ok(key)
}

fn invalid_one(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);

    errors.into()
}

pub async fn connect_pexels(auth: Auth<User>, form: ValidRequest<SecretKeyForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let settings = SiteSettings::current().await?;
    let key = secret_key(&form, &settings, "pexels_api_key", "Enter your Pexels API key.").await?;
    settings::update([("pexels_api_key".to_owned(), json!(key))]).await?;

    connected(t("Pexels connected.").await).await
}

pub async fn connect_google_maps(auth: Auth<User>, form: ValidRequest<SecretKeyForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let settings = SiteSettings::current().await?;
    let key = secret_key(
        &form,
        &settings,
        "google_maps_api_key",
        "Enter your Google Maps API key.",
    )
    .await?;
    settings::update([("google_maps_api_key".to_owned(), json!(key))]).await?;

    connected(t("Google Maps connected.").await).await
}

#[laravel::input]
#[validate(anyone)]
pub struct SlackForm {
    slack_webhook_url: Option<String>,
}

async fn slack_url(form: &SlackForm, settings: &SiteSettings) -> laravel::Result<String> {
    let url = typed(form.slack_webhook_url.as_ref());
    if url.is_empty() {
        let kept = saved(settings, "slack_webhook_url");
        if kept.is_empty() {
            return Err(invalid_one(
                "slack_webhook_url",
                t("Enter your Slack webhook URL.").await,
            ));
        }
        return Ok(kept);
    }
    if url.chars().count() > 500 || !is_slack_url(&url) {
        return Err(invalid_one(
            "slack_webhook_url",
            t("Enter a valid Slack incoming webhook URL, like https://hooks.slack.com/services/…").await,
        ));
    }

    Ok(url)
}

pub async fn connect_slack(auth: Auth<User>, form: ValidRequest<SlackForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let url = slack_url(&form, &SiteSettings::current().await?).await?;
    settings::update([("slack_webhook_url".to_owned(), json!(url))]).await?;

    connected(t("Slack connected.").await).await
}

pub async fn test_slack(auth: Auth<User>, form: ValidRequest<SlackForm>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;
    let settings = SiteSettings::current().await?;
    let url = slack_url(&form, &settings).await?;
    if let Some(redirect) = allows_another_test(&user).await? {
        return Ok(redirect);
    }

    Ok(report(slack_test(&url, &settings.brand_name()).await))
}

pub async fn slack_test(url: &str, brand: &str) -> Result<String, String> {
    let text = t_with(
        "Test message from :site. Your Slack notifications are working.",
        &[("site", brand)],
    )
    .await;
    let request = match public_url_guard::pinned_post(url).await {
        Ok(request) => request,
        Err(error) => {
            return Err(t_with("Could not reach Slack: :reason", &[("reason", &error.to_string())]).await);
        }
    };
    let response = match request.json(json!({ "text": text })).timeout(10.seconds()).send().await {
        Ok(response) => response,
        Err(error) => {
            let reason: String = error.to_string().chars().take(200).collect();
            return Err(t_with("Could not reach Slack: :reason", &[("reason", &reason)]).await);
        }
    };

    if response.successful() {
        Ok(t("Test message posted to Slack.").await)
    } else {
        let reason: String = response.text().trim().chars().take(100).collect();
        Err(t_with("Slack rejected the webhook: :reason", &[("reason", &reason)]).await)
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct GoogleAnalyticsForm {
    google_analytics_id: Option<String>,
    google_analytics_property_id: Option<String>,
    google_analytics_credentials: Option<String>,
}

struct ValidAnalytics {
    measurement_id: String,
    property_id: String,
    credentials: String,
}

fn is_measurement_id(value: &str) -> bool {
    value.strip_prefix("G-").is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .chars()
                .all(|character| character.is_ascii_uppercase() || character.is_ascii_digit())
    })
}

async fn valid_analytics(form: &GoogleAnalyticsForm, settings: &SiteSettings) -> laravel::Result<ValidAnalytics> {
    let mut errors = InvalidInput::new();
    let measurement_id = typed(form.google_analytics_id.as_ref());
    let property_id = typed(form.google_analytics_property_id.as_ref());
    let typed_credentials = typed(form.google_analytics_credentials.as_ref());
    let saved_credentials = saved(settings, "google_analytics_credentials");

    if measurement_id.is_empty() {
        errors.add(
            "google_analytics_id",
            t("Enter your Google Analytics measurement ID.").await,
        );
    } else if measurement_id.len() > 40 || !is_measurement_id(&measurement_id) {
        errors.add(
            "google_analytics_id",
            t("Enter a valid Google Analytics measurement ID, like G-XXXXXXXXXX.").await,
        );
    }

    if property_id.is_empty() {
        if !typed_credentials.is_empty() {
            errors.add(
                "google_analytics_property_id",
                t("Add the property ID to enable analytics reports.").await,
            );
        }
    } else if property_id.len() > 20 || !property_id.chars().all(|character| character.is_ascii_digit()) {
        errors.add(
            "google_analytics_property_id",
            t("Enter the numeric GA4 property ID, like 123456789.").await,
        );
    }

    if !typed_credentials.is_empty() {
        if typed_credentials.len() > 10_000 || google_analytics::credentials(&typed_credentials).is_none() {
            errors.add(
                "google_analytics_credentials",
                t("Paste the full service account JSON key file.").await,
            );
        }
    } else if !property_id.is_empty() && saved_credentials.is_empty() {
        errors.add(
            "google_analytics_credentials",
            t("Add the service account JSON to enable analytics reports.").await,
        );
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    let credentials = match (property_id.is_empty(), typed_credentials.is_empty()) {
        (true, _) => String::new(),
        (false, true) => saved_credentials,
        (false, false) => typed_credentials,
    };

    Ok(ValidAnalytics {
        measurement_id,
        property_id,
        credentials,
    })
}

pub async fn connect_google_analytics(
    auth: Auth<User>,
    form: ValidRequest<GoogleAnalyticsForm>,
) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let valid = valid_analytics(&form, &SiteSettings::current().await?).await?;
    settings::update([
        ("google_analytics_id".to_owned(), json!(valid.measurement_id)),
        ("google_analytics_property_id".to_owned(), json!(valid.property_id)),
        ("google_analytics_credentials".to_owned(), json!(valid.credentials)),
    ])
    .await?;

    connected(t("Google Analytics connected.").await).await
}

pub async fn test_google_analytics(
    auth: Auth<User>,
    form: ValidRequest<GoogleAnalyticsForm>,
) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;
    let valid = valid_analytics(&form, &SiteSettings::current().await?).await?;
    if valid.property_id.is_empty() {
        return Err(invalid_one(
            "google_analytics_property_id",
            t("Add the property ID to enable analytics reports.").await,
        ));
    }
    if let Some(redirect) = allows_another_test(&user).await? {
        return Ok(redirect);
    }

    let today = laravel::now().date();
    let result = match Analytics::new(valid.property_id.clone(), valid.credentials)
        .totals(today, today)
        .await
    {
        Ok(_) => Ok(t_with(
            "Google Analytics answered for property :id.",
            &[("id", &valid.property_id)],
        )
        .await),
        Err(reason) => Err(t_with("Google Analytics refused the test: :reason", &[("reason", &reason)]).await),
    };

    Ok(report(result))
}

pub async fn disconnect_google_analytics(auth: Auth<User>) -> laravel::Result<Redirect> {
    disconnect(auth, "google-analytics").await
}

#[laravel::input]
#[validate(anyone)]
pub struct TurnstileForm {
    turnstile_site_key: Option<String>,
    turnstile_secret_key: Option<String>,
}

async fn turnstile_secret(form: &TurnstileForm, settings: &SiteSettings, errors: &mut InvalidInput) -> String {
    let typed_secret = typed(form.turnstile_secret_key.as_ref());
    if typed_secret.is_empty() {
        let kept = saved(settings, "turnstile_secret_key");
        if kept.is_empty() {
            errors.add("turnstile_secret_key", t("Enter the secret key.").await);
        }
        return kept;
    }
    if typed_secret.len() > 100 || !is_cloudflare_key(&typed_secret) {
        errors.add(
            "turnstile_secret_key",
            t("Paste the secret key exactly as Cloudflare shows it.").await,
        );
    }

    typed_secret
}

pub async fn connect_turnstile(auth: Auth<User>, form: ValidRequest<TurnstileForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let settings = SiteSettings::current().await?;
    let mut errors = InvalidInput::new();
    let site_key = typed(form.turnstile_site_key.as_ref());
    if site_key.is_empty() {
        errors.add("turnstile_site_key", t("Enter the site key.").await);
    } else if site_key.len() > 100 || !is_cloudflare_key(&site_key) {
        errors.add(
            "turnstile_site_key",
            t("Paste the site key exactly as Cloudflare shows it.").await,
        );
    }
    let secret = turnstile_secret(&form, &settings, &mut errors).await;
    if !errors.is_empty() {
        return Err(errors.into());
    }

    settings::update([
        ("turnstile_site_key".to_owned(), json!(site_key)),
        ("turnstile_secret_key".to_owned(), json!(secret)),
    ])
    .await?;

    connected(t("Cloudflare Turnstile connected.").await).await
}

pub async fn test_turnstile(auth: Auth<User>, form: ValidRequest<TurnstileForm>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;
    let mut errors = InvalidInput::new();
    let secret = turnstile_secret(&form, &SiteSettings::current().await?, &mut errors).await;
    if !errors.is_empty() {
        return Err(errors.into());
    }
    if let Some(redirect) = allows_another_test(&user).await? {
        return Ok(redirect);
    }

    Ok(report(turnstile_test(&secret).await))
}

pub async fn turnstile_test(secret: &str) -> Result<String, String> {
    let response = laravel::http::client::post(turnstile::VERIFY_URL)
        .form([("secret", secret), ("response", "wire-up-connection-test")])
        .timeout(10.seconds())
        .send()
        .await;
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            let reason: String = error.to_string().chars().take(200).collect();
            return Err(t_with("Could not reach Cloudflare: :reason", &[("reason", &reason)]).await);
        }
    };
    let body: Value = response.json().unwrap_or(Value::Null);
    let rejected = body
        .get("error-codes")
        .and_then(Value::as_array)
        .is_some_and(|codes| codes.iter().any(|code| code == "invalid-input-secret"));

    if rejected {
        Err(t("Cloudflare doesn’t recognise this secret key.").await)
    } else {
        Ok(t("Cloudflare accepted the secret key.").await)
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct NewsletterForm {
    newsletter_provider: Option<String>,
    newsletter_api_key: Option<String>,
    newsletter_list_id: Option<String>,
    #[serde(default)]
    newsletter_double_opt_in: Option<bool>,
}

struct ValidNewsletter {
    provider: &'static str,
    api_key: String,
    list_id: String,
    double_opt_in: bool,
}

async fn valid_newsletter(form: &NewsletterForm, settings: &SiteSettings) -> laravel::Result<ValidNewsletter> {
    let mut errors = InvalidInput::new();
    let chosen = typed(form.newsletter_provider.as_ref());
    let Some((provider, name)) = newsletter::PROVIDERS.iter().find(|(key, _)| *key == chosen).copied() else {
        return Err(invalid_one(
            "newsletter_provider",
            t("Choose a newsletter service.").await,
        ));
    };

    let keeps_saved =
        !saved(settings, "newsletter_api_key").is_empty() && saved(settings, "newsletter_provider") == provider;
    let mut api_key = typed(form.newsletter_api_key.as_ref());
    if api_key.is_empty() {
        if keeps_saved {
            api_key = saved(settings, "newsletter_api_key");
        } else {
            errors.add("newsletter_api_key", t("Enter the API key.").await);
        }
    } else if provider == "mailchimp" && !is_mailchimp_key(&api_key) {
        errors.add(
            "newsletter_api_key",
            t("Paste the whole Mailchimp API key, including the part after the dash.").await,
        );
    } else if api_key.len() > 200 || api_key.chars().any(char::is_whitespace) {
        errors.add(
            "newsletter_api_key",
            t_with(
                "Paste the API key exactly as :provider shows it.",
                &[("provider", name)],
            )
            .await,
        );
    }

    let uses_list = provider != "buttondown";
    let list_id = typed(form.newsletter_list_id.as_ref());
    if uses_list && list_id.is_empty() {
        errors.add(
            "newsletter_list_id",
            if provider == "kit" {
                t("Enter the form ID.").await
            } else {
                t("Enter the audience ID.").await
            },
        );
    } else if !list_id.is_empty()
        && (list_id.len() > 50 || !list_id.chars().all(|character| character.is_ascii_alphanumeric()))
    {
        errors.add(
            "newsletter_list_id",
            t_with("Paste the ID exactly as :provider shows it.", &[("provider", name)]).await,
        );
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(ValidNewsletter {
        provider,
        api_key,
        list_id: if uses_list { list_id } else { String::new() },
        double_opt_in: form.newsletter_double_opt_in.unwrap_or(true),
    })
}

pub async fn connect_newsletter(auth: Auth<User>, form: ValidRequest<NewsletterForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let valid = valid_newsletter(&form, &SiteSettings::current().await?).await?;
    settings::update([
        ("newsletter_provider".to_owned(), json!(valid.provider)),
        ("newsletter_api_key".to_owned(), json!(valid.api_key)),
        ("newsletter_list_id".to_owned(), json!(valid.list_id)),
        ("newsletter_double_opt_in".to_owned(), json!(valid.double_opt_in)),
    ])
    .await?;

    let name = newsletter::provider_name(valid.provider).unwrap_or_default();
    connected(t_with(":service connected.", &[("service", name)]).await).await
}

pub async fn test_newsletter(auth: Auth<User>, form: ValidRequest<NewsletterForm>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;
    let valid = valid_newsletter(&form, &SiteSettings::current().await?).await?;
    if let Some(redirect) = allows_another_test(&user).await? {
        return Ok(redirect);
    }

    Ok(report(
        newsletter_test(valid.provider, &valid.api_key, &valid.list_id).await,
    ))
}

pub async fn newsletter_test(provider: &str, api_key: &str, list_id: &str) -> Result<String, String> {
    let service = newsletter::provider_name(provider).unwrap_or(provider);
    let path = match provider {
        "mailchimp" => format!("lists/{list_id}?fields=name"),
        "kit" => "forms?per_page=1000".to_owned(),
        _ => "newsletters".to_owned(),
    };
    let response = match newsletter::client(provider, api_key, "GET", &path).send().await {
        Ok(response) => response,
        Err(error) => {
            let reason: String = error.to_string().chars().take(200).collect();
            return Err(t_with(
                "Could not reach :service: :reason",
                &[("service", service), ("reason", &reason)],
            )
            .await);
        }
    };
    let body: Value = response.json().unwrap_or(Value::Null);
    if !response.successful() {
        let reason = newsletter::error_message(response.status().as_u16(), &body).await;
        return Err(t_with(":service said: :reason", &[("service", service), ("reason", &reason)]).await);
    }

    let name = match provider {
        "mailchimp" => body.get("name").and_then(Value::as_str),
        "kit" => body
            .get("forms")
            .and_then(Value::as_array)
            .and_then(|forms| {
                forms.iter().find(|form| {
                    form.get("id").is_some_and(|id| {
                        id.as_str() == Some(list_id) || (id.as_u64().is_some() && id.as_u64() == list_id.parse().ok())
                    })
                })
            })
            .and_then(|form| form.get("name"))
            .and_then(Value::as_str),
        _ => body.pointer("/results/0/name").and_then(Value::as_str),
    };

    match name {
        Some(name) => Ok(t_with(
            "Connected to :name on :service.",
            &[("name", name), ("service", service)],
        )
        .await),
        None => Err(t_with(
            ":service has no form with the ID :id.",
            &[("service", service), ("id", list_id)],
        )
        .await),
    }
}

async fn disconnect(auth: Auth<User>, key: &str) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let card = CARDS
        .iter()
        .find(|card| card.key == key)
        .ok_or_else(|| laravel::abort(404))?;
    settings::update(
        card.disconnects
            .iter()
            .map(|setting| ((*setting).to_owned(), json!(""))),
    )
    .await?;

    Ok(Redirect::back().with("toast", toast(t("Disconnected.").await, "success", None)))
}

pub async fn disconnect_pexels(auth: Auth<User>) -> laravel::Result<Redirect> {
    disconnect(auth, "pexels").await
}

pub async fn disconnect_google_maps(auth: Auth<User>) -> laravel::Result<Redirect> {
    disconnect(auth, "google-maps").await
}

pub async fn disconnect_slack(auth: Auth<User>) -> laravel::Result<Redirect> {
    disconnect(auth, "slack").await
}

pub async fn disconnect_turnstile(auth: Auth<User>) -> laravel::Result<Redirect> {
    disconnect(auth, "turnstile").await
}

pub async fn disconnect_newsletter(auth: Auth<User>) -> laravel::Result<Redirect> {
    disconnect(auth, "newsletter").await
}

#[laravel::input]
#[validate(anyone)]
pub struct CustomCodeForm {
    head_scripts: Option<String>,
    body_scripts: Option<String>,
}

pub async fn update_custom_code(auth: Auth<User>, form: ValidRequest<CustomCodeForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let head = typed(form.head_scripts.as_ref());
    let body = typed(form.body_scripts.as_ref());
    let mut errors = InvalidInput::new();
    if head.chars().count() > CODE_LIMIT {
        errors.add("head_scripts", t("The head code is too long.").await);
    }
    if body.chars().count() > CODE_LIMIT {
        errors.add("body_scripts", t("The body code is too long.").await);
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    settings::update([
        ("head_scripts".to_owned(), json!(head)),
        ("body_scripts".to_owned(), json!(body)),
    ])
    .await?;

    Ok(Redirect::back().with("toast", toast(t("Settings have been updated.").await, "success", None)))
}
