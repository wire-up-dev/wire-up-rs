use laravel::db;
use laravel::model::create;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::InvalidInput;

use crate::localization::{self, t};
use crate::models::{Booking, BookingActor, BookingClaim, BookingStatus, Record};
use crate::services::activity_log::{self, ActivityEvent};
use crate::services::booking_messages::{self, Alert, Update};
use crate::services::bookings::{self, BookingSettings};
use crate::services::site_settings::SiteSettings;
use crate::services::webhooks::WebhookEvent;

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

    if duration <= 0 || !on_the_grid(start) {
        return Err(invalid("That time is no longer available.").await);
    }
    if !by_owner && !bookings::is_offered(duration, start, None, 0).await? {
        return Err(invalid("That time is no longer available.").await);
    }

    let settings = SiteSettings::current().await?;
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

    let booking = db::transaction(async |_| {
        let booking = create!(Booking {
            reference: reference.clone(),
            manage_token: Booking::new_manage_token(),
            status: BookingStatus::Confirmed,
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
            confirmed_at: Some(now),
            reminded_at: reminded_at(start, &settings),
        })
        .await?;
        insert_claims(&booking).await?;

        Ok(booking)
    })
    .await;
    let booking = match booking {
        Ok(booking) => booking,
        Err(error) => return Err(taken(error).await),
    };

    booking_messages::customer(&booking, Update::Confirmed).await?;
    booking_messages::webhook(&booking, WebhookEvent::BookingConfirmed).await?;
    if by_owner {
        record_activity(ActivityEvent::BookingCreated, &booking).await;
    } else {
        booking_messages::owner(&booking, Alert::New).await?;
    }

    Ok(booking)
}

pub async fn cancel(booking: &Booking, by: BookingActor) -> laravel::Result<bool> {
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
    if !booking.can_be_deleted() {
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
