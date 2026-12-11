use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BookingStatus {
    PendingPayment,
    #[default]
    Confirmed,
    Cancelled,
    Expired,
}

impl BookingStatus {
    pub const ALL: [Self; 4] = [Self::PendingPayment, Self::Confirmed, Self::Cancelled, Self::Expired];

    pub fn value(self) -> &'static str {
        match self {
            Self::PendingPayment => "pending_payment",
            Self::Confirmed => "confirmed",
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PendingPayment => "Awaiting payment",
            Self::Confirmed => "Confirmed",
            Self::Cancelled => "Cancelled",
            Self::Expired => "Not paid",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::PendingPayment => "amber",
            Self::Confirmed => "green",
            Self::Cancelled | Self::Expired => "zinc",
        }
    }

    pub fn holds_time(self) -> bool {
        matches!(self, Self::PendingPayment | Self::Confirmed)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BookingActor {
    #[default]
    Customer,
    Owner,
    System,
}

#[model]
pub struct Booking {
    pub id: i64,
    pub reference: String,
    pub manage_token: String,
    pub status: BookingStatus,
    pub source: BookingActor,
    pub record_id: Option<i64>,
    pub service_name: String,
    pub duration_minutes: u32,
    #[default]
    pub buffer_minutes: u32,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub notes: Option<String>,
    pub locale: String,
    pub timezone: String,
    pub user_id: Option<i64>,
    pub order_id: Option<i64>,
    #[default]
    pub clashed: bool,
    #[default]
    pub sequence: u32,
    pub confirmed_at: Option<Timestamp>,
    pub reminded_at: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
    pub cancelled_by: Option<BookingActor>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Booking {
    pub const PRUNE_AFTER_DAYS: i64 = 7;

    pub async fn new_reference() -> laravel::Result<String> {
        loop {
            let reference = laravel::str::random(8).to_uppercase();
            if !Self::query()
                .filter(Self::reference.eq(reference.clone()))
                .exists()
                .await?
            {
                return Ok(reference);
            }
        }
    }

    pub fn new_manage_token() -> String {
        laravel::str::random(48)
    }

    pub async fn has_any() -> laravel::Result<bool> {
        Self::query().exists().await
    }

    pub fn label(&self) -> String {
        self.name
            .clone()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.service_name.clone())
    }

    pub const LATE_PAYMENT_MINUTES: i64 = 10;

    pub async fn may_still_be_paid(&self) -> bool {
        if self.status == BookingStatus::PendingPayment {
            return true;
        }

        let Some(order_id) = self.order_id.filter(|_| self.status == BookingStatus::Expired) else {
            return false;
        };

        crate::models::Order::find(order_id)
            .await
            .ok()
            .flatten()
            .and_then(|order| order.expires_at)
            .is_some_and(|expires_at| (expires_at + Self::LATE_PAYMENT_MINUTES.minutes()) > laravel::now().timestamp())
    }

    pub async fn can_be_deleted(&self) -> bool {
        (self.ends_at < laravel::now().timestamp()
            || matches!(self.status, BookingStatus::Cancelled | BookingStatus::Expired))
            && !self.may_still_be_paid().await
    }

    pub async fn claim_count(&self) -> laravel::Result<u64> {
        BookingClaim::query()
            .filter(BookingClaim::booking_id.eq(self.id))
            .count()
            .await
    }

    pub async fn prune() -> laravel::Result<u64> {
        Self::query()
            .filter(Self::status.eq(BookingStatus::Expired))
            .filter(Self::updated_at.lt(laravel::now() - Self::PRUNE_AFTER_DAYS.days()))
            .delete()
            .await
    }
}

#[model]
pub struct BookingClaim {
    pub id: i64,
    pub booking_id: i64,
    pub starts_at: Timestamp,
}

impl BookingClaim {
    pub const CELL_MINUTES: i64 = 5;

    pub fn cells_for(start: Timestamp, minutes: i64) -> Vec<Timestamp> {
        (0..minutes)
            .step_by(Self::CELL_MINUTES as usize)
            .map(|offset| start + offset.minutes())
            .collect()
    }
}

#[factory(Booking)]
pub struct BookingFactory;

impl BookingFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Booking> {
        let starts_at = default_start();

        create!(Booking {
            reference: laravel::str::random(8).to_uppercase(),
            manage_token: Booking::new_manage_token(),
            status: BookingStatus::Confirmed,
            source: BookingActor::Customer,
            service_name: "Coaching session",
            duration_minutes: 60_u32,
            starts_at: starts_at,
            ends_at: starts_at + 60.minutes(),
            name: Some("Ada Lovelace".to_owned()),
            email: Some("ada@example.com".to_owned()),
            locale: "en",
            timezone: "UTC",
            confirmed_at: Some(laravel::now()),
        })
    }

    pub fn starting(self, starts_at: Timestamp, minutes: u32) -> Self {
        self.state(move |booking, _| {
            booking
                .starts_at(starts_at)
                .ends_at(starts_at + i64::from(minutes).minutes())
                .duration_minutes(minutes)
        })
    }

    pub fn pending_payment(self) -> Self {
        self.state(|booking, _| {
            booking
                .status(BookingStatus::PendingPayment)
                .confirmed_at(None::<Timestamp>)
        })
    }

    pub fn cancelled(self) -> Self {
        self.state(|booking, _| {
            booking
                .status(BookingStatus::Cancelled)
                .cancelled_at(Some(laravel::now()))
                .cancelled_by(Some(BookingActor::Customer))
        })
    }
}

fn default_start() -> Timestamp {
    let day = laravel::now()
        .timestamp()
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC)
        .date()
        .checked_add(3.days())
        .unwrap_or_default();

    day.at(15, 0, 0, 0)
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC)
        .map(|zoned| zoned.timestamp())
        .unwrap_or_else(|_| laravel::now().timestamp())
}
