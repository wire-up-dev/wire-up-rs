use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::ToSpan;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::site;
use crate::localization::{self, t, t_with};
use crate::models::behaviours::normalize_layout;
use crate::models::{Order, OrderStatus, Record, RecordType, User};
use crate::services::impersonation;
use crate::services::orders;
use crate::services::shop;
use crate::services::site_settings::SiteSettings;
use crate::services::site_view;
use crate::services::stripe;
use crate::services::subscriptions;

pub const MAX_CHECKOUTS: u32 = 10;

#[laravel::input]
#[validate(anyone)]
pub struct QuantityForm {
    quantity: Option<String>,
}

#[laravel::query]
pub struct SuccessQuery {
    session_id: Option<String>,
}

fn quantity_of(form: &QuantityForm) -> i64 {
    form.quantity
        .as_deref()
        .and_then(|quantity| quantity.trim().parse::<i64>().ok())
        .unwrap_or_default()
}

async fn cart_url() -> String {
    localization::url("/cart").await
}

async fn sellable(record_id: i64) -> laravel::Result<(Record, RecordType)> {
    let record = Record::find(record_id).await?.ok_or_else(|| laravel::abort(404))?;
    let record_type = RecordType::query().find_or_fail(record.record_type_id).await?;

    Ok((record, record_type))
}

pub async fn add(
    Params(record_id): Params<i64>,
    session: Session,
    form: ValidRequest<QuantityForm>,
) -> laravel::Result<Redirect> {
    let (record, record_type) = sellable(record_id).await?;
    let settings = SiteSettings::current().await?;
    if !shop::accepts(&record, &record_type, &settings).await? {
        invalid!("quantity" => t("This item is no longer available.").await);
    }
    let quantity = quantity_of(&form);
    let max = shop::max_quantity(&record);
    if quantity < 1 {
        invalid!("quantity" => t("Choose at least 1.").await);
    }
    if quantity > i64::from(max) {
        invalid!("quantity" => t_with("Only :count left in stock.", &[("count", &max.to_string())]).await);
    }
    shop::add(&session, &record, &record_type, u32::try_from(quantity).unwrap_or(max)).await?;

    Ok(Redirect::back().with("cart_status", t("Added to your cart.").await))
}

pub async fn subscribe(
    Params(record_id): Params<i64>,
    auth: Auth<User>,
    session: Session,
) -> laravel::Result<Response> {
    let (record, record_type) = sellable(record_id).await?;
    let Some(user) = auth.user().await? else {
        session.put("url.intended", record.url(&record_type).await?);
        return Ok(Redirect::to(localization::url("/login").await).into_response());
    };
    if impersonation::active(&session) {
        return Ok(Redirect::back()
            .with(
                "warning",
                t("This is not available while you view the site as someone else.").await,
            )
            .into_response());
    }

    match subscriptions::start_checkout(&user, &record, &record_type).await {
        Ok(url) => Ok(Redirect::to(url).into_response()),
        Err(error) if stripe::is_stripe_error(&error) => {
            laravel::report(error);
            invalid!("subscribe" => t("Subscribing is not available right now. Please try again later.").await);
        }
        Err(error) => Err(error),
    }
}

pub async fn update(
    Params(record_id): Params<i64>,
    session: Session,
    form: ValidRequest<QuantityForm>,
) -> laravel::Result<Redirect> {
    shop::update(&session, record_id, quantity_of(&form)).await?;

    Ok(Redirect::to(cart_url().await))
}

pub async fn remove(Params(record_id): Params<i64>, session: Session) -> laravel::Result<Redirect> {
    shop::remove(&session, record_id);

    Ok(Redirect::to(cart_url().await))
}

pub async fn show(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Response> {
    orders::release_unpaid(&session).await?;
    let settings = SiteSettings::current().await?;
    let currency = settings.currency().await?;
    let mut lines = Vec::new();
    let mut subtotal = 0;

    for line in shop::lines(&session).await? {
        subtotal += line.line_amount;
        let heading = line.record.display_heading().await?;
        lines.push(json!({
            "id": line.record.id,
            "heading": heading,
            "url": if line.record_type.has_detail_page { Some(line.record.url(&line.record_type).await?) } else { None },
            "quantity": line.quantity,
            "max": shop::max_quantity(&line.record),
            "unit": shop::format_minor(line.unit_amount, &currency),
            "amount": shop::format_minor(line.line_amount, &currency),
            "update_url": localization::url(&format!("/cart/{}", line.record.id)).await,
            "remove_url": localization::url(&format!("/cart/{}/remove", line.record.id)).await,
            "remove_label": t_with("Remove :item", &[("item", &heading)]).await,
        }));
    }
    let current = site::current_request(&auth, &request).await?;
    let site = site_view::build(normalize_layout(&Value::Null), &BTreeMap::new(), &current).await?;

    Ok(view(
        "site.cart",
        data! {
            site => site,
            title => t("Cart").await,
            description => t("Review the items in your cart.").await,
            lines => lines,
            subtotal => shop::format_minor(subtotal, &currency),
            checkout_url => localization::url("/checkout").await,
            home_url => localization::url("/").await,
        },
    )
    .into_response())
}

pub async fn checkout(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Response> {
    if impersonation::active(&session) {
        return Ok(Redirect::back()
            .with(
                "warning",
                t("This is not available while you view the site as someone else.").await,
            )
            .into_response());
    }
    let attempts = Limit::per(MAX_CHECKOUTS, 10.minutes());
    let key = format!("checkout:{}", request.ip());
    if rate_limit::check(&key, attempts).await?.is_err() {
        invalid!("checkout" => t("Too many checkout attempts. Please wait a few minutes and try again.").await);
    }
    rate_limit::hit(&key, attempts).await?;
    orders::release_unpaid(&session).await?;
    let user = auth.user().await?;

    match orders::checkout(&session, user.as_ref()).await {
        Ok(url) => Ok(Redirect::to(url).into_response()),
        Err(error) => {
            if let Some(message) = orders::refusal(&error) {
                invalid!("checkout" => message);
            }
            if !stripe::is_stripe_error(&error) {
                return Err(error);
            }
            laravel::report(error);
            invalid!("checkout" => t("Checkout is not available right now. Please try again later.").await);
        }
    }
}

async fn belongs_to_visitor(order: &Order, session: &Session, auth: &Auth<User>) -> laravel::Result<bool> {
    if session.get::<i64>(orders::LAST_ORDER_KEY) == Some(order.id) {
        return Ok(true);
    }

    Ok(auth.user().await?.is_some_and(|user| Some(user.id) == order.user_id))
}

async fn visitor_order(session_id: &str, session: &Session, auth: &Auth<User>) -> laravel::Result<Option<Order>> {
    if session_id.is_empty() {
        return Ok(None);
    }
    let order = match orders::fulfil(session_id).await {
        Ok(order) => order,
        Err(error) if stripe::is_stripe_error(&error) => {
            laravel::report(error);
            Order::query()
                .filter(Order::stripe_session_id.eq(session_id.to_owned()))
                .first()
                .await?
        }
        Err(error) => return Err(error),
    };
    let Some(order) = order else {
        return Ok(None);
    };
    if !belongs_to_visitor(&order, session, auth).await? {
        return Ok(None);
    }
    shop::clear(session);

    Ok(Some(order))
}

pub async fn success(
    auth: Auth<User>,
    session: Session,
    Query(query): Query<SuccessQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let order = visitor_order(query.session_id.as_deref().unwrap_or_default().trim(), &session, &auth).await?;
    let summary = match &order {
        Some(order) => Some(order_summary(order).await?),
        None => None,
    };
    let current = site::current_request(&auth, &request).await?;
    let site = site_view::build(normalize_layout(&Value::Null), &BTreeMap::new(), &current).await?;

    Ok(view(
        "site.checkout-success",
        data! {
            site => site,
            title => t("Thank you").await,
            description => t("Your order has been received.").await,
            order => summary,
            home_url => localization::url("/").await,
        },
    )
    .into_response())
}

async fn order_summary(order: &Order) -> laravel::Result<Value> {
    let currency = &order.currency;
    let message = match order.status {
        OrderStatus::Processing => t("Your payment is being processed. We will email you once it clears.").await,
        OrderStatus::Pending => {
            t("We are confirming your payment with the bank. This page will show your order once it does.").await
        }
        _ => {
            t_with(
                "Your order :reference is confirmed.",
                &[("reference", &order.reference)],
            )
            .await
        }
    };
    let items: Vec<Value> = order
        .line_items()
        .await?
        .iter()
        .map(|item| {
            json!({
                "name": item.name,
                "quantity": item.quantity,
                "amount": shop::format_minor(item.line_amount, currency),
            })
        })
        .collect();

    Ok(json!({
        "message": message,
        "items": items,
        "shipping": (order.shipping_amount > 0).then(|| shop::format_minor(order.shipping_amount, currency)),
        "tax": (order.tax_amount > 0).then(|| shop::format_minor(order.tax_amount, currency)),
        "total": shop::format_minor(order.total_amount, currency),
    }))
}
