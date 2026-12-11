use laravel::auth::Auth;
use laravel::axum::http::StatusCode;
use laravel::prelude::*;
use laravel::validation::Validate;
use serde::Deserialize;

use crate::models::User;
use crate::services::visitor_counter::looks_automated;
use crate::services::visitor_stats::{self, EventKind};

#[derive(Debug, Default, Deserialize, Validate)]
#[validate(anyone)]
pub struct IncomingEvent {
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    name: String,
}

#[derive(Debug, Default, Deserialize, Validate)]
#[validate(anyone)]
pub struct EventBatch {
    #[serde(default, rename = "_token")]
    token: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    events: Vec<IncomingEvent>,
}

fn looks_human(request: &Request) -> bool {
    !looks_automated(request.header("user-agent"))
        && request
            .header("sec-fetch-site")
            .is_none_or(|site| site == "same-origin")
}

pub async fn store(auth: Auth<User>, request: Request) -> laravel::Result<StatusCode> {
    if !looks_human(&request) {
        return Ok(StatusCode::NO_CONTENT);
    }

    if let Some(user) = auth.user().await?
        && user.can_access_admin().await?
    {
        return Ok(StatusCode::NO_CONTENT);
    }

    let batch: EventBatch = request.validate().await.map_err(laravel::Error::from)?;
    if batch.token.is_empty() {
        return Ok(StatusCode::NO_CONTENT);
    }

    let events: Vec<(EventKind, String)> = batch
        .events
        .into_iter()
        .take(visitor_stats::MAX_EVENTS)
        .filter_map(|event| EventKind::parse(&event.kind).map(|kind| (kind, event.name)))
        .collect();

    visitor_stats::record(&batch.path, &events).await?;

    Ok(StatusCode::NO_CONTENT)
}
