use laravel::http::client::{self, PendingRequest, Response};
use laravel::prelude::*;
use laravel::time::ToSpan;
use md5::{Digest, Md5};
use serde_json::{Map, Value, json};

use crate::localization;
use crate::services::site_settings::SiteSettings;

pub const PROVIDERS: [(&str, &str); 3] = [("mailchimp", "Mailchimp"), ("kit", "Kit"), ("buttondown", "Buttondown")];
pub const DOUBLE_OPT_IN_PROVIDERS: [&str; 2] = ["mailchimp", "buttondown"];

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Synced,
    Failed { message: String, retryable: bool },
}

pub fn provider(settings: &SiteSettings) -> Option<&'static str> {
    let saved = settings.string("newsletter_provider");

    PROVIDERS
        .iter()
        .map(|(key, _)| *key)
        .find(|key| *key == saved)
        .filter(|_| !settings.string("newsletter_api_key").trim().is_empty())
}

pub fn provider_name(key: &str) -> Option<&'static str> {
    PROVIDERS
        .iter()
        .find(|(provider, _)| *provider == key)
        .map(|(_, name)| *name)
}

pub fn client(provider: &str, api_key: &str, method: &str, path: &str) -> PendingRequest {
    let base = match provider {
        "mailchimp" => format!("https://{}.api.mailchimp.com/3.0/", mailchimp_data_center(api_key)),
        "kit" => "https://api.kit.com/v4/".to_owned(),
        _ => "https://api.buttondown.com/v1/".to_owned(),
    };
    let url = format!("{base}{path}");
    let request = match method {
        "PUT" => client::put(url),
        "GET" => client::get(url),
        _ => client::post(url),
    }
    .header("accept", "application/json")
    .user_agent("Wire Up")
    .timeout(10.seconds());

    match provider {
        "mailchimp" => request.basic_auth("wireup", api_key),
        "kit" => request.header("x-kit-api-key", api_key),
        _ => request.header("authorization", format!("Token {api_key}")),
    }
}

pub async fn subscribe(settings: &SiteSettings, email: &str, name: Option<&str>, ip: Option<&str>) -> Outcome {
    let Some(provider) = provider(settings) else {
        return Outcome::Failed {
            message: localization::t("No newsletter service is connected.").await,
            retryable: false,
        };
    };
    let api_key = settings.string("newsletter_api_key").trim().to_owned();
    let list_id = settings.string("newsletter_list_id").trim().to_owned();
    let double_opt_in = settings.flag("newsletter_double_opt_in", true);

    let response = match provider {
        "mailchimp" => {
            let hash = hex::encode(Md5::digest(email.to_lowercase().as_bytes()));
            let mut body = object([
                ("email_address", json!(email)),
                (
                    "status_if_new",
                    json!(if double_opt_in { "pending" } else { "subscribed" }),
                ),
            ]);
            if let Some(name) = name {
                body.insert("merge_fields".to_owned(), json!({ "FNAME": name }));
            }
            if let Some(ip) = ip {
                body.insert("ip_signup".to_owned(), json!(ip));
            }
            client(provider, &api_key, "PUT", &format!("lists/{list_id}/members/{hash}"))
                .json(Value::Object(body))
                .send()
                .await
        }
        "kit" => subscribe_to_kit(&api_key, &list_id, email, name).await,
        _ => {
            let mut body = object([("email_address", json!(email))]);
            if !double_opt_in {
                body.insert("type".to_owned(), json!("regular"));
            }
            if let Some(name) = name {
                body.insert("metadata".to_owned(), json!({ "first_name": name }));
            }
            if let Some(ip) = ip {
                body.insert("ip_address".to_owned(), json!(ip));
            }
            client(provider, &api_key, "POST", "subscribers")
                .json(Value::Object(body))
                .send()
                .await
        }
    };

    match response {
        Err(error) => Outcome::Failed {
            message: error.to_string().limit(300),
            retryable: true,
        },
        Ok(response) => outcome(&response).await,
    }
}

async fn outcome(response: &Response) -> Outcome {
    let body: Value = response.json().unwrap_or(Value::Null);

    if response.successful() || body.get("code").and_then(Value::as_str) == Some("email_already_exists") {
        return Outcome::Synced;
    }

    let status = response.status();

    Outcome::Failed {
        message: error_message(status.as_u16(), &body).await,
        retryable: status.is_server_error() || status.as_u16() == 429,
    }
}

pub async fn error_message(status: u16, body: &Value) -> String {
    let detail = body
        .get("detail")
        .or_else(|| body.get("errors").and_then(|errors| errors.get(0)))
        .and_then(Value::as_str)
        .filter(|detail| !detail.is_empty());

    match detail {
        Some(detail) => detail.limit(300),
        None => {
            localization::t_with(
                "The service answered with HTTP :status.",
                &[("status", &status.to_string())],
            )
            .await
        }
    }
}

async fn subscribe_to_kit(
    api_key: &str,
    form_id: &str,
    email: &str,
    name: Option<&str>,
) -> Result<Response, client::Error> {
    let mut body = object([("email_address", json!(email))]);
    if let Some(name) = name {
        body.insert("first_name".to_owned(), json!(name));
    }
    let response = client("kit", api_key, "POST", "subscribers")
        .json(Value::Object(body))
        .send()
        .await?;

    if !response.successful() {
        return Ok(response);
    }

    client("kit", api_key, "POST", &format!("forms/{form_id}/subscribers"))
        .json(json!({ "email_address": email }))
        .send()
        .await
}

fn mailchimp_data_center(api_key: &str) -> String {
    api_key
        .rsplit_once('-')
        .map(|(_, center)| center)
        .filter(|center| {
            let letters = center.chars().take_while(char::is_ascii_lowercase).count();
            let digits = center.len() - letters;
            (2..=4).contains(&letters)
                && (1..=3).contains(&digits)
                && center[letters..].chars().all(|c| c.is_ascii_digit())
        })
        .unwrap_or("us1")
        .to_owned()
}

fn object<const N: usize>(entries: [(&str, Value); N]) -> Map<String, Value> {
    entries
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}
