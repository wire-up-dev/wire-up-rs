use laravel::auth::Auth;
use laravel::db::{Builder, Condition};
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Value, json};

use crate::http::handlers::pages::PER_PAGE;
use crate::http::handlers::users::{authorize, toast};
use crate::localization::{self, t, t_with};
use crate::models::{Booking, BookingActor, BookingStatus, Order, Record, RecordType, User};
use crate::services::booking_actions::{self, BookingDetails};
use crate::services::bookings::{self, BookingSettings};
use crate::services::field_errors;
use crate::services::search_words::every_word;
use crate::services::site_forms;
use crate::services::site_settings::SiteSettings;
use crate::services::viewer_clock;

pub const INDEX: &str = "/admin/bookings";
const BLOCKED: &str = "blocked";

#[laravel::query]
pub struct BookingFilters {
    #[default]
    q: String,
    #[default]
    status: String,
    #[default]
    when: String,
}

#[laravel::query]
pub struct ShowQuery {
    #[default]
    r#move: String,
}

#[laravel::query]
pub struct DeleteQuery {
    #[default]
    from: String,
}

#[laravel::query]
pub struct TakenQuery {
    #[default]
    day: String,
    #[default]
    service: String,
    #[default]
    minutes: String,
    #[default]
    booking: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct AddBooking {
    #[serde(default)]
    service: Value,
    day: Option<String>,
    time: Option<String>,
    #[serde(default)]
    duration: Value,
    name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    notes: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct MoveBooking {
    day: Option<String>,
    time: Option<String>,
}

pub fn matching(search: &str) -> Condition {
    every_word(search, |word| {
        let pattern = format!("%{word}%");

        Booking::reference.like(pattern.clone())
            | Booking::email.like(pattern.clone())
            | Booking::name.like(pattern.clone())
            | Booking::service_name.like(pattern)
    })
}

fn status_filter(value: &str) -> Option<BookingStatus> {
    BookingStatus::ALL.into_iter().find(|status| status.value() == value)
}

fn bookings_query(filters: &BookingFilters) -> Builder<Booking> {
    let upcoming = filters.when != "past";
    let now = laravel::now().timestamp();
    let mut query = Booking::query();

    if let Some(status) = status_filter(&filters.status) {
        query = query.filter(Booking::status.eq(status));
    }
    let search = filters.q.trim();
    if !search.is_empty() {
        query = query.filter(matching(search));
    }

    if upcoming {
        query
            .filter(Booking::ends_at.ge(now))
            .order_by(Booking::starts_at.asc())
    } else {
        query
            .filter(Booking::ends_at.lt(now))
            .order_by(Booking::starts_at.desc())
    }
}

async fn status(booking: &Booking) -> Value {
    json!({
        "value": booking.status.value(),
        "label": t(booking.status.label()).await,
        "color": booking.status.color(),
    })
}

async fn find(id: i64) -> laravel::Result<Booking> {
    Booking::find(id).await?.ok_or_else(|| laravel::abort(404))
}

async fn services() -> laravel::Result<Vec<Record>> {
    let bookable: Vec<i64> = RecordType::query()
        .filter(RecordType::bookable.eq(true))
        .get()
        .await?
        .into_iter()
        .map(|record_type| record_type.id)
        .collect();
    if bookable.is_empty() {
        return Ok(Vec::new());
    }

    Record::query()
        .filter(Record::record_type_id.is_in(bookable))
        .order_by(Record::id.asc())
        .get()
        .await
}

fn upcoming(booking: &Booking) -> bool {
    booking.ends_at > laravel::now().timestamp()
}

fn optional(value: &str) -> Option<String> {
    let value = value.trim();

    (!value.is_empty()).then(|| value.to_owned())
}

fn parse_time(value: &str) -> Option<i64> {
    let (hours, minutes) = value.trim().split_once(':')?;
    if hours.len() != 2 || minutes.len() != 2 {
        return None;
    }
    let hours: i64 = hours.parse().ok()?;
    let minutes: i64 = minutes.parse().ok()?;

    ((0..24).contains(&hours) && (0..60).contains(&minutes)).then_some(hours * 60 + minutes)
}

fn parse_day(value: &str) -> Option<civil::Date> {
    let value = value.trim();

    value.parse().ok().filter(|_| value.len() == 10)
}

async fn start_from(errors: &mut InvalidInput, day: &str, time: &str, zone: &str) -> Option<laravel::time::Timestamp> {
    let date = parse_day(day);
    if date.is_none() {
        errors.add("day", t("Pick a day.").await);
    }
    let minute = parse_time(time);
    if minute.is_none() {
        errors.add("time", t("Pick a time.").await);
    }

    bookings::instant(date?, minute?, &bookings::zone(zone))
}

async fn too_long(errors: &mut InvalidInput, field: &str, label: &str, value: &str, max: usize) {
    if value.trim().chars().count() > max {
        errors.add(field, field_errors::too_long(&t(label).await, max).await);
    }
}

fn blocks_time(booking: &Booking) -> bool {
    booking.source == BookingActor::Owner && booking.record_id.is_none()
}

pub async fn index(auth: Auth<User>, Query(filters): Query<BookingFilters>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "bookings.view").await?;
    let settings = SiteSettings::current().await?;
    let rules = BookingSettings(&settings);
    let zone = rules.timezone();
    let paginator = bookings_query(&filters).paginate(PER_PAGE).await?.with_query_string();

    let order_ids: Vec<i64> = paginator
        .items()
        .iter()
        .filter_map(|booking| booking.order_id)
        .collect();
    let refundable: Vec<i64> = if order_ids.is_empty() {
        Vec::new()
    } else {
        Order::query()
            .filter(Order::id.is_in(order_ids))
            .get()
            .await?
            .into_iter()
            .filter(|order| order.can_be_refunded())
            .map(|order| order.id)
            .collect()
    };

    let mut rows = Vec::new();
    for booking in paginator.items() {
        rows.push(json!({
            "id": booking.id,
            "when": viewer_clock::booked(booking.starts_at, &zone),
            "name": booking.name.clone().filter(|name| !name.is_empty()),
            "blocked": blocks_time(booking),
            "email": booking.email.clone().filter(|email| !email.is_empty()),
            "service": booking.service_name,
            "status": status(booking).await,
            "clashed": booking.clashed,
            "refundable": booking.order_id.is_some_and(|id| refundable.contains(&id)),
            "confirmed": booking.status == BookingStatus::Confirmed,
            "upcoming": upcoming(booking),
            "can_delete": booking.can_be_deleted().await,
        }));
    }
    let mut list = serde_json::to_value(paginator.map(|booking| booking.id))?;
    list["data"] = Value::Array(rows);

    let mut statuses = Vec::new();
    for option in BookingStatus::ALL {
        statuses.push(json!({ "value": option.value(), "label": t(option.label()).await }));
    }
    let mut service_options = Vec::new();
    for record in services().await? {
        let title = record.display_heading().await?;
        service_options.push(json!({
            "id": record.id,
            "title": if title.is_empty() { t("Untitled").await } else { title },
        }));
    }

    Ok(inertia::render(
        "Bookings/Index",
        props! {
            bookings => list,
            filters => json!({
                "q": filters.q,
                "status": status_filter(&filters.status).map_or("", BookingStatus::value),
                "when": if filters.when == "past" { "past" } else { "upcoming" },
            }),
            statuses => statuses,
            services => service_options,
            timezone => zone,
            opens => rules.opening_times(),
            availability_set => rules.availability_is_set(),
            emails_customers => settings.mail_configured(),
            can => json!({
                "edit": viewer.may("bookings.edit").await?,
                "delete": viewer.may("bookings.delete").await?,
                "settings": viewer.may("settings.view").await?,
            }),
        },
    ))
}

pub async fn taken(auth: Auth<User>, Query(query): Query<TakenQuery>) -> laravel::Result<Json<Value>> {
    authorize(&auth, "bookings.edit").await?;
    let settings = SiteSettings::current().await?;
    let rules = BookingSettings(&settings);
    let moving = match query.booking.parse().ok() {
        Some(id) => Some(find(id).await?),
        None => None,
    };
    let (length, buffer) = if let Some(booking) = &moving {
        (i64::from(booking.duration_minutes), i64::from(booking.buffer_minutes))
    } else if let Ok(id) = query.service.parse::<i64>() {
        let service = services().await?.into_iter().find(|record| record.id == id);
        (service.as_ref().map_or(0, bookings::duration), rules.buffer())
    } else {
        (query.minutes.parse().unwrap_or_default(), rules.buffer())
    };
    let times = match parse_day(&query.day) {
        Some(day) if (5..=720).contains(&length) => {
            let ignore = moving.map(|booking| booking.id);
            bookings::taken_times(day, length + buffer, &rules.timezone(), ignore).await?
        }
        _ => Vec::new(),
    };

    Ok(Json(json!({ "times": times })))
}

pub async fn store(auth: Auth<User>, form: ValidRequest<AddBooking>) -> laravel::Result<Redirect> {
    authorize(&auth, "bookings.edit").await?;
    let settings = SiteSettings::current().await?;
    let zone = BookingSettings(&settings).timezone();
    let mut errors = InvalidInput::new();

    let service_id = match &form.service {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    };
    let service = match service_id {
        Some(id) => services().await?.into_iter().find(|record| record.id == id),
        None => None,
    };
    let blocking = form.service == json!(BLOCKED);
    if !blocking && service.is_none() {
        errors.add("service", t("Select a service.").await);
    }
    let start = start_from(
        &mut errors,
        form.day.as_deref().unwrap_or_default(),
        form.time.as_deref().unwrap_or_default(),
        &zone,
    )
    .await;
    let duration = match &form.duration {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    };
    if blocking {
        match duration {
            Some(minutes) if !(5..=720).contains(&minutes) => {
                errors.add("duration", t("Enter a length from 5 to 720 minutes.").await);
            }
            Some(minutes) if minutes % 5 != 0 => {
                errors.add("duration", t("Use steps of 5 minutes.").await);
            }
            Some(_) => {}
            None => {
                errors.add("duration", t("Enter a length in minutes.").await);
            }
        }
    }
    too_long(
        &mut errors,
        "name",
        "name",
        form.name.as_deref().unwrap_or_default(),
        120,
    )
    .await;
    let email = form.email.as_deref().unwrap_or_default().trim();
    if !email.is_empty() && !site_forms::is_email(email) {
        errors.add("email", field_errors::email(&t("email").await).await);
    }
    too_long(&mut errors, "email", "email", email, 255).await;
    too_long(
        &mut errors,
        "phone",
        "phone",
        form.phone.as_deref().unwrap_or_default(),
        40,
    )
    .await;
    too_long(
        &mut errors,
        "notes",
        "notes",
        form.notes.as_deref().unwrap_or_default(),
        2000,
    )
    .await;
    if start.is_none() && errors.is_empty() {
        errors.add(
            "time",
            t("That time doesn’t exist on that day because the clocks change.").await,
        );
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let booking = booking_actions::create(
        service.as_ref(),
        start.unwrap_or_default(),
        BookingDetails {
            name: optional(form.name.as_deref().unwrap_or_default()),
            email: optional(email),
            phone: optional(form.phone.as_deref().unwrap_or_default()),
            notes: optional(form.notes.as_deref().unwrap_or_default()),
            locale: Some(localization::default_locale()),
            timezone: Some(zone),
            duration: duration.unwrap_or_default(),
            ..BookingDetails::default()
        },
        None,
        BookingActor::Owner,
    )
    .await?;

    let mut message = toast(t("Booking added.").await, "success", None);
    message["link"] = json!({
        "label": t("View booking").await,
        "href": format!("/admin/bookings/{}", booking.id),
    });

    Ok(Redirect::back().with("toast", message))
}

pub async fn show(
    auth: Auth<User>,
    Params(id): Params<i64>,
    Query(query): Query<ShowQuery>,
) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "bookings.view").await?;
    let booking = find(id).await?;
    let settings = SiteSettings::current().await?;
    let zone = BookingSettings(&settings).timezone();
    let can_edit = viewer.may("bookings.edit").await?;
    let confirmed = booking.status == BookingStatus::Confirmed;
    let local = booking.starts_at.to_zoned_datetime(bookings::zone(&zone));
    let minutes = booking.duration_minutes.to_string();
    let length = if booking.duration_minutes == 1 {
        t("1 minute").await
    } else {
        t_with(":count minutes", &[("count", &minutes)]).await
    };
    let their_time = if booking.timezone == zone {
        None
    } else {
        Some(format!(
            "{} ({})",
            viewer_clock::booked(booking.starts_at, &booking.timezone),
            booking.timezone.replace('_', " ")
        ))
    };
    let order = match booking.order_id {
        Some(order_id) => Order::find(order_id).await?,
        None => None,
    };
    let order_link = match &order {
        Some(order) => Some(json!({
            "reference": order.reference,
            "url": if viewer.may("orders.view").await? { Some(format!("/admin/orders/{}", order.id)) } else { None },
            "refundable": order.can_be_refunded(),
        })),
        None => None,
    };
    let language = if localization::is_multilingual().await? {
        Some(booking.locale.to_uppercase())
    } else {
        None
    };

    Ok(inertia::render(
        "Bookings/Show",
        props! {
            booking => json!({
                "id": booking.id,
                "reference": booking.reference,
                "service": booking.service_name,
                "status": status(&booking).await,
                "clashed": booking.clashed,
                "when": viewer_clock::booked(booking.starts_at, &zone),
                "length": length,
                "timezone": zone.replace('_', " "),
                "their_time": their_time,
                "name": booking.name.clone().filter(|name| !name.is_empty()),
                "blocked": blocks_time(&booking),
                "email": booking.email.clone().filter(|email| !email.is_empty()),
                "phone": booking.phone.clone().filter(|phone| !phone.is_empty()),
                "notes": booking.notes.clone().filter(|notes| !notes.is_empty()),
                "by_staff": booking.source == BookingActor::Owner,
                "locale": language,
                "cancelled_at": booking.cancelled_at.map(|at| at.to_string()),
                "created_at": booking.created_at.to_string(),
                "confirmed": confirmed,
                "upcoming": upcoming(&booking),
                "can_delete": booking.can_be_deleted().await,
                "order": order_link,
            }),
            move_to => json!({
                "day": local.date().to_string(),
                "time": local.strftime("%H:%M").to_string(),
            }),
            emails_customers => settings.mail_configured(),
            open_move => query.r#move == "1" && confirmed && can_edit,
            can => json!({
                "edit": can_edit,
                "delete": viewer.may("bookings.delete").await?,
            }),
        },
    ))
}

pub async fn cancel(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "bookings.edit").await?;
    let Some(booking) = Booking::find(id).await? else {
        return Ok(Redirect::back());
    };

    if booking_actions::cancel(&booking, BookingActor::Owner).await? {
        return Ok(Redirect::back().with("toast", toast(t("Booking cancelled.").await, "success", None)));
    }

    Ok(Redirect::back())
}

pub async fn reschedule(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<MoveBooking>,
) -> laravel::Result<Redirect> {
    authorize(&auth, "bookings.edit").await?;
    let booking = find(id).await?;
    let settings = SiteSettings::current().await?;
    let zone = BookingSettings(&settings).timezone();
    let mut errors = InvalidInput::new();
    let start = start_from(
        &mut errors,
        form.day.as_deref().unwrap_or_default(),
        form.time.as_deref().unwrap_or_default(),
        &zone,
    )
    .await;
    if start.is_none() && errors.is_empty() {
        errors.add(
            "time",
            t("That time doesn’t exist on that day because the clocks change.").await,
        );
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    booking_actions::reschedule(&booking, start.unwrap_or_default(), BookingActor::Owner).await?;

    Ok(Redirect::back().with("toast", toast(t("Booking moved.").await, "success", None)))
}

pub async fn destroy(
    auth: Auth<User>,
    Params(id): Params<i64>,
    Query(query): Query<DeleteQuery>,
) -> laravel::Result<Redirect> {
    authorize(&auth, "bookings.delete").await?;
    let Some(booking) = Booking::find(id).await? else {
        return Ok(Redirect::back());
    };

    if booking_actions::delete(&booking).await? {
        let redirect = if query.from == "show" {
            Redirect::to(INDEX)
        } else {
            Redirect::back()
        };
        return Ok(redirect.with("toast", toast(t("Booking deleted.").await, "success", None)));
    }

    Ok(Redirect::back())
}
