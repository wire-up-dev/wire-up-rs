use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::config::services::Sentry;
use crate::http::handlers::app_integrations::{allows_another_test, report};
use crate::http::handlers::dashboard::health;
use crate::http::handlers::users::{authorize, toast};
use crate::localization::{t, t_with};
use crate::models::User;
use crate::services::role_presets::DEVELOPER;
use crate::services::sentry::{self, Dsn};
use crate::services::settings;
use crate::services::site_settings::SiteSettings;

#[laravel::input]
#[validate(anyone)]
pub struct SentryForm {
    #[validate(max_length(500))]
    sentry_dsn: Option<String>,
    sentry_traces_sample_rate: Option<Value>,
}

pub async fn show(auth: Auth<User>) -> laravel::Result<Page> {
    authorize(&auth, DEVELOPER).await?;
    let settings = SiteSettings::current().await?;
    let saved = Dsn::parse(&settings.string("sentry_dsn"));
    let from_env = laravel::config()
        .section::<Sentry>()
        .dsn
        .as_deref()
        .and_then(Dsn::parse)
        .filter(|_| saved.is_none());

    Ok(inertia::render(
        "Settings/Monitoring",
        props! {
            sentry => json!({
                "hint": saved.as_ref().map(Dsn::hint),
                "env_hint": from_env.as_ref().map(Dsn::hint),
                "traces_sample_rate": sentry::traces_sample_rate_text(&settings),
            }),
            health => inertia::defer(health),
        },
    ))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<SentryForm>) -> laravel::Result<Redirect> {
    authorize(&auth, DEVELOPER).await?;
    let dsn = form.sentry_dsn.as_deref().map(str::trim).unwrap_or_default().to_owned();
    let rate = match &form.sentry_traces_sample_rate {
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::String(text)) => text.trim().to_owned(),
        _ => String::new(),
    };

    if !dsn.is_empty() && Dsn::parse(&dsn).is_none() {
        invalid!(sentry_dsn => t("Enter a valid Sentry DSN, like https://…@o0.ingest.sentry.io/0").await);
    }
    let rate_value = if rate.is_empty() {
        json!("")
    } else {
        match rate.parse::<f64>() {
            Ok(value) if (0.0..=1.0).contains(&value) => json!(value),
            _ => invalid!(sentry_traces_sample_rate => t("Enter a number from 0 to 1.").await),
        }
    };

    let mut values = vec![("sentry_traces_sample_rate".to_owned(), rate_value)];
    if !dsn.is_empty() {
        values.push(("sentry_dsn".to_owned(), json!(dsn)));
    }
    settings::update(values).await?;

    Ok(Redirect::back().with(
        "toast",
        toast(t("Sentry settings have been updated.").await, "success", None),
    ))
}

pub async fn remove(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, DEVELOPER).await?;
    settings::update([("sentry_dsn".to_owned(), json!(""))]).await?;

    Ok(Redirect::back().with("toast", toast(t("Sentry DSN removed.").await, "success", None)))
}

pub async fn test(auth: Auth<User>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, DEVELOPER).await?;
    let settings = SiteSettings::current().await?;
    let Some(dsn) = sentry::configured(&settings) else {
        return Ok(Redirect::back().with("toast", toast(t("Save a Sentry DSN first.").await, "warning", None)));
    };
    if let Some(redirect) = allows_another_test(&user).await? {
        return Ok(redirect);
    }

    let brand = settings.brand_name();
    let message = t_with(
        "Test event from :site. Sentry is receiving its errors.",
        &[("site", &brand)],
    )
    .await;
    let mut event = sentry::error_event(&crate::services::error_reports::CapturedError {
        r#type: "TestEvent".to_owned(),
        message,
        file: "src/http/handlers/monitoring.rs".to_owned(),
        line: line!(),
        address: None,
        user_id: Some(user.id),
        trace: Vec::new(),
    });
    event["level"] = json!("info");

    let result = match sentry::send(&dsn, &event).await {
        Ok(id) => Ok(t_with("Test event sent to Sentry with the ID :id.", &[("id", &id)]).await),
        Err(_) => Err(t("Sentry didn’t take the test event. Check the DSN and try again.").await),
    };

    Ok(report(result))
}
