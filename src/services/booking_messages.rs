use laravel::mail::{self, Address, Attachment, Mailable, Message};
use laravel::queue;
use laravel::view::{data, view};
use serde_json::{Value, json};

use crate::jobs::PostBookingToSlack;
use crate::localization::{self, phrase};
use crate::models::{Booking, BookingStatus, Order};
use crate::services::booking_calendar;
use crate::services::bookings::{self, BookingSettings};
use crate::services::mail_frame::{self, MailFrame};
use crate::services::site_forms;
use crate::services::site_settings::SiteSettings;
use crate::services::submissions::{self, sender, slack_escape};
use crate::services::webhooks::{self, WebhookEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Update {
    Confirmed,
    Rescheduled,
    Cancelled,
    Reminder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alert {
    New,
    Rescheduled,
    Cancelled,
    Clashed,
}

pub async fn customer(booking: &Booking, kind: Update) -> laravel::Result<()> {
    let settings = SiteSettings::current().await?;
    let email = booking.email.as_deref().unwrap_or_default();
    if email.is_empty() || !settings.mail_configured() {
        return Ok(());
    }
    let update = localization::with_locale(&booking.locale, BookingUpdate::new(booking, kind, &settings)).await?;

    mail::queue(update).await
}

pub async fn owner(booking: &Booking, kind: Alert) -> laravel::Result<()> {
    let settings = SiteSettings::current().await?;
    let recipients = site_forms::recipients(&Value::Null, &settings);

    if !recipients.is_empty() && settings.mail_configured() {
        let default_locale = localization::default_locale();
        let alert =
            localization::with_locale(&default_locale, BookingAlert::new(booking, kind, recipients, &settings)).await;
        mail::queue(alert).await?;
    }

    if submissions::slack_webhook_url(&settings).is_some() {
        queue::dispatch(PostBookingToSlack {
            booking_id: booking.id,
            kind,
        })
        .await?;
    }

    Ok(())
}

pub async fn webhook(booking: &Booking, event: WebhookEvent) -> laravel::Result<()> {
    webhooks::dispatch(event, booking_data(booking)).await
}

pub fn booking_data(booking: &Booking) -> Value {
    json!({
        "reference": booking.reference,
        "status": booking.status.value(),
        "service": booking.service_name,
        "starts_at": atom(booking),
        "ends_at": booking.ends_at.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        "timezone": booking.timezone,
        "customer": { "name": booking.name, "email": booking.email, "phone": booking.phone },
        "notes": booking.notes,
        "order_reference": Value::Null,
        "admin_url": bookings::admin_url(booking),
    })
}

fn atom(booking: &Booking) -> String {
    booking.starts_at.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

pub struct BookingUpdate {
    recipient: String,
    from: Address,
    reply_to: Option<String>,
    subject: String,
    frame: MailFrame,
    calendar: Option<String>,
    data: Value,
}

impl BookingUpdate {
    pub async fn new(booking: &Booking, kind: Update, settings: &SiteSettings) -> laravel::Result<Self> {
        let location = bookings::service_location(booking).await?;
        let service = booking.service_name.as_str();
        let subject_key = match kind {
            Update::Confirmed => phrase("Your booking is confirmed: :service"),
            Update::Rescheduled => phrase("Your booking has moved: :service"),
            Update::Cancelled => phrase("Your booking is cancelled: :service"),
            Update::Reminder => phrase("Reminder: :service is coming up"),
        };
        let subject = localization::t_with(subject_key, &[("service", service)]).await;
        let (heading, intro) = match kind {
            Update::Confirmed => (
                phrase("Your booking is confirmed"),
                phrase("Thanks for booking. Here are the details:"),
            ),
            Update::Rescheduled => (phrase("Your booking has moved"), phrase("Here is the new time:")),
            Update::Cancelled => (
                phrase("Your booking is cancelled"),
                phrase("This booking won’t go ahead:"),
            ),
            Update::Reminder => (phrase("See you soon"), phrase("A reminder of your booking:")),
        };
        let manage_url = if booking.status == BookingStatus::Confirmed {
            bookings::manage_url(booking, &[]).await
        } else {
            String::new()
        };
        let contact = settings.contact_email();

        Ok(Self {
            frame: mail_frame::current().await,
            recipient: booking.email.clone().unwrap_or_default(),
            from: sender(settings),
            reply_to: (!contact.is_empty()).then_some(contact),
            calendar: (kind != Update::Reminder)
                .then(|| booking_calendar::for_customer(booking, &settings.brand_name(), &location)),
            data: json!({
                "heading": localization::t(heading).await,
                "intro": localization::t(intro).await,
                "service": booking.service_name,
                "when": format!(
                    "{} ({})",
                    bookings::format_time(booking.starts_at, &booking.timezone, &booking.locale).await,
                    booking.timezone
                ),
                "duration": localization::t_with(":count min", &[("count", &booking.duration_minutes.to_string())]).await,
                "location": location,
                "reference": localization::t_with("Booking reference: :reference", &[("reference", &booking.reference)]).await,
                "manage_label": localization::t("Change or cancel").await,
                "manage_url": manage_url,
                "regards": localization::t("Regards,").await,
                "brand": settings.brand_name(),
            }),
            subject,
        })
    }
}

impl Mailable for BookingUpdate {
    fn build(&self) -> laravel::Result<Message> {
        let mut message = Message::new()
            .from(self.from.clone())
            .to(self.recipient.as_str())
            .subject(self.subject.clone())
            .view(view(
                "mail.booking-update",
                data! { frame => self.frame, details => self.data },
            ));
        if let Some(reply_to) = &self.reply_to {
            message = message.reply_to(reply_to.as_str());
        }
        if let Some(calendar) = &self.calendar {
            message = message.attach(
                Attachment::from_bytes(calendar.clone().into_bytes(), "booking.ics")
                    .content_type("text/calendar; charset=utf-8"),
            );
        }

        Ok(message)
    }
}

pub struct BookingAlert {
    recipients: Vec<String>,
    from: Address,
    reply_to: Option<String>,
    subject: String,
    frame: MailFrame,
    data: Value,
}

impl BookingAlert {
    pub async fn new(booking: &Booking, kind: Alert, recipients: Vec<String>, settings: &SiteSettings) -> Self {
        let heading = match kind {
            Alert::New => phrase("New booking"),
            Alert::Rescheduled => phrase("Booking moved"),
            Alert::Cancelled => phrase("Booking cancelled"),
            Alert::Clashed => phrase("A late payment clashes with another booking"),
        };
        let intro = if kind == Alert::Clashed {
            localization::t("This visitor paid after their checkout had expired, and the time had been booked by someone else in the meantime. Contact them to agree on a new time or a refund.").await
        } else {
            String::new()
        };
        let name = match booking.name.as_deref().filter(|name| !name.is_empty()) {
            Some(name) => name.to_owned(),
            None => localization::t("No name given").await,
        };

        let refund_url = refund_url(booking, kind).await;

        Self {
            frame: mail_frame::current().await,
            recipients,
            from: sender(settings),
            reply_to: booking.email.clone().filter(|email| !email.is_empty()),
            subject: alert_subject(booking, kind).await,
            data: json!({
                "heading": localization::t(heading).await,
                "intro": intro,
                "service": booking.service_name,
                "when": alert_time(booking, settings).await,
                "name": name,
                "email": booking.email,
                "phone": booking.phone,
                "notes": booking.notes,
                "view_label": localization::t("View booking").await,
                "view_url": bookings::admin_url(booking),
                "refund_note": localization::t("This booking was paid. Refund it from the order if you need to.").await,
                "refund_label": localization::t("Refund the payment").await,
                "refund_url": refund_url,
            }),
        }
    }
}

async fn refund_url(booking: &Booking, kind: Alert) -> Option<String> {
    if kind != Alert::Cancelled {
        return None;
    }

    let order = Order::find(booking.order_id?).await.ok().flatten()?;

    order
        .status
        .can_be_refunded()
        .then(|| format!("{}/admin/orders/{}?refund=1", bookings::site_url(), order.id))
}

impl Mailable for BookingAlert {
    fn build(&self) -> laravel::Result<Message> {
        let mut message = Message::new()
            .from(self.from.clone())
            .to(self.recipients.clone())
            .subject(self.subject.clone())
            .view(view(
                "mail.booking-alert",
                data! { frame => self.frame, details => self.data },
            ));
        if let Some(reply_to) = &self.reply_to {
            message = message.reply_to(reply_to.as_str());
        }

        Ok(message)
    }
}

async fn alert_subject(booking: &Booking, kind: Alert) -> String {
    let who = match booking.name.as_deref().filter(|name| !name.is_empty()) {
        Some(name) => name.to_owned(),
        None => localization::t("A visitor").await,
    };

    match kind {
        Alert::New => localization::t_with("New booking from :who", &[("who", &who)]).await,
        Alert::Rescheduled => localization::t_with(":who moved their booking", &[("who", &who)]).await,
        Alert::Cancelled => localization::t_with(":who cancelled their booking", &[("who", &who)]).await,
        Alert::Clashed => localization::t("A late payment clashes with another booking").await,
    }
}

async fn alert_time(booking: &Booking, settings: &SiteSettings) -> String {
    bookings::format_time(
        booking.starts_at,
        &BookingSettings(settings).timezone(),
        &localization::default_locale(),
    )
    .await
}

pub async fn slack_payload(booking: &Booking, kind: Alert) -> laravel::Result<Value> {
    let settings = SiteSettings::current().await?;
    let subject = alert_subject(booking, kind).await;
    let when = alert_time(booking, &settings).await;

    Ok(json!({
        "text": subject,
        "blocks": [
            { "type": "header", "text": { "type": "plain_text", "text": subject, "emoji": true } },
            {
                "type": "section",
                "text": {
                    "type": "mrkdwn",
                    "text": format!(
                        "*{}* · {}\n{}",
                        slack_escape(&booking.label()),
                        slack_escape(&booking.service_name),
                        slack_escape(&when)
                    ),
                },
            },
            {
                "type": "actions",
                "elements": [{
                    "type": "button",
                    "text": { "type": "plain_text", "text": localization::t("View booking").await, "emoji": true },
                    "url": bookings::admin_url(booking),
                }],
            },
        ],
    }))
}
