use laravel::db;
use laravel::model::{create, update};
use laravel::session::Session;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::localization::{self, t};
use crate::models::{Booking, BookingActor, BookingClaim, BookingStatus, Order, OrderItem, OrderStatus, Record};
use crate::services::activity_log::{self, ActivityEvent};
use crate::services::booking_messages::{self, Alert, Update};
use crate::services::bookings::{self, BookingSettings};
use crate::services::site_settings::SiteSettings;
use crate::services::webhooks::WebhookEvent;
use crate::services::{orders, shop, stripe};

#[derive(Clone, Debug, Default)]
pub struct BookingDetails {
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub notes: Option<String>,
    pub locale: Option<String>,
    pub timezone: Option<String>,
    pub service_name: Option<String>,
    pub duration: i64,
}

async fn invalid(message: &str) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("time", t(message).await);

    errors.into()
}

fn on_the_grid(start: Timestamp) -> bool {
    start.as_second() % (BookingClaim::CELL_MINUTES * 60) == 0
}

fn reminded_at(start: Timestamp, settings: &SiteSettings) -> Option<Timestamp> {
    let hours = BookingSettings(settings).reminder_hours();
    let now = laravel::now().timestamp();

    (hours == 0 || start <= now + hours.hours()).then_some(now)
}

pub async fn claim(booking: &Booking) -> laravel::Result<()> {
    match db::transaction(async |_| insert_claims(booking).await).await {
        Ok(()) => Ok(()),
        Err(error) => Err(taken(error).await),
    }
}

async fn insert_claims(booking: &Booking) -> laravel::Result<()> {
    let minutes = i64::from(booking.duration_minutes + booking.buffer_minutes);
    for cell in BookingClaim::cells_for(booking.starts_at, minutes) {
        create!(BookingClaim {
            booking_id: booking.id,
            starts_at: cell,
        })
        .await?;
    }

    Ok(())
}

async fn taken(error: laravel::Error) -> laravel::Error {
    if db::is_unique_violation(&error) {
        invalid("That time was just taken. Please pick another.").await
    } else {
        error
    }
}

pub async fn create(
    service: Option<&Record>,
    start: Timestamp,
    details: BookingDetails,
    user_id: Option<i64>,
    source: BookingActor,
) -> laravel::Result<Booking> {
    let by_owner = source == BookingActor::Owner;
    let duration = service.map_or(details.duration, bookings::duration);
    let settings = SiteSettings::current().await?;
    let charges = !by_owner && service.is_some_and(|record| bookings::charges_on_booking(record, &settings));
    let notice = if charges { bookings::HOLD_MINUTES } else { 0 };

    if duration <= 0 || !on_the_grid(start) {
        return Err(invalid("That time is no longer available.").await);
    }
    if !by_owner && !bookings::is_offered(duration, start, None, notice).await? {
        return Err(invalid("That time is no longer available.").await);
    }

    let rules = BookingSettings(&settings);
    let service_name = match service {
        Some(record) => record.display_heading().await?,
        None => match details.service_name.filter(|name| !name.trim().is_empty()) {
            Some(name) => name,
            None => t("Busy").await,
        },
    };
    let reference = Booking::new_reference().await?;
    let email = details
        .email
        .map(|email| email.trim().to_lowercase())
        .filter(|email| !email.is_empty());
    let now = laravel::now().timestamp();
    let hold = match service.filter(|_| charges) {
        Some(record) => Some(Hold {
            reference: Order::new_reference().await?,
            currency: settings.currency().await?,
            amount: shop::to_minor(&settings, &bookings::price(record).unwrap_or_default()).await?,
            record_id: record.id,
        }),
        None => None,
    };

    let booking = db::transaction(async |_| {
        let mut booking = create!(Booking {
            reference: reference.clone(),
            manage_token: Booking::new_manage_token(),
            status: if charges {
                BookingStatus::PendingPayment
            } else {
                BookingStatus::Confirmed
            },
            source: source,
            record_id: service.map(|record| record.id),
            service_name: service_name.clone(),
            duration_minutes: duration as u32,
            buffer_minutes: rules.buffer() as u32,
            starts_at: start,
            ends_at: start + duration.minutes(),
            name: details.name.clone(),
            email: email.clone(),
            phone: details.phone.clone(),
            notes: details.notes.clone(),
            locale: details.locale.clone().unwrap_or_else(localization::current_locale),
            timezone: details.timezone.clone().unwrap_or_else(|| rules.timezone()),
            user_id: user_id,
            confirmed_at: (!charges).then_some(now),
            reminded_at: reminded_at(start, &settings),
        })
        .await?;
        insert_claims(&booking).await?;
        if let Some(hold) = &hold {
            let order_id = hold_order(&booking, hold).await?;
            update!(booking {
                order_id: Some(order_id)
            })
            .await?;
        }

        Ok(booking)
    })
    .await;
    let booking = match booking {
        Ok(booking) => booking,
        Err(error) => return Err(taken(error).await),
    };
    if booking.status != BookingStatus::Confirmed {
        return Ok(booking);
    }

    booking_messages::customer(&booking, Update::Confirmed).await?;
    booking_messages::webhook(&booking, WebhookEvent::BookingConfirmed).await?;
    if by_owner {
        record_activity(ActivityEvent::BookingCreated, &booking).await;
    } else {
        booking_messages::owner(&booking, Alert::New).await?;
    }

    Ok(booking)
}

struct Hold {
    reference: String,
    currency: String,
    amount: i64,
    record_id: i64,
}

async fn hold_order(booking: &Booking, hold: &Hold) -> laravel::Result<i64> {
    let order = create!(Order {
        reference: hold.reference.clone(),
        status: OrderStatus::Pending,
        user_id: booking.user_id,
        email: booking.email.clone(),
        name: booking.name.clone(),
        currency: hold.currency.clone(),
        subtotal_amount: hold.amount,
        total_amount: hold.amount,
        locale: booking.locale.clone(),
        expires_at: Some((laravel::now() + bookings::HOLD_MINUTES.minutes()).timestamp()),
    })
    .await?;
    create!(OrderItem {
        order_id: order.id,
        record_id: Some(hold.record_id),
        name: booking.service_name.clone(),
        sku: None,
        unit_amount: hold.amount,
        quantity: 1_u32,
        line_amount: hold.amount,
        reserved_stock: 0_u32,
    })
    .await?;

    Ok(order.id)
}

pub const HOLD_SESSION_KEY: &str = "booking_hold";

pub async fn start_checkout(booking: &Booking, session: Option<&Session>) -> laravel::Result<String> {
    let order = match booking.order_id {
        Some(order_id) => Order::find(order_id).await?,
        None => None,
    }
    .ok_or_else(|| laravel::abort(404))?;
    let settings = SiteSettings::current().await?;
    let calculates_tax = shop::calculates_tax(&settings);
    let when = bookings::format_time(booking.starts_at, &booking.timezone, &booking.locale).await;
    let manage = bookings::manage_url(booking, &[]).await;
    let mut price_data = json!({
        "currency": order.currency.to_lowercase(),
        "unit_amount": order.total_amount,
        "product_data": {
            "name": format!("{} · {when}", booking.service_name),
            "metadata": { "record_id": booking.record_id.map(|id| id.to_string()).unwrap_or_default() },
        },
    });
    if calculates_tax {
        price_data["tax_behavior"] = json!(if shop::prices_include_tax(&settings) {
            "inclusive"
        } else {
            "exclusive"
        });
    }
    let mut params = json!({
        "mode": "payment",
        "payment_method_types": ["card"],
        "line_items": [{ "quantity": 1, "price_data": price_data }],
        "success_url": format!("{manage}?session_id={{CHECKOUT_SESSION_ID}}"),
        "cancel_url": bookings::manage_url(booking, &[("cancelled", "1")]).await,
        "client_reference_id": order.id.to_string(),
        "metadata": {
            "order_id": order.id.to_string(),
            "order_reference": order.reference,
            "booking_reference": booking.reference,
        },
        "locale": "auto",
    });
    if let Some(email) = &booking.email {
        params["customer_email"] = json!(email);
    }
    if let Some(expires_at) = order.expires_at {
        params["expires_at"] = json!(expires_at.as_second());
    }
    if calculates_tax {
        params["automatic_tax"] = json!({ "enabled": true });
    }

    let checkout = match stripe::create_checkout_session(&params).await {
        Ok(checkout) => checkout,
        Err(error) => {
            orders::release(&order).await?;
            return Err(error);
        }
    };
    let session_id = checkout["id"].as_str().unwrap_or_default().to_owned();
    Order::query()
        .filter(Order::id.eq(order.id))
        .update()
        .stripe_session_id(Some(session_id))
        .await?;
    if let Some(session) = session {
        session.put(HOLD_SESSION_KEY, booking.id);
    }

    Ok(checkout["url"].as_str().unwrap_or_default().to_owned())
}

pub async fn release_previous_hold(session: &Session) {
    let Some(booking_id) = session.pull::<i64>(HOLD_SESSION_KEY) else {
        return;
    };
    let order = match Booking::find(booking_id).await {
        Ok(Some(booking)) if booking.status == BookingStatus::PendingPayment => match booking.order_id {
            Some(order_id) => Order::find(order_id).await.ok().flatten(),
            None => None,
        },
        _ => None,
    };
    if let Some(order) = order
        && let Err(error) = orders::cancel(&order).await
    {
        laravel::report(error);
    }
}

pub async fn release_hold(order_id: i64) -> laravel::Result<()> {
    let Some(booking) = Booking::query()
        .filter(Booking::order_id.eq(Some(order_id)))
        .filter(Booking::status.eq(BookingStatus::PendingPayment))
        .first()
        .await?
    else {
        return Ok(());
    };
    BookingClaim::query()
        .filter(BookingClaim::booking_id.eq(booking.id))
        .delete()
        .await?;
    Booking::query()
        .filter(Booking::id.eq(booking.id))
        .update()
        .status(BookingStatus::Expired)
        .cancelled_at(Some(laravel::now().timestamp()))
        .cancelled_by(Some(BookingActor::System))
        .updated_at(laravel::now().timestamp())
        .await?;

    Ok(())
}

pub async fn confirm_payment(order: &Order) -> laravel::Result<bool> {
    let Some(booking) = Booking::query()
        .filter(Booking::order_id.eq(Some(order.id)))
        .first()
        .await?
    else {
        return Ok(false);
    };
    if !matches!(booking.status, BookingStatus::PendingPayment | BookingStatus::Expired) {
        return Ok(true);
    }

    let mut clashed = false;
    if booking.status == BookingStatus::Expired && claim(&booking).await.is_err() {
        clashed = true;
    }
    let updated = Booking::query()
        .filter(Booking::id.eq(booking.id))
        .filter(Booking::status.is_in(vec![BookingStatus::PendingPayment, BookingStatus::Expired]))
        .update()
        .status(BookingStatus::Confirmed)
        .confirmed_at(Some(laravel::now().timestamp()))
        .cancelled_at(None::<Timestamp>)
        .cancelled_by(None::<BookingActor>)
        .clashed(clashed)
        .updated_at(laravel::now().timestamp())
        .await?;
    if updated == 0 {
        return Ok(true);
    }
    let booking = Booking::query().find_or_fail(booking.id).await?;

    booking_messages::webhook(&booking, WebhookEvent::BookingConfirmed).await?;
    if clashed {
        booking_messages::owner(&booking, Alert::Clashed).await?;
        return Ok(true);
    }
    booking_messages::customer(&booking, Update::Confirmed).await?;
    booking_messages::owner(&booking, Alert::New).await?;

    Ok(true)
}

pub async fn cancel(booking: &Booking, by: BookingActor) -> laravel::Result<bool> {
    if booking.status == BookingStatus::PendingPayment
        && let Some(order_id) = booking.order_id
        && let Some(order) = Order::find(order_id).await?
    {
        orders::cancel(&order).await?;
        let status = Booking::query().find_or_fail(booking.id).await?.status;

        return Ok(status == BookingStatus::Expired);
    }
    if !booking.status.holds_time() {
        return Ok(false);
    }

    let cancelled = db::transaction(async |_| {
        let updated = Booking::query()
            .filter(Booking::id.eq(booking.id))
            .filter(Booking::status.is_in(vec![BookingStatus::PendingPayment, BookingStatus::Confirmed]))
            .update()
            .status(BookingStatus::Cancelled)
            .cancelled_at(Some(laravel::now().timestamp()))
            .cancelled_by(Some(by))
            .clashed(false)
            .sequence(booking.sequence + 1)
            .updated_at(laravel::now().timestamp())
            .await?;
        if updated == 0 {
            return Ok(false);
        }
        BookingClaim::query()
            .filter(BookingClaim::booking_id.eq(booking.id))
            .delete()
            .await?;

        Ok(true)
    })
    .await?;
    if !cancelled {
        return Ok(false);
    }

    let Some(booking) = Booking::find(booking.id).await? else {
        return Ok(true);
    };
    booking_messages::customer(&booking, Update::Cancelled).await?;
    booking_messages::webhook(&booking, WebhookEvent::BookingCancelled).await?;
    if by == BookingActor::Owner {
        record_activity(ActivityEvent::BookingCancelled, &booking).await;
    } else {
        booking_messages::owner(&booking, Alert::Cancelled).await?;
    }

    Ok(true)
}

pub async fn reschedule(booking: &Booking, start: Timestamp, by: BookingActor) -> laravel::Result<Booking> {
    if booking.status != BookingStatus::Confirmed || !on_the_grid(start) {
        return Err(invalid("This booking can no longer be moved.").await);
    }
    let duration = i64::from(booking.duration_minutes);
    if by == BookingActor::Customer && !bookings::is_offered(duration, start, Some(booking.id), 0).await? {
        return Err(invalid("That time is no longer available.").await);
    }

    let settings = SiteSettings::current().await?;
    let moved = db::transaction(async |_| {
        let updated = Booking::query()
            .filter(Booking::id.eq(booking.id))
            .filter(Booking::status.eq(BookingStatus::Confirmed))
            .filter(Booking::sequence.eq(booking.sequence))
            .update()
            .starts_at(start)
            .ends_at(start + duration.minutes())
            .clashed(false)
            .sequence(booking.sequence + 1)
            .reminded_at(reminded_at(start, &settings))
            .updated_at(laravel::now().timestamp())
            .await?;
        if updated == 0 {
            return Ok(None);
        }
        BookingClaim::query()
            .filter(BookingClaim::booking_id.eq(booking.id))
            .delete()
            .await?;
        let moved = Booking::find(booking.id).await?;
        if let Some(moved) = &moved {
            insert_claims(moved).await?;
        }

        Ok(moved)
    })
    .await;
    let booking = match moved {
        Ok(Some(booking)) => booking,
        Ok(None) => return Err(invalid("This booking can no longer be moved.").await),
        Err(error) => return Err(taken(error).await),
    };

    booking_messages::customer(&booking, Update::Rescheduled).await?;
    booking_messages::webhook(&booking, WebhookEvent::BookingRescheduled).await?;
    if by == BookingActor::Owner {
        record_activity(ActivityEvent::BookingRescheduled, &booking).await;
    } else {
        booking_messages::owner(&booking, Alert::Rescheduled).await?;
    }

    Ok(booking)
}

pub async fn delete(booking: &Booking) -> laravel::Result<bool> {
    if !booking.can_be_deleted().await {
        return Ok(false);
    }
    BookingClaim::query()
        .filter(BookingClaim::booking_id.eq(booking.id))
        .delete()
        .await?;
    Booking::query().filter(Booking::id.eq(booking.id)).delete().await?;
    record_activity(ActivityEvent::BookingDeleted, booking).await;

    Ok(true)
}

pub async fn send_reminder(booking: &Booking) -> laravel::Result<bool> {
    let marked = Booking::query()
        .filter(Booking::id.eq(booking.id))
        .filter(Booking::status.eq(BookingStatus::Confirmed))
        .filter(Booking::reminded_at.is_null())
        .update()
        .reminded_at(Some(laravel::now().timestamp()))
        .await?;
    if marked == 0 {
        return Ok(false);
    }
    booking_messages::customer(booking, Update::Reminder).await?;

    Ok(true)
}

pub async fn release_lapsed_holds() -> laravel::Result<usize> {
    if stripe::configured(&SiteSettings::current().await?) {
        return Ok(0);
    }
    let booked = Order::booked_order_ids().await?;
    let lapsed = Order::query()
        .filter(Order::status.eq(OrderStatus::Pending))
        .filter(Order::expires_at.lt(Some((laravel::now() - 5.minutes()).timestamp())))
        .filter(Order::id.is_in(booked))
        .get()
        .await?;
    for order in &lapsed {
        orders::release(order).await?;
    }

    Ok(lapsed.len())
}

pub async fn send_due_reminders() -> laravel::Result<usize> {
    let settings = SiteSettings::current().await?;
    let hours = BookingSettings(&settings).reminder_hours();
    if hours == 0 {
        return Ok(0);
    }
    let now = laravel::now().timestamp();
    let due = Booking::query()
        .filter(Booking::status.eq(BookingStatus::Confirmed))
        .filter(Booking::clashed.eq(false))
        .filter(Booking::reminded_at.is_null())
        .filter(Booking::email.is_not_null())
        .filter(Booking::starts_at.ge(now))
        .filter(Booking::starts_at.le(now + hours.hours()))
        .get()
        .await?;
    let mut sent = 0;
    for booking in &due {
        if send_reminder(booking).await? {
            sent += 1;
        }
    }

    Ok(sent)
}

async fn record_activity(event: ActivityEvent, booking: &Booking) {
    activity_log::entry(event)
        .subject("booking", booking.id, &booking.reference)
        .record()
        .await;
}
