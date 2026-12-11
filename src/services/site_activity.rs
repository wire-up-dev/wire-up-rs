use std::collections::{BTreeMap, HashMap};

use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, civil};
use serde_json::{Map, Value, json};

use crate::models::{Booking, BookingStatus, Order, OrderStatus, Role, User};
use crate::services::role_presets::MEMBER;
use crate::services::site_settings::SiteSettings;
use crate::services::{bookings, shop};

const LIST_SIZE: usize = 8;
const PAID: [OrderStatus; 3] = [OrderStatus::Paid, OrderStatus::Fulfilled, OrderStatus::Refunded];

pub struct Window {
    start: civil::Date,
    end: civil::Date,
    zone: TimeZone,
    from: Timestamp,
    until: Timestamp,
}

impl Window {
    pub fn new(start: civil::Date, end: civil::Date, zone: TimeZone) -> Self {
        let from = bookings::instant(start, 0, &zone).unwrap_or_else(|| laravel::now().timestamp());
        let until = bookings::instant(end.tomorrow().unwrap_or(end), 0, &zone).unwrap_or(from);

        Self {
            start,
            end,
            zone,
            from,
            until,
        }
    }

    pub const fn from(&self) -> Timestamp {
        self.from
    }

    pub const fn until(&self) -> Timestamp {
        self.until
    }

    pub fn series<N>(&self, moments: impl IntoIterator<Item = (Timestamp, N)>) -> Vec<Value>
    where
        N: Default + Copy + std::ops::AddAssign + Into<Value>,
    {
        let mut days: BTreeMap<civil::Date, N> = BTreeMap::new();
        let mut day = self.start;

        while day <= self.end {
            days.insert(day, N::default());
            let Ok(next) = day.tomorrow() else { break };
            day = next;
        }

        for (at, amount) in moments {
            if let Some(total) = days.get_mut(&at.to_zoned_datetime(self.zone.clone()).date()) {
                *total += amount;
            }
        }

        days.into_iter()
            .map(|(day, value)| json!({ "date": day.to_string(), "value": value.into() }))
            .collect()
    }
}

fn ranked(counts: HashMap<String, u64>) -> Vec<Value> {
    let mut rows: Vec<(String, u64)> = counts.into_iter().collect();
    rows.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));

    rows.into_iter()
        .take(LIST_SIZE)
        .map(|(name, count)| json!({ "name": name, "count": count }))
        .collect()
}

async fn bookings(window: &Window) -> laravel::Result<Value> {
    let rows = Booking::query()
        .filter(
            Booking::created_at.ge(window.from)
                & Booking::created_at.lt(window.until)
                & Booking::name.is_not_null()
                & Booking::status.is_in(vec![BookingStatus::Confirmed, BookingStatus::Cancelled]),
        )
        .get()
        .await?;
    let mut services = HashMap::new();

    for row in &rows {
        *services.entry(row.service_name.clone()).or_insert(0) += 1;
    }

    Ok(json!({
        "total": rows.len(),
        "cancelled": rows.iter().filter(|row| row.status == BookingStatus::Cancelled).count(),
        "series": window.series(rows.iter().map(|row| (row.created_at, 1_u64))),
        "by_service": ranked(services),
    }))
}

async fn orders(window: &Window, currency: &str) -> laravel::Result<Value> {
    let rows = Order::query()
        .filter(
            Order::status.is_in(PAID.to_vec())
                & Order::currency.eq(currency.to_string())
                & Order::paid_at.ge(window.from)
                & Order::paid_at.lt(window.until),
        )
        .get()
        .await?;
    let revenue: i64 = rows
        .iter()
        .map(|order| order.total_amount - order.refunded_amount)
        .sum();
    let unit = 10_f64.powi(i32::try_from(shop::decimals_of(currency)).unwrap_or(2));

    Ok(json!({
        "total": rows.len(),
        "revenue": shop::format_minor(revenue, currency),
        "series": window.series(rows.iter().filter_map(|order| {
            #[allow(clippy::cast_precision_loss)]
            let amount = (order.total_amount - order.refunded_amount) as f64 / unit;
            order.paid_at.map(|at| (at, amount))
        })),
    }))
}

async fn members(window: &Window, role: &Role) -> laravel::Result<Value> {
    let rows = User::query()
        .filter(User::role_id.eq(role.id) & User::created_at.ge(window.from) & User::created_at.lt(window.until))
        .get()
        .await?;

    Ok(json!({
        "total": rows.len(),
        "series": window.series(rows.iter().map(|user| (user.created_at, 1_u64))),
    }))
}

pub async fn report(viewer: &User, window: &Window) -> laravel::Result<Value> {
    let mut sections = Map::new();

    if viewer.may("bookings.view").await? && Booking::has_any().await? {
        sections.insert("bookings".into(), bookings(window).await?);
    }

    if viewer.may("orders.view").await? && Order::has_any().await? {
        let currency = SiteSettings::current().await?.currency().await?;
        sections.insert("orders".into(), orders(window, &currency).await?);
    }

    if viewer.may("users.view").await?
        && let Some(role) = Role::query().filter(Role::key.eq(MEMBER)).first().await?
        && User::query().filter(User::role_id.eq(role.id)).exists().await?
    {
        sections.insert("members".into(), members(window, &role).await?);
    }

    Ok(Value::Object(sections))
}
