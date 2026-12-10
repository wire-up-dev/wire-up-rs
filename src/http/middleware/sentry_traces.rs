use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::services::sentry;
use crate::services::site_settings::SiteSettings;

#[middleware]
pub async fn trace_requests(request: Request, next: Next) -> Response {
    let Ok(settings) = SiteSettings::current().await else {
        return next.run(request).await;
    };
    let rate = sentry::traces_sample_rate(&settings);
    let Some(dsn) = sentry::configured(&settings).filter(|_| sampled(rate)) else {
        return next.run(request).await;
    };

    let route = request
        .current_route()
        .map_or_else(|| request.path().to_owned(), |route| route.uri().to_owned());
    let name = format!("{} {route}", request.method());
    let started = laravel::now().timestamp();
    let response = next.run(request).await;
    let event = sentry::transaction_event(&name, started, laravel::now().timestamp(), response.status().as_u16());

    let sent = laravel::task::background(async move {
        if let Err(reason) = sentry::send(&dsn, &event).await {
            tracing::warn!(%reason, "Sentry did not take a transaction");
        }
        Ok(())
    });
    if let Err(error) = sent {
        tracing::warn!(%error, "a Sentry transaction could not be sent");
    }

    response
}

pub fn sampled(rate: f64) -> bool {
    rate > 0.0 && (rate >= 1.0 || (laravel::str::uuid().as_u128() >> 64) as f64 / u64::MAX as f64 <= rate)
}
