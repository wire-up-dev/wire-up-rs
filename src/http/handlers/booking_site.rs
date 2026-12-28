use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::ToSpan;
use laravel::validation::{InvalidInput, ValidRequest, Validate};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::blocks::BlockType;
use crate::http::handlers::site;
use crate::localization::{self, t, t_with};
use crate::models::behaviours::normalize_layout;
use crate::models::{Block, Booking, BookingActor, BookingStatus, Order, User};
use crate::services::booking_actions::{self, BookingDetails};
use crate::services::booking_block;
use crate::services::booking_calendar;
use crate::services::booking_picker::{self, MonthRequest};
use crate::services::bookings;
use crate::services::impersonation;
use crate::services::linked_blocks;
use crate::services::orders;
use crate::services::site_forms;
use crate::services::site_settings::SiteSettings;
use crate::services::site_view;
use crate::services::stripe;
use crate::services::turnstile;

pub const NOTICE: &str = "booking_notice";
const MAX_ATTEMPTS: u32 = 5;
const MAX_BOOKINGS_PER_EMAIL: u32 = 3;
const MAX_FREE_BOOKINGS_PER_ADDRESS: u32 = 10;

#[laravel::query]
pub struct MonthQuery {
    service: Option<i64>,
    month: Option<String>,
    timezone: Option<String>,
}

#[derive(Debug, Default, Deserialize, Validate)]
#[validate(anyone)]
pub struct BookingForm {
    service: Option<i64>,
    start: Option<String>,
    name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    notes: Option<String>,
    timezone: Option<String>,
    website: Option<String>,
    started: Option<String>,
    turnstile: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct MoveForm {
    start: Option<String>,
}

fn trimmed(value: Option<&String>) -> String {
    value.map(|value| value.trim().to_owned()).unwrap_or_default()
}

async fn refuse(field: &str, message: &str) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, t(message).await);

    errors.into()
}

async fn booking_block(block_id: i64) -> laravel::Result<Block> {
    linked_blocks::find(block_id)
        .await?
        .filter(|block| BlockType::from_value(&block.r#type) == Some(BlockType::Booking))
        .ok_or_else(|| laravel::abort(404))
}

pub async fn slots(Params(block_id): Params<i64>, Query(query): Query<MonthQuery>) -> laravel::Result<Json<Value>> {
    let block = booking_block(block_id).await?;
    let content = block.content.clone().unwrap_or_else(|| json!({}));
    let service = bookings::services(&booking_block::record_ids(&content))
        .await?
        .into_iter()
        .find(|record| Some(record.id) == query.service)
        .ok_or_else(|| laravel::abort(404))?;
    let charges = bookings::charges_on_booking(&service, &SiteSettings::current().await?);

    Ok(Json(
        booking_picker::month(MonthRequest {
            duration: bookings::duration(&service),
            month: query.month.as_deref(),
            timezone: query.timezone.as_deref(),
            ignore_booking_id: None,
            minimum_notice: if charges { bookings::HOLD_MINUTES } else { 0 },
        })
        .await?,
    ))
}

async fn detail_errors(form: &BookingForm, phone_mode: &str) -> InvalidInput {
    let mut errors = InvalidInput::new();
    let name = trimmed(form.name.as_ref());
    let email = trimmed(form.email.as_ref());
    let phone = trimmed(form.phone.as_ref());
    let notes = trimmed(form.notes.as_ref());
    let required = async |attribute: &str| {
        t_with(
            "The :attribute field is required.",
            &[("attribute", &t(attribute).await)],
        )
        .await
    };
    let too_long = async |attribute: &str, max: usize| {
        t_with(
            "The :attribute field must not be greater than :max characters.",
            &[("attribute", &t(attribute).await), ("max", &max.to_string())],
        )
        .await
    };

    if name.is_empty() {
        errors.add("name", required("name").await);
    } else if name.chars().count() > 120 {
        errors.add("name", too_long("name", 120).await);
    }
    if email.is_empty() {
        errors.add("email", required("email").await);
    } else if !site_forms::is_email(&email) {
        errors.add(
            "email",
            t_with(
                "The :attribute field must be a valid email address.",
                &[("attribute", &t("email").await)],
            )
            .await,
        );
    } else if email.chars().count() > 255 {
        errors.add("email", too_long("email", 255).await);
    }
    if phone_mode == "required" && phone.is_empty() {
        errors.add("phone", required("phone").await);
    } else if phone.chars().count() > 40 {
        errors.add("phone", too_long("phone", 40).await);
    }
    if notes.chars().count() > 2000 {
        errors.add("notes", too_long("notes", 2000).await);
    }

    errors
}

fn hashed(email: &str) -> String {
    hex::encode(Sha256::digest(email.to_lowercase().as_bytes()))
}

pub async fn book(Params(block_id): Params<i64>, auth: Auth<User>, request: Request) -> laravel::Result<Json<Value>> {
    let form: BookingForm = request.validate().await.map_err(laravel::Error::from)?;
    let block = booking_block(block_id).await?;
    let content = block.content.clone().unwrap_or_else(|| json!({}));
    let impersonating = request.session().is_ok_and(impersonation::active);

    if !trimmed(form.website.as_ref()).is_empty()
        || site_forms::filled_too_fast(form.started.as_deref())
        || impersonating
    {
        return Err(refuse("form", "Sorry, your booking could not be made. Please try again.").await);
    }

    let ip = request.ip().to_string();
    let attempts = Limit::per(MAX_ATTEMPTS, 10.minutes());
    let attempts_key = format!("booking:{}", request.ip_network());
    if rate_limit::check(&attempts_key, attempts).await?.is_err() {
        return Err(refuse("form", "Too many attempts. Please wait a moment and try again.").await);
    }
    rate_limit::hit(&attempts_key, attempts).await?;

    let settings = SiteSettings::current().await?;
    if !turnstile::verify(&settings, form.turnstile.as_deref().unwrap_or_default(), &ip).await {
        return Err(refuse("form", "Please confirm you’re human and try again.").await);
    }

    let phone_mode = booking_block::phone_mode(&content);
    let errors = detail_errors(&form, phone_mode).await;
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let service = bookings::services(&booking_block::record_ids(&content))
        .await?
        .into_iter()
        .find(|record| Some(record.id) == form.service);
    let start = form.start.as_deref().and_then(booking_picker::chosen_start);
    let (Some(service), Some(start)) = (service, start) else {
        return Err(refuse("time", "That time is no longer available.").await);
    };

    let charges = bookings::charges_on_booking(&service, &settings);
    let email = trimmed(form.email.as_ref()).to_lowercase();
    let per_email = Limit::per_hour(MAX_BOOKINGS_PER_EMAIL);
    let email_key = format!("booking-email:{}", hashed(&email));
    if !charges && rate_limit::check(&email_key, per_email).await?.is_err() {
        return Err(refuse(
            "form",
            "This email address has made several bookings in the last hour. Please try again later.",
        )
        .await);
    }
    let per_address = Limit::per_hour(MAX_FREE_BOOKINGS_PER_ADDRESS);
    let address_key = format!("booking-address:{}", request.ip_network());
    if !charges && rate_limit::check(&address_key, per_address).await?.is_err() {
        return Err(refuse(
            "form",
            "Too many bookings were made from here in the last hour. Please try again later.",
        )
        .await);
    }

    let session = request.session().ok();
    if charges && let Some(session) = &session {
        booking_actions::release_previous_hold(session).await;
    }

    let timezone = booking_picker::visitor_timezone(form.timezone.as_deref(), &settings);
    let optional = |value: Option<&String>| Some(trimmed(value)).filter(|value| !value.is_empty());
    let user = auth.user().await?;
    let booking = booking_actions::create(
        Some(&service),
        start,
        BookingDetails {
            name: optional(form.name.as_ref()),
            email: Some(email),
            phone: if phone_mode == "off" {
                None
            } else {
                optional(form.phone.as_ref())
            },
            notes: optional(form.notes.as_ref()),
            locale: Some(localization::current_locale()),
            timezone: Some(timezone.clone()),
            ..BookingDetails::default()
        },
        user.map(|user| user.id),
        BookingActor::Customer,
    )
    .await?;

    if booking.status == BookingStatus::PendingPayment {
        return match booking_actions::start_checkout(&booking, session).await {
            Ok(url) => Ok(Json(json!({ "redirect": url }))),
            Err(error) if stripe::is_stripe_error(&error) => {
                laravel::report(error);
                Err(refuse("form", "Payment is not available right now. Please try again later.").await)
            }
            Err(error) => Err(error),
        };
    }

    rate_limit::hit(&email_key, per_email).await?;
    rate_limit::hit(&address_key, per_address).await?;

    Ok(Json(json!({
        "when": bookings::format_time(booking.starts_at, &timezone, &localization::current_locale()).await,
        "manage_url": bookings::manage_url(&booking, &[]).await,
    })))
}

async fn managed(token: &str) -> laravel::Result<Booking> {
    let valid = (40..=64).contains(&token.len()) && token.chars().all(|character| character.is_ascii_alphanumeric());
    if !valid {
        return Err(laravel::abort(404));
    }

    Booking::query()
        .filter(Booking::manage_token.eq(token.to_owned()))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

#[laravel::query]
pub struct ManageQuery {
    session_id: Option<String>,
    cancelled: Option<String>,
}

async fn returned_from_checkout(booking: Booking, query: &ManageQuery) -> laravel::Result<Booking> {
    let order = match booking.order_id {
        Some(order_id) => Order::find(order_id).await?,
        None => None,
    };
    if let (Some(session_id), Some(order)) = (&query.session_id, &order)
        && order.stripe_session_id.as_ref() == Some(session_id)
        && let Err(error) = orders::fulfil(session_id).await
        && !stripe::is_stripe_error(&error)
    {
        return Err(error);
    }
    if query.cancelled.as_deref() == Some("1")
        && booking.status == BookingStatus::PendingPayment
        && let Err(error) = booking_actions::cancel(&booking, BookingActor::Customer).await
        && !stripe::is_stripe_error(&error)
    {
        return Err(error);
    }

    Booking::query().find_or_fail(booking.id).await
}

pub async fn manage(
    Params(token): Params<String>,
    Query(query): Query<ManageQuery>,
    auth: Auth<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Response> {
    let booking = returned_from_checkout(managed(&token).await?, &query).await?;
    let settings = SiteSettings::current().await?;
    let current = site::current_request(&auth, &request).await?;
    let site = site_view::build(normalize_layout(&Value::Null), &BTreeMap::new(), &current).await?;
    let locale = localization::current_locale();
    let can_change = bookings::can_change(&booking, &settings);
    let status = match booking.status {
        BookingStatus::PendingPayment => {
            "We are waiting for your payment to go through. This page updates once it does."
        }
        BookingStatus::Expired => "This booking was not paid, so the time was released.",
        BookingStatus::Cancelled => "This booking is cancelled.",
        BookingStatus::Confirmed => "Confirmed",
    };
    let base = format!("/booking/manage/{}", booking.manage_token);

    Ok(view(
        "site.booking-manage",
        data! {
            site => site,
            title => t("Your booking").await,
            booking_notice => session.pull::<String>(NOTICE).unwrap_or_default(),
            booking => json!({
                "service": booking.service_name,
                "when": format!(
                    "{} ({})",
                    bookings::format_time(booking.starts_at, &booking.timezone, &locale).await,
                    booking.timezone.replace('_', " ")
                ),
                "reference": t_with("Booking reference: :reference", &[("reference", &booking.reference)]).await,
                "status": t(status).await,
                "awaiting_payment": booking.status == BookingStatus::PendingPayment,
                "can_change": can_change,
                "too_close": !can_change && booking.status == BookingStatus::Confirmed,
                "cancel_url": localization::url(&format!("{base}/cancel")).await,
            }),
            props => json!({
                "slots_url": localization::url(&format!("{base}/slots")).await,
                "move_url": localization::url(&format!("{base}/move")).await,
                "timezone": booking.timezone,
                "site_timezone": bookings::BookingSettings(&settings).timezone(),
                "labels": booking_block::labels().await,
            }),
        },
    )
    .into_response())
}

pub async fn manage_slots(
    Params(token): Params<String>,
    Query(query): Query<MonthQuery>,
) -> laravel::Result<Json<Value>> {
    let booking = managed(&token).await?;
    if !bookings::can_change(&booking, &SiteSettings::current().await?) {
        return Err(laravel::abort(404));
    }

    Ok(Json(
        booking_picker::month(MonthRequest {
            duration: i64::from(booking.duration_minutes),
            month: query.month.as_deref(),
            timezone: query.timezone.as_deref(),
            ignore_booking_id: Some(booking.id),
            minimum_notice: 0,
        })
        .await?,
    ))
}

pub async fn move_booking(
    Params(token): Params<String>,
    session: Session,
    form: ValidRequest<MoveForm>,
) -> laravel::Result<Json<Value>> {
    let booking = managed(&token).await?;
    let start = form.start.as_deref().and_then(booking_picker::chosen_start);
    let (true, Some(start)) = (bookings::can_change(&booking, &SiteSettings::current().await?), start) else {
        return Err(refuse("time", "Pick a time first.").await);
    };

    booking_actions::reschedule(&booking, start, BookingActor::Customer).await?;
    session.flash(
        NOTICE,
        t("Your booking has moved. We have sent you the new details.").await,
    );

    Ok(Json(json!({ "moved": true })))
}

pub async fn cancel(Params(token): Params<String>, session: Session) -> laravel::Result<Redirect> {
    let booking = managed(&token).await?;
    let url = localization::url(&format!("/booking/manage/{}", booking.manage_token)).await;

    if bookings::can_change(&booking, &SiteSettings::current().await?)
        && booking_actions::cancel(&booking, BookingActor::Customer).await?
    {
        session.flash(
            NOTICE,
            t("Your booking is cancelled. We have sent you an email to confirm it.").await,
        );
    }

    Ok(Redirect::to(url))
}

pub async fn feed(Params(file): Params<String>) -> laravel::Result<Response> {
    let token = file.strip_suffix(".ics").unwrap_or_default();
    if !(40..=64).contains(&token.len()) || !token.chars().all(|character| character.is_ascii_alphanumeric()) {
        return Err(laravel::abort(404));
    }
    let settings = SiteSettings::current().await?;
    let expected = bookings::BookingSettings(&settings).feed_token();
    if expected.is_empty() || Sha256::digest(expected.as_bytes()) != Sha256::digest(token.as_bytes()) {
        return Err(laravel::abort(404));
    }

    let confirmed = Booking::query()
        .filter(Booking::status.eq(BookingStatus::Confirmed))
        .filter(Booking::starts_at.ge(laravel::now().timestamp() - 720.hours()))
        .order_by(Booking::starts_at.asc())
        .get()
        .await?;

    Ok(booking_calendar::feed(&confirmed, &settings.brand_name())
        .into_response()
        .with_header("content-type", "text/calendar; charset=utf-8")
        .with_header("cache-control", "private, max-age=300"))
}
