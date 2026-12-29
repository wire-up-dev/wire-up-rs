use std::fmt;

use laravel::db::{self, col, values};
use laravel::mail::{self, Address, Mailable, Message};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::queue;
use laravel::time::ToSpan;
use laravel::view::{data, view};
use serde_json::{Value, json};

use crate::jobs::PostOrderToSlack;
use crate::localization::{self, t, t_with};
use crate::models::{BookingActor, BookingStatus, Order, OrderItem, OrderStatus, Record, User};
use crate::services::activity_log::{self, ActivityEvent};
use crate::services::booking_actions;
use crate::services::bookings::site_url;
use crate::services::mail_frame::{self, MailFrame};
use crate::services::page_cache;
use crate::services::prices;
use crate::services::shop::{self, CartLine};
use crate::services::site_forms;
use crate::services::site_settings::SiteSettings;
use crate::services::stripe;
use crate::services::submissions::{self, sender, slack_escape};
use crate::services::webhooks::{self, WebhookEvent};

pub const LAST_ORDER_KEY: &str = "last_order_id";
pub const RECONCILE_GRACE_MINUTES: i64 = 5;

#[derive(Debug)]
pub struct CheckoutRefused(pub String);

impl fmt::Display for CheckoutRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CheckoutRefused {}

async fn refuse(key: &str, replacements: &[(&str, &str)]) -> laravel::Error {
    CheckoutRefused(t_with(key, replacements).await).into()
}

pub fn refusal(error: &laravel::Error) -> Option<String> {
    error.downcast_ref::<CheckoutRefused>().map(|refused| refused.0.clone())
}

pub fn admin_url(order: &Order) -> String {
    format!("{}/admin/orders/{}", site_url(), order.id)
}

pub async fn checkout(session: &Session, user: Option<&User>) -> laravel::Result<String> {
    let lines = shop::lines(session).await?;
    if lines.is_empty() {
        return Err(refuse("Your cart is empty.", &[]).await);
    }
    let settings = SiteSettings::current().await?;
    let needs_shipping = lines.iter().any(|line| shop::needs_shipping(&line.record));
    if needs_shipping && shop::shipping_countries(&settings).is_empty() {
        return Err(refuse("Checkout is not available yet. Please try again later.", &[]).await);
    }

    let order = create_order(&lines, user).await?;
    let params = session_params(&order, &lines, needs_shipping, user, &settings).await?;
    let checkout = match stripe::create_checkout_session(&params).await {
        Ok(checkout) => checkout,
        Err(error) => {
            release(&order).await?;
            return Err(error);
        }
    };
    let session_id = checkout["id"].as_str().unwrap_or_default().to_owned();
    let mut order = order;
    update!(order {
        stripe_session_id: Some(session_id),
    })
    .await?;
    session.put(LAST_ORDER_KEY, order.id);

    Ok(checkout["url"].as_str().unwrap_or_default().to_owned())
}

pub async fn create_order(lines: &[CartLine], user: Option<&User>) -> laravel::Result<Order> {
    let settings = SiteSettings::current().await?;
    let currency = settings.currency().await?;
    let subtotal: i64 = lines.iter().map(|line| line.line_amount).sum();
    let reference = Order::new_reference().await?;
    let mut changed = Vec::new();
    let sold_out_before = any_sold_out(&lines.iter().map(|line| line.record.id).collect::<Vec<_>>()).await?;

    let created = db::transaction(async |_| {
        let order = create!(Order {
            reference: reference.clone(),
            status: OrderStatus::Pending,
            user_id: user.map(|user| user.id),
            email: user.map(|user| user.email.clone()),
            name: user.map(|user| user.name.clone()),
            currency: currency.clone(),
            subtotal_amount: subtotal,
            total_amount: subtotal,
            locale: localization::current_locale(),
            expires_at: Some((laravel::now() + Order::CHECKOUT_MINUTES.minutes()).timestamp()),
        })
        .await?;

        for line in lines {
            let record = &line.record;
            let reserved = if record.stock.is_some() { line.quantity } else { 0 };
            if reserved > 0 {
                let taken = Record::query()
                    .filter(Record::id.eq(record.id))
                    .filter(!Record::stock.is_null())
                    .filter(Record::stock.ge(reserved))
                    .update_values(values! { stock: col("stock") - i64::from(reserved) })
                    .await?;
                if taken == 0 {
                    let heading = record.display_heading().await?;
                    return Err(refuse(
                        ":item just sold out, so your cart has been updated.",
                        &[("item", &heading)],
                    )
                    .await);
                }
                changed.push(record.id);
            }
            let sku = record
                .data
                .as_ref()
                .and_then(|data| data.get("sku"))
                .and_then(Value::as_str)
                .filter(|sku| !sku.is_empty())
                .map(str::to_owned);
            create!(OrderItem {
                order_id: order.id,
                record_id: Some(record.id),
                name: record.display_heading().await?,
                sku,
                unit_amount: line.unit_amount,
                quantity: line.quantity,
                line_amount: line.line_amount,
                reserved_stock: reserved,
            })
            .await?;
        }

        Ok(order)
    })
    .await;

    if created.is_ok() && (sold_out_before || any_sold_out(&changed).await?) {
        page_cache::flush().await?;
    }

    created
}

async fn session_params(
    order: &Order,
    lines: &[CartLine],
    needs_shipping: bool,
    user: Option<&User>,
    settings: &SiteSettings,
) -> laravel::Result<Value> {
    let currency = order.currency.to_lowercase();
    let calculates_tax = shop::calculates_tax(settings);
    let tax_behavior = if shop::prices_include_tax(settings) {
        "inclusive"
    } else {
        "exclusive"
    };
    let mut line_items = Vec::new();
    for line in lines {
        let mut price_data = json!({
            "currency": currency,
            "unit_amount": line.unit_amount,
            "product_data": {
                "name": line.record.display_heading().await?,
                "metadata": { "record_id": line.record.id.to_string() },
            },
        });
        if calculates_tax {
            price_data["tax_behavior"] = json!(tax_behavior);
        }
        line_items.push(json!({ "quantity": line.quantity, "price_data": price_data }));
    }

    let mut params = json!({
        "mode": "payment",
        "line_items": line_items,
        "success_url": format!("{}?session_id={{CHECKOUT_SESSION_ID}}", absolute(&localization::url("/checkout/success").await)),
        "cancel_url": format!("{}?cancelled={}", absolute(&localization::url("/cart").await), order.reference),
        "client_reference_id": order.id.to_string(),
        "metadata": { "order_id": order.id.to_string(), "order_reference": order.reference },
        "expires_at": order.expires_at.map(|expires| expires.as_second()),
        "locale": "auto",
    });
    if let Some(user) = user {
        params["customer_email"] = json!(user.email);
    }
    if needs_shipping {
        params["shipping_address_collection"] = json!({ "allowed_countries": shop::shipping_countries(settings) });
        let mut options = Vec::new();
        for rate in shop::shipping_rates(settings) {
            let mut data = json!({
                "type": "fixed_amount",
                "display_name": rate.name,
                "fixed_amount": { "amount": shop::to_minor(settings, &rate.amount).await?, "currency": currency },
            });
            if calculates_tax {
                data["tax_behavior"] = json!(tax_behavior);
            }
            options.push(json!({ "shipping_rate_data": data }));
        }
        params["shipping_options"] = json!(options);
    }
    if calculates_tax {
        params["automatic_tax"] = json!({ "enabled": true });
    }

    Ok(params)
}

fn absolute(path: &str) -> String {
    format!("{}{path}", site_url())
}

async fn any_sold_out(record_ids: &[i64]) -> laravel::Result<bool> {
    if record_ids.is_empty() {
        return Ok(false);
    }

    Record::query()
        .filter(Record::id.is_in(record_ids.to_vec()))
        .filter(Record::stock.eq(0_u32))
        .exists()
        .await
}

async fn order_record_ids(order: &Order) -> laravel::Result<Vec<i64>> {
    Ok(order
        .line_items()
        .await?
        .iter()
        .filter_map(|item| item.record_id)
        .collect())
}

async fn restock_changes_listing(record_ids: &[i64], sold_out_before: bool) -> laravel::Result<bool> {
    Ok(!record_ids.is_empty() && (sold_out_before || any_sold_out(record_ids).await?))
}

pub async fn fulfil(session_id: &str) -> laravel::Result<Option<Order>> {
    let Some(order) = Order::query()
        .filter(Order::stripe_session_id.eq(session_id.to_owned()))
        .first()
        .await?
    else {
        return Ok(None);
    };
    let checkout = stripe::retrieve_checkout_session(session_id).await?;
    if checkout["status"] != "complete" {
        return Ok(Some(order));
    }
    let paid = matches!(
        checkout["payment_status"].as_str(),
        Some("paid" | "no_payment_required")
    );
    let sold_out_before = any_sold_out(&order_record_ids(&order).await?).await?;
    let mut restocked = Vec::new();

    let order = db::transaction(async |_| {
        let mut locked = Order::query().lock_for_update().find_or_fail(order.id).await?;
        if paid && locked.status.can_become_paid() {
            let oversold = locked.status == OrderStatus::Cancelled && reserve_again(&locked, &mut restocked).await?;
            let details = Details::from(&checkout);
            update!(locked {
                email: details.email,
                name: details.name,
                subtotal_amount: details.subtotal,
                shipping_amount: details.shipping,
                tax_amount: details.tax,
                discount_amount: details.discount,
                total_amount: details.total,
                shipping_address: details.shipping_address,
                shipping_method: details.shipping_method,
                stripe_payment_intent: details.payment_intent,
                status: OrderStatus::Paid,
                paid_at: Some(laravel::now().timestamp()),
                cancelled_at: None,
                oversold,
            })
            .await?;

            return Ok(locked);
        }
        if !paid && locked.status == OrderStatus::Pending {
            let details = Details::from(&checkout);
            update!(locked {
                email: details.email,
                name: details.name,
                subtotal_amount: details.subtotal,
                shipping_amount: details.shipping,
                tax_amount: details.tax,
                discount_amount: details.discount,
                total_amount: details.total,
                shipping_address: details.shipping_address,
                shipping_method: details.shipping_method,
                stripe_payment_intent: details.payment_intent,
                status: OrderStatus::Processing,
            })
            .await?;
        }

        Ok(locked)
    })
    .await?;

    if restock_changes_listing(&restocked, sold_out_before).await? {
        page_cache::flush().await?;
    }
    if order.paid_at.is_some() {
        follow_up(&order).await?;
    }

    Ok(Some(order))
}

async fn follow_up(order: &Order) -> laravel::Result<()> {
    let claimed = Order::query()
        .filter(Order::id.eq(order.id))
        .filter(Order::followed_up_at.is_null())
        .update()
        .followed_up_at(Some(laravel::now().timestamp()))
        .await?;
    if claimed == 0 {
        return Ok(());
    }

    let result = async {
        status_webhook(order, WebhookEvent::OrderPaid).await?;
        if !booking_actions::confirm_payment(order).await? {
            notify(order).await?;
        }

        Ok(())
    }
    .await;
    if result.is_err() {
        Order::query()
            .filter(Order::id.eq(order.id))
            .update()
            .followed_up_at(None::<laravel::time::Timestamp>)
            .await?;
    }

    result
}

struct Details {
    email: Option<String>,
    name: Option<String>,
    subtotal: i64,
    shipping: i64,
    tax: i64,
    discount: i64,
    total: i64,
    shipping_address: Option<Value>,
    shipping_method: Option<String>,
    payment_intent: Option<String>,
}

impl From<&Value> for Details {
    fn from(checkout: &Value) -> Self {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let amount = |value: &Value| value.as_i64().unwrap_or_default();
        let shipping = &checkout["collected_information"]["shipping_details"];

        Self {
            email: text(&checkout["customer_details"]["email"]),
            name: text(&checkout["customer_details"]["name"]),
            subtotal: amount(&checkout["amount_subtotal"]),
            shipping: amount(&checkout["total_details"]["amount_shipping"]),
            tax: amount(&checkout["total_details"]["amount_tax"]),
            discount: amount(&checkout["total_details"]["amount_discount"]),
            total: amount(&checkout["amount_total"]),
            shipping_address: shipping.is_object().then(|| shipping.clone()),
            shipping_method: text(&checkout["shipping_cost"]["shipping_rate"]["display_name"]),
            payment_intent: text(&checkout["payment_intent"]).or_else(|| text(&checkout["payment_intent"]["id"])),
        }
    }
}

async fn reserve_again(order: &Order, restocked: &mut Vec<i64>) -> laravel::Result<bool> {
    let mut oversold = false;
    for item in order.line_items().await? {
        let Some(record_id) = item.record_id else {
            continue;
        };
        let Some(record) = Record::find(record_id).await? else {
            continue;
        };
        if record.stock.is_none() {
            continue;
        }
        let taken = Record::query()
            .filter(Record::id.eq(record.id))
            .filter(Record::stock.ge(item.quantity))
            .update_values(values! { stock: col("stock") - i64::from(item.quantity) })
            .await?;
        if taken == 0 {
            Record::query()
                .filter(Record::id.eq(record.id))
                .update()
                .stock(Some(0_u32))
                .await?;
            oversold = true;
        }
        restocked.push(record.id);
    }

    Ok(oversold)
}

pub async fn release(order: &Order) -> laravel::Result<()> {
    let sold_out_before = any_sold_out(&order_record_ids(order).await?).await?;
    let mut restocked = Vec::new();
    let released = db::transaction(async |_| {
        let mut locked = Order::query().lock_for_update().find_or_fail(order.id).await?;
        if !locked.status.holds_stock() {
            return Ok(None);
        }
        booking_actions::release_hold(locked.id).await?;
        let items = OrderItem::query()
            .filter(OrderItem::order_id.eq(locked.id))
            .filter(OrderItem::reserved_stock.gt(0_u32))
            .filter(!OrderItem::record_id.is_null())
            .get()
            .await?;
        for (record_id, reserved_stock) in items
            .iter()
            .filter_map(|item| Some((item.record_id?, item.reserved_stock)))
        {
            Record::query()
                .filter(Record::id.eq(record_id))
                .filter(!Record::stock.is_null())
                .update_values(values! { stock: col("stock") + i64::from(reserved_stock) })
                .await?;
            restocked.push(record_id);
        }
        OrderItem::query()
            .filter(OrderItem::order_id.eq(locked.id))
            .update()
            .reserved_stock(0_u32)
            .await?;
        update!(locked {
            status: OrderStatus::Cancelled,
            cancelled_at: Some(laravel::now().timestamp()),
        })
        .await?;

        Ok(Some(locked))
    })
    .await?;

    let Some(released) = released else {
        return Ok(());
    };
    if restock_changes_listing(&restocked, sold_out_before).await? {
        page_cache::flush().await?;
    }

    status_webhook(&released, WebhookEvent::OrderCancelled).await
}

pub async fn cancel(order: &Order) -> laravel::Result<bool> {
    if order.status != OrderStatus::Pending {
        return Ok(false);
    }
    if let Some(session_id) = &order.stripe_session_id
        && stripe::expire_checkout_session(session_id).await.is_err()
    {
        fulfil(session_id).await?;
        let status = Order::query().find_or_fail(order.id).await?.status;

        return Ok(status == OrderStatus::Cancelled);
    }
    release(order).await?;
    activity_log::entry(ActivityEvent::OrderCancelled)
        .subject("order", order.id, &order.reference)
        .record()
        .await;

    Ok(true)
}

pub async fn mark_fulfilled(order: &Order) -> laravel::Result<bool> {
    if !order.can_be_fulfilled().await? {
        return Ok(false);
    }
    let mut fulfilled = order.clone();
    update!(fulfilled {
        status: OrderStatus::Fulfilled,
        fulfilled_at: Some(laravel::now().timestamp()),
    })
    .await?;
    activity_log::entry(ActivityEvent::OrderFulfilled)
        .subject("order", fulfilled.id, &fulfilled.reference)
        .record()
        .await;
    status_webhook(&fulfilled, WebhookEvent::OrderFulfilled).await?;

    Ok(true)
}

pub async fn mark_unfulfilled(order: &Order) -> laravel::Result<bool> {
    if order.status != OrderStatus::Fulfilled {
        return Ok(false);
    }
    let mut reopened = order.clone();
    update!(reopened {
        status: OrderStatus::Paid,
        fulfilled_at: None,
    })
    .await?;
    activity_log::entry(ActivityEvent::OrderReopened)
        .subject("order", reopened.id, &reopened.reference)
        .record()
        .await;

    Ok(true)
}

pub async fn issue_refund(order: &Order, amount: i64, restock: bool) -> laravel::Result<()> {
    let refundable = order.total_amount - order.refunded_amount;
    let Some(payment_intent) = order
        .stripe_payment_intent
        .as_deref()
        .filter(|_| order.status.can_be_refunded())
    else {
        return Err(refuse("This order cannot be refunded.", &[]).await);
    };
    if amount < 1 || amount > refundable {
        return Err(refuse("Enter an amount up to what is left to refund.", &[]).await);
    }

    stripe::refund(payment_intent, amount, order.refunded_amount).await?;

    let sold_out_before = any_sold_out(&order_record_ids(order).await?).await?;
    let mut restocked = Vec::new();
    let refunded = db::transaction(async |_| {
        let mut locked = Order::query().lock_for_update().find_or_fail(order.id).await?;
        let restocking = restock && locked.restocked_at.is_none();
        if restocking {
            for item in locked.line_items().await? {
                let Some(record_id) = item.record_id else {
                    continue;
                };
                let changed = Record::query()
                    .filter(Record::id.eq(record_id))
                    .filter(Record::stock.is_not_null())
                    .update_values(values! { stock: col("stock") + i64::from(item.quantity) })
                    .await?;
                if changed > 0 {
                    restocked.push(record_id);
                }
            }
        }
        let status = if amount == refundable {
            OrderStatus::Refunded
        } else {
            locked.status
        };
        let restocked_at = if restocking {
            Some(laravel::now().timestamp())
        } else {
            locked.restocked_at
        };
        update!(locked {
            refunded_amount: locked.refunded_amount + amount,
            status: status,
            restocked_at: restocked_at,
        })
        .await?;

        Ok(locked)
    })
    .await?;

    if restock_changes_listing(&restocked, sold_out_before).await? {
        page_cache::flush().await?;
    }
    activity_log::entry(ActivityEvent::OrderRefunded)
        .subject("order", refunded.id, &refunded.reference)
        .properties(json!({ "amount": amount, "currency": refunded.currency }))
        .record()
        .await;
    if refunded.status != order.status {
        status_webhook(&refunded, WebhookEvent::OrderRefunded).await?;
    }
    cancel_refunded_booking(&refunded).await?;

    Ok(())
}

pub async fn record_refund(
    payment_intent: &str,
    amount_refunded: i64,
    fully_refunded: bool,
) -> laravel::Result<Option<Order>> {
    let Some(mut order) = Order::query()
        .filter(Order::stripe_payment_intent.eq(Some(payment_intent.to_owned())))
        .first()
        .await?
    else {
        return Ok(None);
    };
    if !order.status.can_be_refunded() {
        return Ok(Some(order));
    }

    let previously_refunded = order.refunded_amount;
    let previous_status = order.status;
    let status = if fully_refunded {
        OrderStatus::Refunded
    } else {
        order.status
    };
    update!(order {
        refunded_amount: previously_refunded.max(amount_refunded),
        status: status,
    })
    .await?;
    if amount_refunded > previously_refunded {
        activity_log::entry(ActivityEvent::OrderRefunded)
            .subject("order", order.id, &order.reference)
            .properties(json!({ "amount": amount_refunded - previously_refunded, "currency": order.currency }))
            .record()
            .await;
    }
    if order.status != previous_status {
        status_webhook(&order, WebhookEvent::OrderRefunded).await?;
    }
    cancel_refunded_booking(&order).await?;

    Ok(Some(order))
}

pub async fn cancel_refunded_booking(order: &Order) -> laravel::Result<bool> {
    if order.status != OrderStatus::Refunded {
        return Ok(false);
    }
    let Some(booking) = order.booking().await? else {
        return Ok(false);
    };
    if booking.status != BookingStatus::Confirmed || booking.ends_at <= laravel::now().timestamp() {
        return Ok(false);
    }

    booking_actions::cancel(&booking, BookingActor::Owner).await
}

pub async fn release_unpaid(session: &Session) -> laravel::Result<()> {
    let Some(order_id) = session.get::<i64>(LAST_ORDER_KEY) else {
        return Ok(());
    };
    let Some(order) = Order::query()
        .filter(Order::id.eq(order_id))
        .filter(Order::status.eq(OrderStatus::Pending))
        .first()
        .await?
    else {
        return Ok(());
    };

    match cancel(&order).await {
        Err(error) if stripe::is_stripe_error(&error) => {
            laravel::report(error);
            Ok(())
        }
        other => other.map(|_| ()),
    }
}

pub struct Reconciled {
    pub checked: usize,
    pub unreachable: Vec<String>,
}

pub async fn reconcile() -> laravel::Result<Reconciled> {
    let mut result = Reconciled {
        checked: 0,
        unreachable: Vec::new(),
    };
    if !stripe::configured(&SiteSettings::current().await?) {
        return Ok(result);
    }
    let cutoff = (laravel::now() - RECONCILE_GRACE_MINUTES.minutes()).timestamp();
    let stale = Order::query()
        .filter(Order::status.eq(OrderStatus::Pending))
        .filter(Order::expires_at.lt(cutoff))
        .order_by(Order::id.asc())
        .get()
        .await?;

    for order in stale {
        result.checked += 1;
        let Some(session_id) = order.stripe_session_id.clone() else {
            release(&order).await?;
            continue;
        };
        match settle(&order, &session_id).await {
            Err(error) if stripe::is_stripe_error(&error) => result.unreachable.push(order.reference.clone()),
            other => other?,
        }
    }

    Ok(result)
}

async fn settle(order: &Order, session_id: &str) -> laravel::Result<()> {
    let checkout = stripe::retrieve_checkout_session(session_id).await?;
    match checkout["status"].as_str() {
        Some("complete") => {
            fulfil(session_id).await?;
        }
        Some("open") => {
            stripe::expire_checkout_session(session_id).await?;
            release(order).await?;
        }
        _ => release(order).await?,
    }

    Ok(())
}

pub async fn prune_abandoned() -> laravel::Result<u64> {
    let cutoff = (laravel::now() - Order::PRUNE_AFTER_DAYS.days()).timestamp();
    let abandoned = Order::query()
        .filter(Order::status.is_in(vec![OrderStatus::Pending, OrderStatus::Cancelled]))
        .filter(Order::paid_at.is_null())
        .filter(Order::created_at.lt(cutoff))
        .get()
        .await?;
    let mut deleted = 0;

    for order in abandoned {
        release(&order).await?;
        OrderItem::query()
            .filter(OrderItem::order_id.eq(order.id))
            .delete()
            .await?;
        Order::query().filter(Order::id.eq(order.id)).delete().await?;
        deleted += 1;
    }

    Ok(deleted)
}

async fn status_webhook(order: &Order, event: WebhookEvent) -> laravel::Result<()> {
    webhooks::dispatch(event, order_data(order).await?).await
}

fn atom(timestamp: Option<laravel::time::Timestamp>) -> Option<String> {
    timestamp.map(|timestamp| timestamp.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string())
}

pub async fn order_data(order: &Order) -> laravel::Result<Value> {
    let items: Vec<Value> = order
        .line_items()
        .await?
        .iter()
        .map(|item| {
            json!({
                "name": item.name,
                "sku": item.sku,
                "quantity": item.quantity,
                "unit_amount": item.unit_amount,
                "line_amount": item.line_amount,
            })
        })
        .collect();

    Ok(json!({
        "reference": order.reference,
        "status": order.status.value(),
        "currency": order.currency,
        "total": shop::format_minor(order.total_amount, &order.currency),
        "amounts": {
            "subtotal": order.subtotal_amount,
            "shipping": order.shipping_amount,
            "tax": order.tax_amount,
            "discount": order.discount_amount,
            "total": order.total_amount,
            "refunded": order.refunded_amount,
        },
        "customer": { "name": order.name, "email": order.email },
        "shipping_address": order.shipping_address,
        "shipping_method": order.shipping_method,
        "items": items,
        "paid_at": atom(order.paid_at),
        "fulfilled_at": atom(order.fulfilled_at),
        "cancelled_at": atom(order.cancelled_at),
        "created_at": atom(Some(order.created_at)),
        "admin_url": admin_url(order),
    }))
}

pub async fn notify(order: &Order) -> laravel::Result<()> {
    let settings = SiteSettings::current().await?;
    let owner = site_forms::recipients(&Value::Null, &settings);
    if !owner.is_empty() {
        let default_locale = localization::default_locale();
        let received = localization::with_locale(&default_locale, OrderReceived::new(order, owner, &settings)).await?;
        mail::queue(received).await?;
    }
    if submissions::slack_webhook_url(&settings).is_some() {
        queue::dispatch(PostOrderToSlack { order_id: order.id }).await?;
    }
    let email = order.email.as_deref().unwrap_or_default();
    if !email.is_empty() && settings.mail_configured() {
        let confirmation = localization::with_locale(&order.locale, OrderConfirmation::new(order, &settings)).await?;
        mail::queue(confirmation).await?;
    }

    Ok(())
}

async fn customer_label(order: &Order) -> String {
    match order.customer_label() {
        Some(label) => label,
        None => t("A guest").await,
    }
}

async fn received_subject(order: &Order) -> String {
    t_with("New order :reference", &[("reference", &order.reference)]).await
}

async fn mail_details(order: &Order, settings: &SiteSettings, with_total: bool) -> laravel::Result<Value> {
    let currency = &order.currency;
    let items: Vec<Value> = order
        .line_items()
        .await?
        .iter()
        .map(|item| {
            json!({
                "name": item.name,
                "quantity": item.quantity,
                "amount": prices::local(item.line_amount, currency),
            })
        })
        .collect();
    let mut totals = Vec::new();
    if order.shipping_amount > 0 {
        totals.push(json!({ "label": t("Shipping").await, "amount": prices::local(order.shipping_amount, currency), "strong": false }));
    }
    if order.tax_amount > 0 {
        totals.push(
            json!({ "label": t("Tax").await, "amount": prices::local(order.tax_amount, currency), "strong": false }),
        );
    }
    if with_total {
        totals.push(
            json!({ "label": t("Total").await, "amount": prices::local(order.total_amount, currency), "strong": true }),
        );
    }
    let address = order.shipping_address.as_ref().map(|address| {
        let lines: Vec<String> = address["address"]
            .as_object()
            .map(|parts| {
                parts
                    .values()
                    .filter_map(Value::as_str)
                    .filter(|part| !part.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();

        json!({ "name": address["name"].as_str().unwrap_or_default(), "lines": lines.join(", ") })
    });

    Ok(json!({
        "labels": { "item": t("Item").await, "quantity": t("Quantity").await, "amount": t("Amount").await },
        "items": items,
        "totals": totals,
        "address": address,
        "regards": t("Regards,").await,
        "brand": settings.brand_name(),
    }))
}

fn merge(mut details: Value, extra: Value) -> Value {
    for (key, value) in extra.as_object().into_iter().flatten() {
        details[key] = value.clone();
    }

    details
}

pub struct OrderConfirmation {
    recipient: String,
    from: Address,
    reply_to: Option<String>,
    subject: String,
    frame: MailFrame,
    data: Value,
}

impl OrderConfirmation {
    pub async fn new(order: &Order, settings: &SiteSettings) -> laravel::Result<Self> {
        let brand = settings.brand_name();
        let contact = settings.contact_email();
        let details = mail_details(order, settings, true).await?;

        Ok(Self {
            frame: mail_frame::current().await,
            recipient: order.email.clone().unwrap_or_default(),
            from: sender(settings),
            reply_to: (!contact.is_empty()).then_some(contact),
            subject: t_with(
                "Your :brand order :reference",
                &[("brand", &brand), ("reference", &order.reference)],
            )
            .await,
            data: merge(
                details,
                json!({
                    "heading": t("Thank you for your order").await,
                    "intro": t_with("Your order :reference is confirmed. Here is what you bought.", &[("reference", &order.reference)]).await,
                    "address_label": t("Shipping to").await,
                }),
            ),
        })
    }
}

impl Mailable for OrderConfirmation {
    fn build(&self) -> laravel::Result<Message> {
        let mut message = Message::new()
            .from(self.from.clone())
            .to(self.recipient.as_str())
            .subject(self.subject.clone())
            .view(view(
                "mail.order-confirmation",
                data! { frame => self.frame, details => self.data },
            ));
        if let Some(reply_to) = &self.reply_to {
            message = message.reply_to(reply_to.as_str());
        }

        Ok(message)
    }
}

pub struct OrderReceived {
    recipients: Vec<String>,
    from: Address,
    reply_to: Option<String>,
    subject: String,
    frame: MailFrame,
    data: Value,
}

impl OrderReceived {
    pub async fn new(order: &Order, recipients: Vec<String>, settings: &SiteSettings) -> laravel::Result<Self> {
        let total = prices::local(order.total_amount, &order.currency);
        let oversold = if order.oversold {
            t("This payment arrived after the checkout had expired and there was not enough stock left. Check your stock before you ship it.").await
        } else {
            String::new()
        };

        Ok(Self {
            frame: mail_frame::current().await,
            recipients,
            from: sender(settings),
            reply_to: order.email.clone().filter(|email| !email.is_empty()),
            subject: received_subject(order).await,
            data: merge(
                mail_details(order, settings, false).await?,
                json!({
                    "heading": received_subject(order).await,
                    "intro": t_with(":customer paid :total.", &[("customer", &customer_label(order).await), ("total", &total)]).await,
                    "oversold": oversold,
                    "address_label": t("Ship to").await,
                    "view_label": t("View order").await,
                    "view_url": admin_url(order),
                }),
            ),
        })
    }
}

impl Mailable for OrderReceived {
    fn build(&self) -> laravel::Result<Message> {
        let mut message = Message::new()
            .from(self.from.clone())
            .to(self.recipients.clone())
            .subject(self.subject.clone())
            .view(view(
                "mail.order-received",
                data! { frame => self.frame, details => self.data },
            ));
        if let Some(reply_to) = &self.reply_to {
            message = message.reply_to(reply_to.as_str());
        }

        Ok(message)
    }
}

pub async fn slack_payload(order: &Order) -> laravel::Result<Value> {
    let subject = received_subject(order).await;
    let total = shop::format_minor(order.total_amount, &order.currency);
    let items: Vec<String> = order
        .line_items()
        .await?
        .iter()
        .map(|item| format!("• {} × {}", slack_escape(&item.name), item.quantity))
        .collect();

    Ok(json!({
        "text": subject,
        "blocks": [
            { "type": "header", "text": { "type": "plain_text", "text": subject, "emoji": true } },
            {
                "type": "section",
                "text": {
                    "type": "mrkdwn",
                    "text": format!("*{}* · {}\n{}", slack_escape(&customer_label(order).await), total, items.join("\n")),
                },
            },
            {
                "type": "actions",
                "elements": [{
                    "type": "button",
                    "text": { "type": "plain_text", "text": t("View order").await, "emoji": true },
                    "url": admin_url(order),
                }],
            },
        ],
    }))
}
