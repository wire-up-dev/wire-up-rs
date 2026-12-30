use laravel::mail::{self, Address, Mailable, Message};
use laravel::queue;
use laravel::view::{data, view};
use serde_json::{Value, json};

use crate::jobs::PostOrderToSlack;
use crate::localization::{self, t, t_with};
use crate::models::Order;
use crate::services::mail_frame::{self, MailFrame};
use crate::services::orders::admin_url;
use crate::services::prices;
use crate::services::shop;
use crate::services::site_forms;
use crate::services::site_settings::SiteSettings;
use crate::services::submissions::{self, sender, slack_escape};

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
