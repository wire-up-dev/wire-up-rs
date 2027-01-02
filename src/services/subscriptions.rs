use laravel::auth::MustVerifyEmail;
use laravel::model::create;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::localization::{self, current_locale, t, t_with};
use crate::models::{Record, RecordType, Subscription, SubscriptionItem, User};
use crate::services::bookings::{self, BookingSettings, site_url};
use crate::services::shop::{self, MONTHLY};
use crate::services::site_settings::SiteSettings;
use crate::services::stripe;

async fn refuse(message: &str) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("subscribe", t(message).await);

    errors.into()
}

fn timestamp(value: &Value) -> Option<Timestamp> {
    value.as_i64().and_then(|seconds| Timestamp::from_second(seconds).ok())
}

pub async fn of(user: &User) -> laravel::Result<Vec<Subscription>> {
    Subscription::query()
        .filter(Subscription::user_id.eq(user.id))
        .order_by(Subscription::created_at.desc())
        .order_by(Subscription::id.desc())
        .get()
        .await
}

pub async fn subscribed(user: &User, kind: &str) -> laravel::Result<bool> {
    Ok(of(user)
        .await?
        .into_iter()
        .find(|subscription| subscription.r#type == kind)
        .is_some_and(|subscription| subscription.is_valid()))
}

async fn is_unknown_customer(stripe_id: &str) -> laravel::Result<bool> {
    let secret_key = stripe::secret_key().await?;
    if !stripe::is_live_key(&secret_key) {
        return Ok(false);
    }

    match stripe::call(&secret_key, "GET", &format!("/v1/customers/{stripe_id}"), &json!({})).await {
        Ok(customer) => Ok(customer["deleted"] == true),
        Err(stripe::StripeError { status: Some(404), .. }) => Ok(true),
        Err(error) => Err(error.into()),
    }
}

async fn current_customer(user: &User) -> laravel::Result<User> {
    if let Some(stripe_id) = user.stripe_id.as_deref().filter(|id| !id.is_empty())
        && is_unknown_customer(stripe_id).await?
    {
        forget_customer(user).await?;

        return User::query().find_or_fail(user.id).await;
    }

    Ok(user.clone())
}

async fn customer_id(user: &User) -> laravel::Result<String> {
    if let Some(stripe_id) = user.stripe_id.clone().filter(|id| !id.is_empty()) {
        return Ok(stripe_id);
    }
    let customer = stripe::call(
        &stripe::secret_key().await?,
        "POST",
        "/v1/customers",
        &json!({ "email": user.email, "name": user.name }),
    )
    .await?;
    let stripe_id = customer["id"].as_str().unwrap_or_default().to_owned();
    User::query()
        .filter(User::id.eq(user.id))
        .update()
        .stripe_id(Some(stripe_id.clone()))
        .await?;

    Ok(stripe_id)
}

pub async fn start_checkout(user: &User, record: &Record, record_type: &RecordType) -> laravel::Result<String> {
    let settings = SiteSettings::current().await?;
    if !shop::is_purchasable(record, record_type, &settings).await? || !shop::is_subscription(record) {
        return Err(refuse("This subscription is no longer available.").await);
    }
    if settings.mail_configured() && !user.has_verified_email() {
        return Err(refuse("Confirm your email address from your account page before subscribing.").await);
    }
    let user = &current_customer(user).await?;
    let kind = Subscription::record_type_for(record.id);
    if subscribed(user, &kind).await? {
        return Err(refuse("You already subscribe to this.").await);
    }

    let customer = customer_id(user).await?;
    let calculates_tax = shop::calculates_tax(&settings);
    let mut price_data = json!({
        "currency": settings.currency().await?.to_lowercase(),
        "unit_amount": shop::to_minor(&settings, &shop::price(record).unwrap_or_default()).await?,
        "recurring": { "interval": if shop::billing(record) == MONTHLY { "month" } else { "year" } },
        "product_data": {
            "name": record.display_heading().await?,
            "metadata": { "record_id": record.id.to_string() },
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
        "mode": "subscription",
        "customer": customer,
        "line_items": [{ "price_data": price_data, "quantity": 1 }],
        "subscription_data": {
            "metadata": { "record_id": record.id.to_string(), "name": kind, "type": kind },
        },
        "success_url": localization::url(&format!("{}/account?subscription_session={{CHECKOUT_SESSION_ID}}", site_url())).await,
        "cancel_url": format!("{}{}", site_url(), record.url(record_type).await?),
        "locale": stripe::page_language(),
    });
    if calculates_tax {
        params["automatic_tax"] = json!({ "enabled": true });
        params["customer_update"] = json!({ "address": "auto" });
    }

    let checkout = stripe::create_checkout_session(&params).await?;

    Ok(checkout["url"].as_str().unwrap_or_default().to_owned())
}

pub async fn sync_from_checkout(user: &User, session_id: &str) -> laravel::Result<()> {
    let checkout = stripe::call(
        &stripe::secret_key().await?,
        "GET",
        &format!("/v1/checkout/sessions/{session_id}"),
        &json!({ "expand": ["subscription"] }),
    )
    .await?;
    let subscription = &checkout["subscription"];
    let customer = user.stripe_id.as_deref().filter(|id| !id.is_empty());
    if customer.is_none() || checkout["customer"].as_str() != customer || !subscription.is_object() {
        return Ok(());
    }

    record_created(subscription).await
}

async fn owner_of(customer: &Value) -> laravel::Result<Option<User>> {
    let Some(customer) = customer.as_str().filter(|id| !id.is_empty()) else {
        return Ok(None);
    };

    User::query()
        .filter(User::stripe_id.eq(Some(customer.to_owned())))
        .first()
        .await
}

fn kind_of(data: &Value) -> String {
    data["metadata"]["type"]
        .as_str()
        .or_else(|| data["metadata"]["name"].as_str())
        .unwrap_or("default")
        .to_owned()
}

fn single_price(data: &Value) -> (Option<String>, Option<i64>) {
    let items = data["items"]["data"].as_array().cloned().unwrap_or_default();
    if items.len() != 1 {
        return (None, None);
    }

    (
        items[0]["price"]["id"].as_str().map(str::to_owned),
        items[0]["quantity"].as_i64(),
    )
}

async fn sync_items(subscription_id: i64, data: &Value) -> laravel::Result<()> {
    let Some(items) = data["items"]["data"].as_array() else {
        return Ok(());
    };
    let mut kept = Vec::new();
    for item in items {
        let stripe_id = item["id"].as_str().unwrap_or_default().to_owned();
        let product = item["price"]["product"].as_str().unwrap_or_default().to_owned();
        let price = item["price"]["id"].as_str().unwrap_or_default().to_owned();
        let quantity = item["quantity"].as_i64();
        let updated = SubscriptionItem::query()
            .filter(SubscriptionItem::stripe_id.eq(stripe_id.clone()))
            .update()
            .subscription_id(subscription_id)
            .stripe_product(product.clone())
            .stripe_price(price.clone())
            .quantity(quantity)
            .updated_at(laravel::now().timestamp())
            .await?;
        if updated == 0 {
            create!(SubscriptionItem {
                subscription_id: subscription_id,
                stripe_id: stripe_id.clone(),
                stripe_product: product,
                stripe_price: price,
                quantity: quantity,
            })
            .await?;
        }
        kept.push(stripe_id);
    }
    SubscriptionItem::query()
        .filter(SubscriptionItem::subscription_id.eq(subscription_id))
        .filter(SubscriptionItem::stripe_id.is_not_in(kept))
        .delete()
        .await?;

    Ok(())
}

pub async fn record_created(data: &Value) -> laravel::Result<()> {
    let Some(user) = owner_of(&data["customer"]).await? else {
        return Ok(());
    };
    let stripe_id = data["id"].as_str().unwrap_or_default().to_owned();
    let exists = Subscription::query()
        .filter(Subscription::user_id.eq(user.id))
        .filter(Subscription::stripe_id.eq(stripe_id.clone()))
        .exists()
        .await?;
    if !exists {
        let (price, quantity) = single_price(data);
        let subscription = create!(Subscription {
            user_id: user.id,
            r#type: kind_of(data),
            stripe_id: stripe_id,
            stripe_status: data["status"].as_str().unwrap_or("incomplete").to_owned(),
            stripe_price: price,
            quantity: quantity,
            trial_ends_at: timestamp(&data["trial_end"]),
        })
        .await?;
        sync_items(subscription.id, data).await?;
    }
    if user.trial_ends_at.is_some() {
        User::query()
            .filter(User::id.eq(user.id))
            .update()
            .trial_ends_at(None::<Timestamp>)
            .await?;
    }

    Ok(())
}

fn period_end(data: &Value) -> Option<Timestamp> {
    timestamp(&data["current_period_end"]).or_else(|| timestamp(&data["items"]["data"][0]["current_period_end"]))
}

pub async fn record_updated(data: &Value) -> laravel::Result<()> {
    let Some(user) = owner_of(&data["customer"]).await? else {
        return Ok(());
    };
    let stripe_id = data["id"].as_str().unwrap_or_default().to_owned();
    let existing = Subscription::query()
        .filter(Subscription::user_id.eq(user.id))
        .filter(Subscription::stripe_id.eq(stripe_id.clone()))
        .first()
        .await?;
    if data["status"] == "incomplete_expired" {
        if let Some(existing) = existing {
            Subscription::query()
                .filter(Subscription::id.eq(existing.id))
                .delete()
                .await?;
        }
        return Ok(());
    }

    let (price, quantity) = single_price(data);
    let trial_ends_at = match data.get("trial_end") {
        Some(value) => timestamp(value),
        None => existing.as_ref().and_then(|subscription| subscription.trial_ends_at),
    };
    let on_trial = trial_ends_at.is_some_and(|ends_at| ends_at > laravel::now().timestamp());
    let ends_at = if data["cancel_at_period_end"].as_bool().unwrap_or_default() {
        if on_trial { trial_ends_at } else { period_end(data) }
    } else {
        timestamp(&data["cancel_at"]).or_else(|| timestamp(&data["canceled_at"]))
    };
    let status = data["status"].as_str().map(str::to_owned);

    let subscription = match existing {
        Some(existing) => {
            Subscription::query()
                .filter(Subscription::id.eq(existing.id))
                .update()
                .stripe_price(price)
                .quantity(quantity)
                .trial_ends_at(trial_ends_at)
                .ends_at(ends_at)
                .stripe_status(status.unwrap_or(existing.stripe_status.clone()))
                .updated_at(laravel::now().timestamp())
                .await?;
            existing
        }
        None => {
            create!(Subscription {
                user_id: user.id,
                r#type: kind_of(data),
                stripe_id: stripe_id,
                stripe_status: status.unwrap_or_else(|| "incomplete".to_owned()),
                stripe_price: price,
                quantity: quantity,
                trial_ends_at: trial_ends_at,
                ends_at: ends_at,
            })
            .await?
        }
    };

    sync_items(subscription.id, data).await
}

async fn mark_cancelled(subscription_ids: Vec<i64>) -> laravel::Result<()> {
    if subscription_ids.is_empty() {
        return Ok(());
    }
    let now = laravel::now().timestamp();
    Subscription::query()
        .filter(Subscription::id.is_in(subscription_ids))
        .update()
        .stripe_status("canceled".to_owned())
        .ends_at(Some(now))
        .trial_ends_at(None::<Timestamp>)
        .updated_at(now)
        .await?;

    Ok(())
}

pub async fn record_deleted(data: &Value) -> laravel::Result<()> {
    let Some(user) = owner_of(&data["customer"]).await? else {
        return Ok(());
    };
    let ids = Subscription::query()
        .filter(Subscription::user_id.eq(user.id))
        .filter(Subscription::stripe_id.eq(data["id"].as_str().unwrap_or_default().to_owned()))
        .get()
        .await?
        .into_iter()
        .map(|subscription| subscription.id)
        .collect();

    mark_cancelled(ids).await
}

pub async fn customer_deleted(data: &Value) -> laravel::Result<()> {
    match owner_of(&data["id"]).await? {
        Some(user) => forget_customer(&user).await,
        None => Ok(()),
    }
}

async fn forget_customer(user: &User) -> laravel::Result<()> {
    mark_cancelled(
        of(user)
            .await?
            .into_iter()
            .map(|subscription| subscription.id)
            .collect(),
    )
    .await?;
    User::query()
        .filter(User::id.eq(user.id))
        .update()
        .stripe_id(None::<String>)
        .trial_ends_at(None::<Timestamp>)
        .pm_type(None::<String>)
        .pm_last_four(None::<String>)
        .await?;

    Ok(())
}

pub async fn billing_portal_url(user: &User, return_url: &str) -> laravel::Result<String> {
    let Some(customer) = user.stripe_id.as_deref().filter(|id| !id.is_empty()) else {
        return Err(stripe::StripeError {
            message: "This member is not a Stripe customer yet.".to_owned(),
            status: None,
        }
        .into());
    };
    let portal = stripe::call(
        &stripe::secret_key().await?,
        "POST",
        "/v1/billing_portal/sessions",
        &json!({ "customer": customer, "return_url": return_url, "locale": stripe::page_language() }),
    )
    .await?;

    Ok(portal["url"].as_str().unwrap_or_default().to_owned())
}

pub async fn cancel_running(user: &User) -> laravel::Result<()> {
    let running = Subscription::query()
        .filter(Subscription::user_id.eq(user.id))
        .filter(Subscription::ends_at.is_null())
        .get()
        .await?;
    for subscription in running {
        stripe::call(
            &stripe::secret_key().await?,
            "DELETE",
            &format!("/v1/subscriptions/{}", subscription.stripe_id),
            &json!({}),
        )
        .await?;
        mark_cancelled(vec![subscription.id]).await?;
    }

    Ok(())
}

pub async fn account_rows(user: &User) -> laravel::Result<Vec<Value>> {
    let timezone = BookingSettings(&SiteSettings::current().await?).timezone();
    let mut rows = Vec::new();
    for subscription in of(user).await? {
        let name = match subscription.record_id() {
            Some(record_id) => match Record::find(record_id).await? {
                Some(record) => record.display_heading().await?,
                None => t("Subscription").await,
            },
            None => t("Subscription").await,
        };
        let ends_at = subscription.ends_at.filter(|_| subscription.on_grace_period());
        let status = if let Some(ends_at) = ends_at {
            let date = bookings::format_date(ends_at, &timezone, &current_locale()).await;
            t_with("Ends :date", &[("date", &date)]).await
        } else if subscription.ended() {
            t("Ended").await
        } else if subscription.past_due() {
            t("Payment failed. Update your card under Manage billing.").await
        } else if subscription.has_incomplete_payment() {
            t("Waiting for payment").await
        } else {
            t("Renews automatically").await
        };
        rows.push(json!({ "name": name, "status": status }));
    }

    Ok(rows)
}
