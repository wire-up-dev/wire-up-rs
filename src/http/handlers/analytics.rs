use laravel::auth::Auth;
use laravel::axum::http::HeaderMap;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{ToSpan, civil};
use serde_json::json;

use crate::models::User;
use crate::services::google_analytics::Analytics;
use crate::services::site_activity::{self, Window};
use crate::services::site_settings::SiteSettings;
use crate::services::{viewer_clock, visitor_stats};

const DEFAULT_DAYS: i64 = 30;

#[laravel::query]
pub struct AnalyticsFilters {
    #[default]
    start: String,
    #[default]
    end: String,
}

fn period(filters: &AnalyticsFilters, today: civil::Date) -> (civil::Date, civil::Date) {
    let end = filters.end.parse::<civil::Date>().unwrap_or(today).min(today);
    let start = filters
        .start
        .parse::<civil::Date>()
        .unwrap_or_else(|_| today - DEFAULT_DAYS.days());

    if start > end { (end, start) } else { (start, end) }
}

pub async fn show(
    auth: Auth<User>,
    headers: HeaderMap,
    Query(filters): Query<AnalyticsFilters>,
) -> laravel::Result<Page> {
    let viewer = auth.user().await?.ok_or_else(|| laravel::abort(403))?;
    let zone = viewer_clock::zone(&headers);
    let (start, end) = period(&filters, viewer_clock::today(&zone));
    let window = Window::new(start, end, zone);
    let google = Analytics::from_settings(&SiteSettings::current().await?);
    let can_connect = google.is_none() && viewer.may("settings.edit").await?;

    let mut page = inertia::render(
        "Analytics",
        props! {
            period => json!({ "start": start.to_string(), "end": end.to_string() }),
            google => google.is_some(),
            can_connect => can_connect,
            activity => inertia::defer(move || async move { site_activity::report(&viewer, &window).await }).group("activity"),
            visitors => inertia::defer(move || visitor_stats::report(start, end)).group("activity"),
        },
    );

    if let Some(analytics) = google {
        let (for_timeseries, for_countries, for_pages) = (analytics.clone(), analytics.clone(), analytics.clone());
        page = page
            .with(
                "totals",
                inertia::defer(move || async move { analytics.totals(start, end).await.ok() }).group("report"),
            )
            .with(
                "timeseries",
                inertia::defer(move || async move { for_timeseries.users_over_time(start, end).await.ok() })
                    .group("report"),
            )
            .with(
                "countries",
                inertia::defer(move || async move { for_countries.top_countries(start, end).await.ok() })
                    .group("report"),
            )
            .with(
                "pages",
                inertia::defer(move || async move { for_pages.top_pages(start, end).await.ok() }).group("report"),
            );
    }

    Ok(page)
}
