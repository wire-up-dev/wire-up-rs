use laravel::db::Condition;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::Booking;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    #[default]
    Pending,
    Processing,
    Paid,
    Fulfilled,
    Cancelled,
    Refunded,
}

impl OrderStatus {
    pub const ALL: [Self; 6] = [
        Self::Pending,
        Self::Processing,
        Self::Paid,
        Self::Fulfilled,
        Self::Cancelled,
        Self::Refunded,
    ];

    pub fn value(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Paid => "paid",
            Self::Fulfilled => "fulfilled",
            Self::Cancelled => "cancelled",
            Self::Refunded => "refunded",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Not paid yet",
            Self::Processing => "Payment processing",
            Self::Paid => "Paid",
            Self::Fulfilled => "Fulfilled",
            Self::Cancelled => "Cancelled",
            Self::Refunded => "Refunded",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::Pending | Self::Processing => "amber",
            Self::Paid => "green",
            Self::Fulfilled => "blue",
            Self::Cancelled => "zinc",
            Self::Refunded => "red",
        }
    }

    pub fn holds_stock(self) -> bool {
        matches!(self, Self::Pending | Self::Processing)
    }

    pub fn can_become_paid(self) -> bool {
        matches!(self, Self::Pending | Self::Processing | Self::Cancelled)
    }

    pub fn can_be_refunded(self) -> bool {
        matches!(self, Self::Paid | Self::Fulfilled)
    }
}

#[model]
pub struct Order {
    pub id: i64,
    pub reference: String,
    pub status: OrderStatus,
    pub user_id: Option<i64>,
    pub email: Option<String>,
    pub name: Option<String>,
    pub currency: String,
    pub subtotal_amount: i64,
    #[default]
    pub shipping_amount: i64,
    #[default]
    pub tax_amount: i64,
    #[default]
    pub discount_amount: i64,
    pub total_amount: i64,
    #[default]
    pub refunded_amount: i64,
    pub shipping_address: Option<Value>,
    pub shipping_method: Option<String>,
    pub stripe_session_id: Option<String>,
    pub stripe_payment_intent: Option<String>,
    pub locale: String,
    #[default]
    pub oversold: bool,
    pub expires_at: Option<Timestamp>,
    pub paid_at: Option<Timestamp>,
    pub fulfilled_at: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
    pub restocked_at: Option<Timestamp>,
    pub followed_up_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub items: HasMany<OrderItem>,
}

impl Order {
    pub const PRUNE_AFTER_DAYS: i64 = 7;
    pub const CHECKOUT_MINUTES: i64 = 35;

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

    pub async fn line_items(&self) -> laravel::Result<Vec<OrderItem>> {
        OrderItem::query()
            .filter(OrderItem::order_id.eq(self.id))
            .order_by(OrderItem::id.asc())
            .get()
            .await
    }

    pub async fn has_any() -> laravel::Result<bool> {
        Self::query().exists().await
    }

    pub async fn booked_order_ids() -> laravel::Result<Vec<i64>> {
        Ok(Booking::query()
            .filter(Booking::order_id.is_not_null())
            .get()
            .await?
            .into_iter()
            .filter_map(|booking| booking.order_id)
            .collect())
    }

    pub async fn awaiting_fulfilment() -> laravel::Result<Condition> {
        let booked = Self::booked_order_ids().await?;
        let paid = Self::status.eq(OrderStatus::Paid);

        Ok(if booked.is_empty() {
            paid
        } else {
            paid & Self::id.is_not_in(booked)
        })
    }

    pub async fn awaiting_fulfilment_count() -> laravel::Result<u64> {
        Self::query().filter(Self::awaiting_fulfilment().await?).count().await
    }

    pub async fn booking(&self) -> laravel::Result<Option<Booking>> {
        Booking::query()
            .filter(Booking::order_id.eq(Some(self.id)))
            .first()
            .await
    }

    pub async fn can_be_fulfilled(&self) -> laravel::Result<bool> {
        Ok(self.status == OrderStatus::Paid && self.booking().await?.is_none())
    }

    pub fn can_be_refunded(&self) -> bool {
        self.status.can_be_refunded()
            && self
                .stripe_payment_intent
                .as_deref()
                .is_some_and(|payment| !payment.is_empty())
    }

    pub fn stripe_dashboard_url(&self, secret_key: &str) -> Option<String> {
        let payment_intent = self.stripe_payment_intent.as_deref()?;
        let mode = if secret_key.contains("_test_") { "test/" } else { "" };

        Some(format!("https://dashboard.stripe.com/{mode}payments/{payment_intent}"))
    }

    pub fn customer_label(&self) -> Option<String> {
        self.name
            .clone()
            .filter(|name| !name.trim().is_empty())
            .or_else(|| self.email.clone().filter(|email| !email.trim().is_empty()))
    }
}

#[model]
pub struct OrderItem {
    pub id: i64,
    pub order_id: i64,
    pub record_id: Option<i64>,
    pub name: String,
    pub sku: Option<String>,
    pub unit_amount: i64,
    pub quantity: u32,
    pub line_amount: i64,
    #[default]
    pub reserved_stock: u32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Order)]
pub struct OrderFactory;

impl OrderFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Order> {
        create!(Order {
            reference: laravel::str::random(8).to_uppercase(),
            status: OrderStatus::Pending,
            currency: "USD",
            subtotal_amount: 2000_i64,
            total_amount: 2000_i64,
            stripe_session_id: Some(format!("cs_test_{}", laravel::str::random(24))),
            locale: "en",
            expires_at: Some((laravel::now() + Order::CHECKOUT_MINUTES.minutes()).timestamp()),
        })
    }

    pub fn paid(self) -> Self {
        self.state(|order, _| {
            order
                .status(OrderStatus::Paid)
                .email(Some("buyer@example.com".to_owned()))
                .name(Some("Sam Buyer".to_owned()))
                .stripe_payment_intent(Some(format!("pi_{}", laravel::str::random(24))))
                .paid_at(Some(laravel::now().timestamp()))
        })
    }
}

#[factory(OrderItem)]
pub struct OrderItemFactory;

impl OrderItemFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<OrderItem> {
        create!(OrderItem {
            order_id: 0_i64,
            name: "Walnut desk lamp",
            unit_amount: 1000_i64,
            quantity: 2_u32,
            line_amount: 2000_i64,
        })
    }
}
