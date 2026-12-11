use std::collections::BTreeSet;

use laravel::db::{self, col, values};
use laravel::time::{ToSpan, civil};
use serde_json::{Value, json};

use crate::models::{ElementStat, PageView};
use crate::services::redirects;

pub const MAX_EVENTS: usize = 50;
pub const DAYS_KEPT: i64 = 365;
const MAX_NAME_LENGTH: usize = 64;
const MAX_PATH_LENGTH: usize = 500;
const MAX_PATHS_PER_DAY: u64 = 2000;
const MAX_ELEMENTS_PER_DAY: u64 = 500;
const TOP_PAGES: usize = 10;
const TOP_ELEMENTS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EventKind {
    View,
    Impression,
    Hover,
    Click,
}

impl EventKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "view" => Some(Self::View),
            "impression" => Some(Self::Impression),
            "hover" => Some(Self::Hover),
            "click" => Some(Self::Click),
            _ => None,
        }
    }
}

pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_LENGTH
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub fn today() -> civil::Date {
    laravel::now()
        .timestamp()
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC)
        .date()
}

pub async fn record(raw_path: &str, events: &[(EventKind, String)]) -> laravel::Result<()> {
    let path = redirects::normalize_path(raw_path.split(['?', '#']).next().unwrap_or_default());

    if path.chars().count() > MAX_PATH_LENGTH || !redirects::is_public_path(&path).await {
        return Ok(());
    }

    let day = today();
    let unique: BTreeSet<&(EventKind, String)> = events.iter().take(MAX_EVENTS).collect();

    for (kind, name) in unique {
        if *kind == EventKind::View {
            add_view(day, &path).await?;
        } else if is_valid_name(name) {
            add_element(day, &path, name, *kind).await?;
        }
    }

    Ok(())
}

async fn add_view(day: civil::Date, path: &str) -> laravel::Result<()> {
    let known = PageView::query()
        .filter(PageView::day.eq(day) & PageView::path.eq(path))
        .exists()
        .await?;

    if !known && PageView::query().filter(PageView::day.eq(day)).count().await? >= MAX_PATHS_PER_DAY {
        return Ok(());
    }

    db::table("page_views")
        .upsert(
            values! { day: day, path: path, views: 1 },
            ["day", "path"],
            values! { views: col("page_views.views") + db::excluded("views") },
        )
        .await?;

    Ok(())
}

async fn add_element(day: civil::Date, path: &str, name: &str, kind: EventKind) -> laravel::Result<()> {
    let known = ElementStat::query()
        .filter(ElementStat::day.eq(day) & ElementStat::path.eq(path) & ElementStat::name.eq(name))
        .exists()
        .await?;

    if !known && ElementStat::query().filter(ElementStat::day.eq(day)).count().await? >= MAX_ELEMENTS_PER_DAY {
        return Ok(());
    }

    db::table("element_stats")
        .upsert(
            values! {
                day: day,
                path: path,
                name: name,
                impressions: i64::from(kind == EventKind::Impression),
                hovers: i64::from(kind == EventKind::Hover),
                clicks: i64::from(kind == EventKind::Click),
            },
            ["day", "path", "name"],
            values! {
                impressions: col("element_stats.impressions") + db::excluded("impressions"),
                hovers: col("element_stats.hovers") + db::excluded("hovers"),
                clicks: col("element_stats.clicks") + db::excluded("clicks"),
            },
        )
        .await?;

    Ok(())
}

pub async fn prune() -> laravel::Result<u64> {
    let cutoff = today() - DAYS_KEPT.days();
    let views = PageView::query().filter(PageView::day.lt(cutoff)).delete().await?;
    let elements = ElementStat::query()
        .filter(ElementStat::day.lt(cutoff))
        .delete()
        .await?;

    Ok(views + elements)
}

pub async fn has_any() -> laravel::Result<bool> {
    Ok(PageView::query().exists().await? || ElementStat::query().exists().await?)
}

pub async fn report(start: civil::Date, end: civil::Date) -> laravel::Result<Value> {
    let in_range = |table: &str| db::table(table).filter(col("day").ge(start) & col("day").le(end));

    let daily: Vec<(civil::Date, i64)> = in_range("page_views")
        .select(("day", col("views").sum().alias("total")))
        .group_by(["day"])
        .get()
        .await?;
    let mut series = Vec::new();
    let mut day = start;
    while day <= end {
        let views = daily
            .iter()
            .find(|(date, _)| *date == day)
            .map_or(0, |(_, total)| *total);
        series.push(json!({ "date": day.to_string(), "value": views }));
        let Ok(next) = day.tomorrow() else { break };
        day = next;
    }

    let pages: Vec<(String, i64)> = in_range("page_views")
        .select(("path", col("views").sum().alias("total")))
        .group_by(["path"])
        .order_by(col("total").desc())
        .order_by("path")
        .limit(TOP_PAGES as u64)
        .get()
        .await?;

    let elements: Vec<(String, String, i64, i64, i64)> = in_range("element_stats")
        .select((
            "path",
            "name",
            col("impressions").sum().alias("impressions"),
            col("hovers").sum().alias("hovers"),
            col("clicks").sum().alias("clicks"),
        ))
        .group_by(["path", "name"])
        .order_by(col("clicks").desc())
        .order_by(col("impressions").desc())
        .order_by("name")
        .limit(TOP_ELEMENTS as u64)
        .get()
        .await?;

    Ok(json!({
        "views": daily.iter().map(|(_, total)| total).sum::<i64>(),
        "series": series,
        "pages": pages.into_iter().map(|(path, views)| json!({ "path": path, "views": views })).collect::<Vec<_>>(),
        "elements": elements
            .into_iter()
            .map(|(path, name, impressions, hovers, clicks)| json!({
                "path": path,
                "name": name,
                "impressions": impressions,
                "hovers": hovers,
                "clicks": clicks,
            }))
            .collect::<Vec<_>>(),
    }))
}
