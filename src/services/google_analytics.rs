use std::collections::HashMap;

use laravel::http::client;
use laravel::time::{ToSpan, civil};
use rsa::pkcs1::DecodeRsaPrivateKey as _;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::sha2::Sha256;
use rsa::signature::{SignatureEncoding as _, Signer as _};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Digest as _;

use crate::config::services::GoogleAnalytics;
use crate::services::site_settings::SiteSettings;

pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

pub const DATA_BASE: &str = "https://analyticsdata.googleapis.com/v1beta";

const SCOPE: &str = "https://www.googleapis.com/auth/analytics.readonly";

#[derive(Clone)]
pub struct Analytics {
    property_id: String,
    credentials: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Totals {
    pub active_users: i64,
    pub new_users: i64,
    pub sessions: i64,
    pub page_views: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DayUsers {
    pub date: String,
    pub users: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CountryUsers {
    pub country: String,
    pub users: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageViews {
    pub path: String,
    pub title: String,
    pub views: i64,
}

struct Row {
    dimensions: Vec<String>,
    metrics: Vec<i64>,
}

pub struct Credentials {
    pub client_email: String,
    pub private_key: String,
}

pub fn credentials(json: &str) -> Option<Credentials> {
    let decoded: Value = serde_json::from_str(json).ok()?;
    let text = |key: &str| {
        decoded
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .filter(|value| !value.is_empty())
    };

    Some(Credentials {
        client_email: text("client_email")?,
        private_key: text("private_key")?,
    })
}

pub fn base64_url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);

    for chunk in bytes.chunks(3) {
        let triple = chunk.iter().enumerate().fold(0_u32, |triple, (index, byte)| {
            triple | (u32::from(*byte) << (16 - 8 * index))
        });

        for index in 0..=chunk.len() {
            encoded.push(char::from(ALPHABET[((triple >> (18 - 6 * index)) & 63) as usize]));
        }
    }

    encoded
}

pub fn signed_assertion(credentials: &Credentials, issued_at: i64) -> Result<String, String> {
    let key = SigningKey::<Sha256>::from_pkcs8_pem(&credentials.private_key)
        .or_else(|_| rsa::PrivateKey::from_pkcs1_pem(&credentials.private_key).map(SigningKey::<Sha256>::new))
        .map_err(|_| "The Google Analytics service account private key is invalid.".to_owned())?;
    let header = base64_url(json!({ "alg": "RS256", "typ": "JWT" }).to_string().as_bytes());
    let claims = base64_url(
        json!({
            "iss": credentials.client_email,
            "scope": SCOPE,
            "aud": TOKEN_URL,
            "iat": issued_at,
            "exp": issued_at + 3600,
        })
        .to_string()
        .as_bytes(),
    );
    let unsigned = format!("{header}.{claims}");
    let signature = key.sign(unsigned.as_bytes()).to_bytes();

    Ok(format!("{unsigned}.{}", base64_url(&signature)))
}

fn hash(text: &str) -> String {
    hex::encode(sha2::Sha256::digest(text.as_bytes()))
}

impl Analytics {
    pub const fn new(property_id: String, credentials: String) -> Self {
        Self {
            property_id,
            credentials,
        }
    }

    pub fn from_settings(settings: &SiteSettings) -> Option<Self> {
        let environment = laravel::config().section::<GoogleAnalytics>().clone();
        let property_id = saved_or(
            settings,
            "google_analytics_property_id",
            environment.property_id.as_deref(),
        );
        let credentials = saved_or(
            settings,
            "google_analytics_credentials",
            environment.credentials.as_deref(),
        );

        (!property_id.is_empty() && !credentials.is_empty()).then_some(Self {
            property_id,
            credentials,
        })
    }

    async fn access_token(&self) -> Result<String, String> {
        let credentials = credentials(&self.credentials)
            .ok_or_else(|| "The Google Analytics service account credentials are incomplete.".to_owned())?;
        let key = format!(
            "google-analytics:token:{}",
            hash(&format!("{}{}", credentials.client_email, credentials.private_key))
        );

        if let Ok(Some(token)) = laravel::cache::get::<String>(&key).await {
            return Ok(token);
        }

        let assertion = signed_assertion(&credentials, laravel::now().timestamp().as_second())?;
        let response = client::post(TOKEN_URL)
            .form([
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", assertion.as_str()),
            ])
            .retry(2, 100.milliseconds())
            .timeout(15.seconds())
            .send()
            .await
            .map_err(|error| error.to_string())?;

        if !response.successful() {
            return Err(format!("Google refused the service account: {}", response.status()));
        }

        let token = response
            .json::<Value>()
            .ok()
            .and_then(|body| body.get("access_token").and_then(Value::as_str).map(str::to_owned))
            .filter(|token| !token.is_empty())
            .ok_or_else(|| "Google sent no access token.".to_owned())?;
        let _ = laravel::cache::put(&key, &token, 55.minutes()).await;

        Ok(token)
    }

    async fn run_report(&self, payload: Value) -> Result<Vec<Row>, String> {
        let key = format!(
            "google-analytics:report:{}",
            hash(&format!("{}{payload}", self.property_id))
        );

        let body = match laravel::cache::get::<Value>(&key).await {
            Ok(Some(body)) => body,
            _ => {
                let token = self.access_token().await?;
                let response = client::post(format!("{DATA_BASE}/properties/{}:runReport", self.property_id))
                    .token(&token)
                    .json(&payload)
                    .retry(2, 100.milliseconds())
                    .timeout(20.seconds())
                    .send()
                    .await
                    .map_err(|error| error.to_string())?;

                if !response.successful() {
                    return Err(format!("Google Analytics answered {}.", response.status()));
                }

                let body = response.json::<Value>().map_err(|error| error.to_string())?;
                let _ = laravel::cache::put(&key, &body, 30.minutes()).await;

                body
            }
        };

        Ok(rows(&body))
    }

    pub async fn totals(&self, start: civil::Date, end: civil::Date) -> Result<Totals, String> {
        let rows = self
            .run_report(json!({
                "dateRanges": [date_range(start, end)],
                "metrics": [
                    { "name": "activeUsers" },
                    { "name": "newUsers" },
                    { "name": "sessions" },
                    { "name": "screenPageViews" },
                ],
            }))
            .await?;
        let metric = |index: usize| {
            rows.first()
                .and_then(|row| row.metrics.get(index))
                .copied()
                .unwrap_or(0)
        };

        Ok(Totals {
            active_users: metric(0),
            new_users: metric(1),
            sessions: metric(2),
            page_views: metric(3),
        })
    }

    pub async fn users_over_time(&self, start: civil::Date, end: civil::Date) -> Result<Vec<DayUsers>, String> {
        let rows = self
            .run_report(json!({
                "dateRanges": [date_range(start, end)],
                "dimensions": [{ "name": "date" }],
                "metrics": [{ "name": "activeUsers" }],
                "orderBys": [{ "dimension": { "dimensionName": "date" } }],
            }))
            .await?;
        let by_date: HashMap<String, i64> = rows
            .iter()
            .filter_map(|row| {
                let raw = row.dimensions.first()?;
                let date = civil::Date::strptime("%Y%m%d", raw).ok()?;

                Some((date.to_string(), row.metrics.first().copied().unwrap_or(0)))
            })
            .collect();

        let mut series = Vec::new();
        let mut day = start;
        while day <= end {
            let date = day.to_string();
            series.push(DayUsers {
                users: by_date.get(&date).copied().unwrap_or(0),
                date,
            });
            day = match day.tomorrow() {
                Ok(next) => next,
                Err(_) => break,
            };
        }

        Ok(series)
    }

    pub async fn top_countries(&self, start: civil::Date, end: civil::Date) -> Result<Vec<CountryUsers>, String> {
        let rows = self
            .run_report(json!({
                "dateRanges": [date_range(start, end)],
                "dimensions": [{ "name": "country" }],
                "metrics": [{ "name": "activeUsers" }],
                "orderBys": [{ "metric": { "metricName": "activeUsers" }, "desc": true }],
                "limit": 10,
            }))
            .await?;

        Ok(rows
            .into_iter()
            .map(|row| CountryUsers {
                country: row.dimensions.into_iter().next().unwrap_or_default(),
                users: row.metrics.first().copied().unwrap_or(0),
            })
            .collect())
    }

    pub async fn top_pages(&self, start: civil::Date, end: civil::Date) -> Result<Vec<PageViews>, String> {
        let rows = self
            .run_report(json!({
                "dateRanges": [date_range(start, end)],
                "dimensions": [{ "name": "pagePath" }, { "name": "pageTitle" }],
                "metrics": [{ "name": "screenPageViews" }],
                "orderBys": [{ "metric": { "metricName": "screenPageViews" }, "desc": true }],
                "limit": 10,
            }))
            .await?;

        Ok(rows
            .into_iter()
            .map(|row| {
                let path = row.dimensions.first().cloned().unwrap_or_default();
                let title = row.dimensions.get(1).cloned().unwrap_or_default();

                PageViews {
                    title: if title.is_empty() { path.clone() } else { title },
                    path,
                    views: row.metrics.first().copied().unwrap_or(0),
                }
            })
            .collect())
    }
}

fn saved_or(settings: &SiteSettings, key: &str, environment: Option<&str>) -> String {
    let saved = settings.string(key);
    let value = if saved.trim().is_empty() {
        environment.unwrap_or_default()
    } else {
        saved.as_str()
    };

    value.trim().to_owned()
}

fn date_range(start: civil::Date, end: civil::Date) -> Value {
    json!({ "startDate": start.to_string(), "endDate": end.to_string() })
}

fn rows(response: &Value) -> Vec<Row> {
    let values = |row: &Value, key: &str| row.get(key).and_then(Value::as_array).cloned().unwrap_or_default();

    response
        .get("rows")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter(|row| row.is_object())
                .map(|row| Row {
                    dimensions: values(row, "dimensionValues")
                        .iter()
                        .map(|value| {
                            value
                                .get("value")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_owned()
                        })
                        .collect(),
                    metrics: values(row, "metricValues")
                        .iter()
                        .map(|value| {
                            value
                                .get("value")
                                .and_then(Value::as_str)
                                .and_then(|text| text.parse::<f64>().ok())
                                .map_or(0, |number| number as i64)
                        })
                        .collect(),
                })
                .collect()
        })
        .unwrap_or_default()
}
