use std::collections::HashMap;

use laravel::auth::Auth;
use laravel::db::{Builder, Condition};
use laravel::http::Download;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::str::Str;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::content_list::{counted, sort_direction};
use crate::http::handlers::pages::{BulkAction, PER_PAGE};
use crate::http::handlers::users::{authorize, toast};
use crate::localization::{t, t_with};
use crate::models::{BookingStatus, Order, OrderItem, OrderStatus, Record, RecordType, User};
use crate::services::bookings::BookingSettings;
use crate::services::search_words::every_word;
use crate::services::site_settings::{SiteSettings, currency_for};
use crate::services::{csv_export, orders, shop, stripe, viewer_clock};

pub const INDEX: &str = "/admin/orders";
const TO_SHIP: &str = "to_ship";

#[laravel::query]
pub struct OrderFilters {
    #[default]
    q: String,
    #[default]
    status: String,
    #[default]
    sort: String,
    #[default]
    direction: String,
}

#[laravel::query]
pub struct ShowQuery {
    #[default]
    refund: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct RefundForm {
    #[serde(default)]
    amount: Value,
    #[serde(default)]
    restock: bool,
}

fn status_filter(value: &str) -> Option<OrderStatus> {
    OrderStatus::ALL.into_iter().find(|status| status.value() == value)
}

fn chosen_status(value: &str) -> &'static str {
    if value == TO_SHIP {
        return TO_SHIP;
    }

    status_filter(value).map_or("", OrderStatus::value)
}

pub fn matching(search: &str) -> Condition {
    every_word(search, |word| {
        let pattern = format!("%{word}%");

        Order::reference.like(pattern.clone()) | Order::email.like(pattern.clone()) | Order::name.like(pattern)
    })
}

fn sort_column(sort: &str) -> &'static str {
    match sort {
        "reference" => "reference",
        "total_amount" => "total_amount",
        _ => "created_at",
    }
}

async fn orders_query(filters: &OrderFilters) -> laravel::Result<Builder<Order>> {
    let mut query = Order::query();

    if let Some(status) = status_filter(&filters.status) {
        query = query.filter(Order::status.eq(status));
    } else if filters.status == TO_SHIP {
        query = query.filter(Order::awaiting_fulfilment().await?);
    }
    let search = filters.q.trim();
    if !search.is_empty() {
        query = query.filter(matching(search));
    }

    let ascending = sort_direction(&filters.direction) == "asc";
    Ok(match (sort_column(&filters.sort), ascending) {
        ("reference", true) => query.order_by(Order::reference.asc()),
        ("reference", false) => query.order_by(Order::reference.desc()),
        ("total_amount", true) => query.order_by(Order::total_amount.asc()),
        ("total_amount", false) => query.order_by(Order::total_amount.desc()),
        (_, true) => query.order_by(Order::created_at.asc()),
        _ => query.order_by(Order::created_at.desc()),
    })
}

async fn status(order: &Order) -> Value {
    json!({
        "value": order.status.value(),
        "label": t(order.status.label()).await,
        "color": order.status.color(),
    })
}

async fn find(id: i64) -> laravel::Result<Order> {
    Order::find(id).await?.ok_or_else(|| laravel::abort(404))
}

fn address_parts(order: &Order) -> (Option<String>, Vec<String>) {
    let Some(shipping) = order.shipping_address.as_ref().filter(|shipping| shipping.is_object()) else {
        return (None, Vec::new());
    };
    let address = &shipping["address"];
    let text = |key: &str| {
        address[key]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    let locality = ["city", "state", "postal_code"]
        .into_iter()
        .filter_map(text)
        .collect::<Vec<_>>()
        .join(" ");
    let lines = [text("line1"), text("line2"), Some(locality), text("country")]
        .into_iter()
        .flatten()
        .filter(|line| !line.is_empty())
        .collect();
    let name = shipping["name"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned);

    (name, lines)
}

fn address_line(order: &Order) -> String {
    let (name, lines) = address_parts(order);

    name.into_iter().chain(lines).collect::<Vec<_>>().join(", ")
}

async fn has_tracked_stock(order: &Order) -> laravel::Result<bool> {
    let record_ids: Vec<i64> = order
        .line_items()
        .await?
        .into_iter()
        .filter_map(|item| item.record_id)
        .collect();
    if record_ids.is_empty() {
        return Ok(false);
    }

    Record::query()
        .filter(Record::id.is_in(record_ids))
        .filter(Record::stock.is_not_null())
        .exists()
        .await
}

async fn item_urls(items: &[OrderItem], viewer: &User) -> laravel::Result<HashMap<i64, String>> {
    let ids: Vec<i64> = items.iter().filter_map(|item| item.record_id).collect();
    let records = Record::query().filter(Record::id.is_in(ids)).get().await?;
    let mut urls = HashMap::new();
    for record_type in RecordType::query().get().await? {
        if viewer.may(&format!("records.{}.edit", record_type.key)).await? {
            for record in records.iter().filter(|record| record.record_type_id == record_type.id) {
                urls.insert(
                    record.id,
                    format!("/admin/records/{}/{}/edit", record_type.key, record.id),
                );
            }
        }
    }

    Ok(urls)
}

fn remaining(order: &Order) -> String {
    shop::decimal_amount(order.total_amount - order.refunded_amount, &order.currency)
}

pub async fn index(auth: Auth<User>, Query(filters): Query<OrderFilters>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "orders.view").await?;
    let booked = Order::booked_order_ids().await?;
    let paginator = orders_query(&filters)
        .await?
        .paginate(PER_PAGE)
        .await?
        .with_query_string();

    let mut rows = Vec::new();
    for order in paginator.items() {
        rows.push(json!({
            "id": order.id,
            "reference": order.reference,
            "name": order.name.clone().filter(|name| !name.is_empty()),
            "email": order.email.clone().filter(|email| !email.is_empty()),
            "status": status(order).await,
            "oversold": order.oversold,
            "total": shop::format_minor(order.total_amount, &order.currency),
            "placed": viewer_clock::shown(order.created_at),
            "can_fulfil": order.status == OrderStatus::Paid && !booked.contains(&order.id),
            "fulfilled": order.status == OrderStatus::Fulfilled,
            "can_refund": order.status.can_be_refunded(),
            "pending": order.status == OrderStatus::Pending,
        }));
    }
    let mut list = serde_json::to_value(paginator.map(|order| order.id))?;
    list["data"] = Value::Array(rows);

    let mut statuses = vec![json!({ "value": TO_SHIP, "label": t("To ship").await })];
    for option in OrderStatus::ALL {
        statuses.push(json!({ "value": option.value(), "label": t(option.label()).await }));
    }

    Ok(inertia::render(
        "Orders/Index",
        props! {
            orders => list,
            filters => json!({
                "q": filters.q,
                "status": chosen_status(&filters.status),
                "sort": sort_column(&filters.sort),
                "direction": sort_direction(&filters.direction),
            }),
            statuses => statuses,
            can => json!({ "edit": viewer.may("orders.edit").await? }),
        },
    ))
}

pub async fn export(auth: Auth<User>, Query(filters): Query<OrderFilters>) -> laravel::Result<Download> {
    authorize(&auth, "orders.view").await?;

    let mut headers = Vec::new();
    for header in [
        "Order",
        "Placed on",
        "Status",
        "Customer",
        "Email",
        "Currency",
        "Subtotal",
        "Shipping",
        "Tax",
        "Discount",
        "Total",
        "Refunded",
        "Shipping method",
        "Shipping address",
        "Items",
    ] {
        headers.push(t(header).await);
    }

    let mut rows = Vec::new();
    for order in orders_query(&filters).await?.get().await? {
        let items = order
            .line_items()
            .await?
            .iter()
            .map(|item| format!("{} × {}", item.name, item.quantity))
            .collect::<Vec<_>>()
            .join("; ");
        let amount = |value: i64| shop::decimal_amount(value, &order.currency);
        rows.push(vec![
            order.reference.clone(),
            viewer_clock::exported(order.created_at),
            t(order.status.label()).await,
            order.name.clone().unwrap_or_default(),
            order.email.clone().unwrap_or_default(),
            order.currency.clone(),
            amount(order.subtotal_amount),
            amount(order.shipping_amount),
            amount(order.tax_amount),
            amount(order.discount_amount),
            amount(order.total_amount),
            amount(order.refunded_amount),
            order.shipping_method.clone().unwrap_or_default(),
            address_line(&order),
            items,
        ]);
    }

    let filename = format!("orders-{}.csv", laravel::now().strftime("%Y-%m-%d"));

    Ok(csv_export::download(&filename, &headers, &rows))
}

pub async fn show(
    auth: Auth<User>,
    Params(id): Params<i64>,
    Query(query): Query<ShowQuery>,
) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "orders.view").await?;
    let order = find(id).await?;
    let settings = SiteSettings::current().await?;
    let can_edit = viewer.may("orders.edit").await?;
    let currency = order.currency.as_str();
    let money = |amount: i64| shop::format_minor(amount, currency);

    let lines = order.line_items().await?;
    let urls = item_urls(&lines, &viewer).await?;
    let items: Vec<Value> = lines
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "name": item.name,
                "sku": item.sku.clone().filter(|sku| !sku.is_empty()),
                "url": item.record_id.and_then(|id| urls.get(&id)),
                "quantity": item.quantity,
                "amount": money(item.line_amount),
            })
        })
        .collect();

    let booking = match order.booking().await? {
        Some(booking) => {
            let zone = BookingSettings(&settings).timezone();
            Some(json!({
                "service": booking.service_name,
                "when": viewer_clock::booked(booking.starts_at, &zone),
                "url": if viewer.may("bookings.view").await? { Some(format!("/admin/bookings/{}", booking.id)) } else { None },
                "upcoming": booking.status == BookingStatus::Confirmed && booking.ends_at > laravel::now().timestamp(),
            }))
        }
        None => None,
    };
    let refund_cancels_booking = booking
        .as_ref()
        .is_some_and(|booking| booking["upcoming"].as_bool().unwrap_or_default());
    let (ship_name, ship_lines) = address_parts(&order);
    let can_refund = order.status.can_be_refunded();

    Ok(inertia::render(
        "Orders/Show",
        props! {
            order => json!({
                "id": order.id,
                "reference": order.reference,
                "status": status(&order).await,
                "oversold": order.oversold,
                "placed": viewer_clock::shown(order.created_at),
                "items": items,
                "subtotal": money(order.subtotal_amount),
                "shipping": (order.shipping_amount > 0).then(|| money(order.shipping_amount)),
                "shipping_method": order.shipping_method.clone().filter(|method| !method.is_empty()),
                "tax": (order.tax_amount > 0).then(|| money(order.tax_amount)),
                "discount": (order.discount_amount > 0).then(|| money(order.discount_amount)),
                "total": money(order.total_amount),
                "refunded": (order.refunded_amount > 0).then(|| money(order.refunded_amount)),
                "name": order.name.clone().filter(|name| !name.is_empty()),
                "email": order.email.clone().filter(|email| !email.is_empty()),
                "member": order.user_id.is_some(),
                "ship_to": order.shipping_address.as_ref().filter(|shipping| shipping.is_object()).map(|_| json!({ "name": ship_name, "lines": ship_lines })),
                "booking": booking,
                "can_fulfil": order.can_be_fulfilled().await?,
                "can_unfulfil": order.status == OrderStatus::Fulfilled,
                "fulfilled": order.fulfilled_at.map(viewer_clock::shown),
                "pending": order.status == OrderStatus::Pending,
                "processing": order.status == OrderStatus::Processing,
                "held_until": order.expires_at.map(viewer_clock::shown_time),
                "can_refund": can_refund,
                "stripe_url": order.stripe_dashboard_url(&stripe::keys(&settings).secret),
                "remaining": remaining(&order),
                "currency_symbol": currency_for(currency).map_or(currency, |found| found.symbol),
                "restockable": order.restocked_at.is_none() && has_tracked_stock(&order).await?,
                "refund_cancels_booking": refund_cancels_booking,
            }),
            open_refund => query.refund == "1" && can_refund && can_edit,
            can => json!({ "edit": can_edit }),
        },
    ))
}

pub async fn fulfil(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "orders.edit").await?;
    let Some(order) = Order::find(id).await? else {
        return Ok(Redirect::back());
    };

    if orders::mark_fulfilled(&order).await? {
        return Ok(Redirect::back().with("toast", toast(t("Order marked as fulfilled.").await, "success", None)));
    }

    Ok(Redirect::back())
}

pub async fn unfulfil(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "orders.edit").await?;
    let Some(order) = Order::find(id).await? else {
        return Ok(Redirect::back());
    };

    if orders::mark_unfulfilled(&order).await? {
        return Ok(Redirect::back().with(
            "toast",
            toast(t("Order marked as not fulfilled.").await, "success", None),
        ));
    }

    Ok(Redirect::back())
}

pub async fn bulk(auth: Auth<User>, form: ValidRequest<BulkAction>) -> laravel::Result<Redirect> {
    authorize(&auth, "orders.edit").await?;
    let selected = Order::query()
        .filter(Order::id.is_in(form.ids.clone()))
        .order_by(Order::id.asc())
        .get()
        .await?;
    let mut count = 0;

    let (text, tone) = match form.action.as_str() {
        "fulfil" => {
            for order in &selected {
                if orders::mark_fulfilled(order).await? {
                    count += 1;
                }
            }
            let marked = counted(
                count,
                "",
                ":count order marked as fulfilled.",
                ":count orders marked as fulfilled.",
                "",
            )
            .await;
            let skipped = selected.len() - count;
            let left = counted(
                skipped,
                "",
                ":count order was skipped because it isn’t waiting to be shipped.",
                ":count orders were skipped because they aren’t waiting to be shipped.",
                "",
            )
            .await;

            (
                format!("{marked} {left}").trim().to_owned(),
                if skipped > 0 { "warning" } else { "success" },
            )
        }
        "unfulfil" => {
            for order in &selected {
                if orders::mark_unfulfilled(order).await? {
                    count += 1;
                }
            }
            let text = counted(
                count,
                "None of the selected orders were marked as fulfilled.",
                ":count order marked as not fulfilled.",
                ":count orders marked as not fulfilled.",
                "",
            )
            .await;

            (text, "success")
        }
        _ => return Err(laravel::abort(422)),
    };

    Ok(Redirect::back().with("toast", toast(text, tone, (tone == "warning").then_some(10_000))))
}

pub async fn cancel(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "orders.edit").await?;
    let Some(order) = Order::find(id).await? else {
        return Ok(Redirect::back());
    };

    let message = match orders::cancel(&order).await {
        Ok(true) => toast(t("Order cancelled and its stock released.").await, "success", None),
        Ok(false) => toast(
            t("This order was paid in the meantime, so it was kept.").await,
            "warning",
            None,
        ),
        Err(error) if stripe::is_stripe_error(&error) => {
            laravel::report(error);
            toast(
                t("Stripe could not be reached. Try again in a moment.").await,
                "danger",
                None,
            )
        }
        Err(error) => return Err(error),
    };

    Ok(Redirect::back().with("toast", message))
}

pub async fn refund(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<RefundForm>,
) -> laravel::Result<Redirect> {
    authorize(&auth, "orders.edit").await?;
    let order = find(id).await?;
    let entered = match &form.amount {
        Value::Number(number) => number.as_f64(),
        Value::String(text) if !text.trim().is_empty() => text.trim().parse::<f64>().ok(),
        _ => None,
    };
    let Some(entered) = entered.filter(|amount| amount.is_finite()) else {
        invalid!("amount" => t("Enter an amount up to what is left to refund.").await);
    };
    let decimals = shop::decimals_of(&order.currency) as i32;
    let amount = (entered * 10_f64.powi(decimals)).round() as i64;

    match orders::issue_refund(&order, amount, form.restock).await {
        Ok(()) => Ok(Redirect::back().with("toast", toast(t("Refund issued.").await, "success", None))),
        Err(error) => {
            if let Some(reason) = orders::refusal(&error) {
                invalid!("amount" => reason);
            }
            if stripe::is_stripe_error(&error) {
                let reason = error.to_string().limit(200);
                invalid!("amount" => t_with("Stripe said: :reason", &[("reason", &reason)]).await);
            }
            Err(error)
        }
    }
}
