use laravel::auth::Auth;
use laravel::axum::http::HeaderMap;
use laravel::db::Condition;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

use crate::http::handlers::content_list::titles;
use crate::http::handlers::users::{authorize, photo_url};
use crate::localization::t;
use crate::models::behaviours::HasPublishing;
use crate::models::{
    Activity, Booking, BookingStatus, ContentStatus, Media, Order, OrderStatus, Page, Record, RecordType, Role,
    Submission, User,
};
use crate::services::activity_log::{self, ActivityArea};
use crate::services::bookings::{self, BookingSettings};
use crate::services::content_actions::status_json;
use crate::services::media_store::readable_size;
use crate::services::role_presets::DEVELOPER;
use crate::services::site_activity::Window;
use crate::services::site_settings::SiteSettings;
use crate::services::user_guard::UserGuard;
use crate::services::{shop, stripe, system_health, viewer_clock, visitor_counter, visitor_stats};

const LIST_SIZE: u64 = 5;
const ACTIVITY_SIZE: u64 = 8;
const ACTIVITY_LOOK_BACK: u64 = 100;
const ONLINE_MINUTES: i64 = 15;

const PAID: [OrderStatus; 3] = [OrderStatus::Paid, OrderStatus::Fulfilled, OrderStatus::Refunded];

fn iso(instant: Timestamp) -> String {
    instant.to_string()
}

fn day_start(day: civil::Date, zone: &TimeZone) -> Timestamp {
    bookings::instant(day, 0, zone).unwrap_or_else(|| laravel::now().timestamp())
}

fn live<C: HasPublishing>() -> Condition {
    C::status_column().eq(ContentStatus::Published)
        & (C::published_at_column().is_null() | C::published_at_column().le(laravel::now().timestamp()))
        & C::not_ended()
}

pub async fn health() -> laravel::Result<Value> {
    Ok(json!({
        "shows_warnings": !laravel::config().app.env.is_local(),
        "scheduler_running": system_health::scheduler_is_running().await?,
        "scheduler_last_ran": system_health::scheduler_last_ran().await?.map(iso),
        "waiting_jobs": system_health::waiting_jobs().await?,
        "failed_jobs": system_health::failed_jobs_this_week().await?,
        "configuration_problems": system_health::configuration_problems(),
    }))
}

async fn stopped_tasks() -> laravel::Result<Option<&'static str>> {
    if laravel::config().app.env.is_local() {
        return Ok(None);
    }
    if !system_health::scheduler_is_running().await? || !system_health::configuration_problems().is_empty() {
        return Ok(Some("schedule"));
    }

    Ok((system_health::waiting_jobs().await? > 0).then_some("queue"))
}

async fn content_stats(viewer: &User) -> laravel::Result<Vec<Value>> {
    let mut stats = Vec::new();
    for record_type in RecordType::query().order_by(RecordType::position).get().await? {
        if !viewer.may(&format!("records.{}.view", record_type.key)).await? {
            continue;
        }
        let of_type = Record::record_type_id.eq(record_type.id);
        stats.push(json!({
            "key": record_type.key,
            "name": record_type.display_name().await?,
            "icon": record_type.shown_icon(),
            "total": Record::query().filter(of_type.clone()).count().await?,
            "published": Record::query().filter(of_type & live::<Record>()).count().await?,
            "url": format!("/admin/records/{}", record_type.key),
        }));
    }
    if viewer.may("pages.view").await? {
        stats.push(json!({
            "key": "pages",
            "name": t("Pages").await,
            "icon": "document",
            "total": Page::query().count().await?,
            "published": null,
            "url": "/admin/pages",
        }));
    }

    Ok(stats)
}

async fn has_multiple_staff() -> laravel::Result<bool> {
    let staff: Vec<i64> = Role::query()
        .get()
        .await?
        .into_iter()
        .filter(Role::can_access_admin)
        .map(|role| role.id)
        .collect();

    Ok(User::query().filter(User::role_id.is_in(staff)).count().await? > 1)
}

async fn editor_name(viewer: &User, editor_id: Option<i64>, named: bool) -> laravel::Result<Option<String>> {
    if !named {
        return Ok(None);
    }
    let Some(editor) = editor_id else {
        return Ok(None);
    };
    match User::find(editor).await? {
        Some(user) => Ok(Some(user.visible_name(Some(viewer)).await?)),
        None => Ok(None),
    }
}

async fn recent_edits(viewer: &User) -> laravel::Result<Vec<Value>> {
    let named = has_multiple_staff().await?;
    let untitled = t("Untitled").await;
    let mut items: Vec<(Timestamp, Value)> = Vec::new();

    let records = Record::query()
        .order_by(Record::updated_at.desc())
        .limit(ACTIVITY_SIZE)
        .get()
        .await?;
    let record_ids: Vec<i64> = records.iter().map(|record| record.id).collect();
    let record_titles = titles::<Record>(&record_ids).await?;
    for record in &records {
        let Some(record_type) = RecordType::find(record.record_type_id).await? else {
            continue;
        };
        let title = record_titles.get(&record.id).cloned().filter(|title| !title.is_empty());
        items.push((
            record.updated_at,
            json!({
                "title": title.unwrap_or_else(|| untitled.clone()),
                "type": record_type.display_name().await?,
                "updated_at": iso(record.updated_at),
                "url": format!("/admin/records/{}/{}/edit", record_type.key, record.id),
                "status": status_json(record.computed_status()).await,
                "editor": editor_name(viewer, record.updated_by, named).await?,
            }),
        ));
    }

    let pages = Page::query()
        .order_by(Page::updated_at.desc())
        .limit(ACTIVITY_SIZE)
        .get()
        .await?;
    let page_ids: Vec<i64> = pages.iter().map(|page| page.id).collect();
    let page_titles = titles::<Page>(&page_ids).await?;
    let page_label = t("Page").await;
    for page in &pages {
        let title = page_titles.get(&page.id).cloned().filter(|title| !title.is_empty());
        items.push((
            page.updated_at,
            json!({
                "title": title.unwrap_or_else(|| untitled.clone()),
                "type": page_label,
                "updated_at": iso(page.updated_at),
                "url": format!("/admin/pages/{}/edit", page.id),
                "status": status_json(page.computed_status()).await,
                "editor": editor_name(viewer, page.updated_by, named).await?,
            }),
        ));
    }

    items.sort_by_key(|item| std::cmp::Reverse(item.0));

    Ok(items
        .into_iter()
        .take(ACTIVITY_SIZE as usize)
        .map(|(_, item)| item)
        .collect())
}

fn repeats(first: &Activity, next: &Activity) -> bool {
    first.event == next.event
        && first.subject_type == next.subject_type
        && first.subject_id == next.subject_id
        && first.subject_label == next.subject_label
        && first.user_id == next.user_id
        && first.impersonator_id == next.impersonator_id
        && first.source == next.source
}

async fn latest_activity(viewer: &User) -> laravel::Result<Value> {
    let activities = Activity::query()
        .filter(Activity::event.is_not_in(ActivityArea::SignIns.events()))
        .order_by(Activity::id.desc())
        .limit(ACTIVITY_LOOK_BACK)
        .get()
        .await?;
    let mut latest: Vec<Activity> = Vec::new();
    let mut times: Vec<usize> = Vec::new();
    for activity in activities {
        if let (Some(last), Some(count)) = (latest.last(), times.last_mut())
            && repeats(last, &activity)
        {
            *count += 1;
        } else if latest.len() == ACTIVITY_SIZE as usize {
            break;
        } else {
            latest.push(activity);
            times.push(1);
        }
    }

    let mut rows = serde_json::to_value(activity_log::rows(viewer, &latest).await?)?;
    for (row, count) in rows.as_array_mut().into_iter().flatten().zip(times) {
        row["times"] = json!(count);
    }

    Ok(rows)
}

async fn latest_messages() -> laravel::Result<Vec<Value>> {
    let anonymous = t("Anonymous").await;

    Ok(Submission::query()
        .order_by(Submission::created_at.desc())
        .limit(LIST_SIZE)
        .get()
        .await?
        .into_iter()
        .map(|message| {
            let sender = [&message.name, &message.email]
                .into_iter()
                .flatten()
                .find(|value| !value.is_empty())
                .cloned()
                .unwrap_or_else(|| anonymous.clone());
            json!({
                "id": message.id,
                "sender": sender,
                "summary": message.summary(40),
                "unread": message.read_at.is_none(),
                "created_at": iso(message.created_at),
                "url": format!("/admin/inbox/{}", message.id),
            })
        })
        .collect())
}

async fn upcoming_bookings(settings: &SiteSettings) -> laravel::Result<Vec<Value>> {
    let zone = BookingSettings(settings).timezone();
    let mut rows = Vec::new();

    for booking in Booking::query()
        .filter(Booking::status.eq(BookingStatus::Confirmed) & Booking::ends_at.ge(laravel::now().timestamp()))
        .order_by(Booking::starts_at.asc())
        .limit(LIST_SIZE)
        .get()
        .await?
    {
        rows.push(json!({
            "id": booking.id,
            "label": booking.label(),
            "service": booking.service_name,
            "when": viewer_clock::booked(booking.starts_at, &zone),
            "url": format!("/admin/bookings/{}", booking.id),
        }));
    }

    Ok(rows)
}

async fn orders(settings: &SiteSettings, zone: &TimeZone) -> laravel::Result<Value> {
    let currency = settings.currency().await?;
    let month_start = day_start(viewer_clock::today(zone).first_of_month(), zone);
    let revenue: i64 = Order::query()
        .filter(
            Order::status.is_in(PAID.to_vec()) & Order::currency.eq(currency.clone()) & Order::paid_at.ge(month_start),
        )
        .get()
        .await?
        .iter()
        .map(|order| order.total_amount - order.refunded_amount)
        .sum();
    let mut latest = Vec::new();
    for order in Order::query()
        .filter(Order::status.is_in(PAID.to_vec()))
        .order_by(Order::paid_at.desc())
        .limit(LIST_SIZE)
        .get()
        .await?
    {
        let customer = [&order.name, &order.email]
            .into_iter()
            .flatten()
            .find(|value| !value.is_empty())
            .cloned()
            .unwrap_or_else(|| order.reference.clone());
        latest.push(json!({
            "id": order.id,
            "customer": customer,
            "status": json!({ "label": t(order.status.label()).await, "color": order.status.color() }),
            "total": shop::format_minor(order.total_amount, &order.currency),
            "url": format!("/admin/orders/{}", order.id),
        }));
    }

    Ok(json!({ "revenue": shop::format_minor(revenue, &currency), "latest": latest }))
}

async fn online_users(viewer: &User) -> laravel::Result<Vec<User>> {
    let since = (laravel::now().timestamp() - ONLINE_MINUTES.minutes())
        .to_zoned_datetime(bookings::zone("UTC"))
        .datetime();
    let mut query = User::query().filter(User::last_seen_at.is_not_null() & User::last_seen_at.ge(since));
    if !viewer.is_developer().await? {
        query = query.filter(User::id.is_not_in(UserGuard::developer_ids().await?));
    }

    query.order_by(User::last_seen_at.desc()).limit(8).get().await
}

const TREND_DAYS: i64 = 7;

async fn trends(can_inbox: bool, shows_to_ship: bool, zone: TimeZone) -> laravel::Result<Value> {
    let end = viewer_clock::today(&zone);
    let start = end - (TREND_DAYS - 1).days();
    let window = Window::new(start, end, zone);
    let (from, until) = (window.from(), window.until());

    let pages = Page::query()
        .filter(Page::status.eq(ContentStatus::Published) & Page::published_at.ge(from) & Page::published_at.lt(until))
        .get()
        .await?;
    let records = Record::query()
        .filter(
            Record::status.eq(ContentStatus::Published)
                & Record::published_at.ge(from)
                & Record::published_at.lt(until),
        )
        .get()
        .await?;
    let published = pages
        .iter()
        .filter_map(|page| page.published_at)
        .chain(records.iter().filter_map(|record| record.published_at))
        .map(|at| (at, 1_u64));

    let messages = if can_inbox {
        let rows = Submission::query()
            .filter(Submission::created_at.ge(from) & Submission::created_at.lt(until))
            .get()
            .await?;
        Some(window.series(rows.iter().map(|row| (row.created_at, 1_u64))))
    } else {
        None
    };
    let (orders, uploads) = if shows_to_ship {
        let booked = Order::booked_order_ids().await?;
        let rows = Order::query()
            .filter(Order::status.is_in(PAID.to_vec()) & Order::paid_at.ge(from) & Order::paid_at.lt(until))
            .get()
            .await?;
        let paid = rows
            .iter()
            .filter(|order| !booked.contains(&order.id))
            .filter_map(|order| order.paid_at)
            .map(|at| (at, 1_u64));
        (Some(window.series(paid)), None)
    } else {
        let rows = Media::query()
            .filter(Media::created_at.ge(from) & Media::created_at.lt(until))
            .get()
            .await?;
        (
            None,
            Some(window.series(rows.iter().map(|media| (media.created_at, 1_u64)))),
        )
    };
    let views = visitor_stats::report(start, end).await?;

    Ok(json!({
        "published": window.series(published),
        "unread": messages,
        "orders": orders,
        "media": uploads,
        "online": views["series"],
    }))
}

async fn stats(viewer: User, can_inbox: bool, shows_to_ship: bool, zone: TimeZone) -> laravel::Result<Value> {
    let published =
        Record::query().filter(live::<Record>()).count().await? + Page::query().filter(live::<Page>()).count().await?;
    let (to_ship, media) = if shows_to_ship {
        (Some(Order::awaiting_fulfilment_count().await?), None)
    } else {
        (None, Some(storage().await?))
    };
    let online = online_users(&viewer).await?.len() + visitor_counter::online_now(ONLINE_MINUTES).await?;

    Ok(json!({
        "published": published,
        "unread": if can_inbox { Some(Submission::unread_count().await?) } else { None },
        "to_ship": to_ship,
        "media": media,
        "online": online,
        "trends": trends(can_inbox, shows_to_ship, zone).await?,
    }))
}

async fn storage() -> laravel::Result<Value> {
    let bytes: i64 = Media::query().sum(Media::size).await?.unwrap_or_default();

    Ok(json!({
        "count": Media::query().count().await?,
        "size": readable_size(u64::try_from(bytes).unwrap_or_default()),
    }))
}

async fn online_rows(viewer: User) -> laravel::Result<Vec<Value>> {
    let mut rows = Vec::new();
    for user in online_users(&viewer).await? {
        rows.push(json!({
            "id": user.id,
            "name": user.visible_name(Some(&viewer)).await?,
            "photo_url": photo_url(&user).await?,
            "last_seen_at": user.last_seen_at.map(|seen| format!("{seen}Z")),
        }));
    }

    Ok(rows)
}

async fn when_allowed<T, F>(allowed: bool, load: F) -> laravel::Result<Option<T>>
where
    F: Future<Output = laravel::Result<T>>,
{
    if allowed { load.await.map(Some) } else { Ok(None) }
}

pub async fn show(auth: Auth<User>, headers: HeaderMap) -> laravel::Result<InertiaPage> {
    let viewer = auth.user().await?.ok_or_else(|| laravel::abort(403))?;
    let settings = SiteSettings::current().await?;
    let order_zone = viewer_clock::zone(&headers);
    let stats_zone = order_zone.clone();
    let shows_inbox = Submission::inbox_in_use().await?;
    let can_inbox = shows_inbox && viewer.may("inbox.view").await?;
    let is_developer = viewer.may(DEVELOPER).await?;
    let can_activity = viewer.may("activity.view").await?;
    let can_users = viewer.may("users.view").await?;
    let shows_bookings =
        viewer.may("bookings.view").await? && (bookings::is_open().await? || Booking::has_any().await?);
    let shows_orders = viewer.may("orders.view").await? && (stripe::configured(&settings) || Order::has_any().await?);
    let shows_to_ship =
        shows_orders && (shop::is_open(&settings).await? || Order::awaiting_fulfilment_count().await? > 0);
    let can_edit_settings = viewer.may("settings.edit").await?;
    let mail_missing = can_edit_settings && !settings.mail_configured();
    let update_available = if can_edit_settings {
        crate::services::updates::available().await
    } else {
        None
    };

    let (stats_viewer, content_viewer, activity_viewer, online_viewer) =
        (viewer.clone(), viewer.clone(), viewer.clone(), viewer.clone());
    let (booking_settings, order_settings) = (settings.clone(), settings);

    Ok(inertia::render(
        "Dashboard",
        props! {
            name => viewer.name.clone(),
            mail_missing => mail_missing,
            update_available => update_available,
            can_dismiss => is_developer,
            shows => json!({
                "unread": can_inbox,
                "activity_log": can_activity,
                "messages": can_inbox,
                "messages_count": shows_inbox,
                "bookings": shows_bookings,
                "orders": shows_orders,
                "online_users": can_users,
            }),
            health => when_allowed(is_developer, health()).await?,
            tasks_stopped => if can_edit_settings && !is_developer { stopped_tasks().await? } else { None },
            can_pages => viewer.may("pages.view").await?,
            stats => inertia::defer(move || stats(stats_viewer, can_inbox, shows_to_ship, stats_zone)).group("summary"),
            content => inertia::defer(move || async move { content_stats(&content_viewer).await }).group("summary"),
            activity => inertia::defer(move || async move {
                if can_activity {
                    latest_activity(&activity_viewer).await
                } else {
                    Ok(serde_json::to_value(recent_edits(&activity_viewer).await?)?)
                }
            })
            .group("panels"),
            messages => inertia::defer(move || when_allowed(can_inbox, latest_messages())).group("panels"),
            bookings => inertia::defer(move || async move {
                when_allowed(shows_bookings, upcoming_bookings(&booking_settings)).await
            })
            .group("panels"),
            orders => inertia::defer(move || async move { when_allowed(shows_orders, orders(&order_settings, &order_zone)).await })
                .group("panels"),
            online_users => inertia::defer(move || when_allowed(can_users, online_rows(online_viewer))).group("panels"),
        },
    ))
}

pub async fn dismiss_failed_jobs(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, DEVELOPER).await?;
    system_health::dismiss_failed_jobs().await?;

    Ok(Redirect::back())
}
