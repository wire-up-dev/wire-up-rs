use laravel::mail::{self, Address, Mailable, Message};
use laravel::model::{create, update};
use laravel::queue;
use laravel::rate_limit::{self, Limit};
use laravel::view::{data, view};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::config::services::Slack;
use crate::jobs::PostSubmissionToSlack;
use crate::localization;
use crate::models::behaviours::truthy;
use crate::models::{Block, Submission};
use crate::services::bookings::BookingSettings;
use crate::services::mail_frame::{self, MailFrame};
use crate::services::site_forms::localized;
use crate::services::site_settings::SiteSettings;
use crate::services::viewer_clock;
use crate::services::webhooks::{self, WebhookEvent};

pub const AUTO_REPLIES_PER_HOUR: u32 = 3;

#[derive(Debug, Default)]
pub struct NewSubmission {
    pub page_id: Option<i64>,
    pub block_id: Option<i64>,
    pub r#type: &'static str,
    pub form_name: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub subject: Option<String>,
    pub message: Option<String>,
    pub metadata: Option<Value>,
    pub ip: Option<String>,
    pub locale: Option<String>,
    pub country: Option<String>,
}

pub async fn create(attributes: NewSubmission, recipients: &[String]) -> laravel::Result<Submission> {
    let block = match attributes.block_id {
        Some(id) => Block::find(id).await?,
        None => None,
    };
    let submission = create!(Submission {
        page_id: attributes.page_id,
        block_id: block.as_ref().map(|block| block.id),
        r#type: attributes.r#type,
        form_name: attributes.form_name,
        name: attributes.name,
        email: attributes.email,
        phone: attributes.phone,
        subject: attributes.subject,
        message: attributes.message,
        metadata: attributes.metadata,
        ip: attributes.ip,
        locale: attributes.locale,
        country: attributes.country,
    })
    .await?;

    let event = if submission.r#type == Submission::NEWSLETTER {
        WebhookEvent::NewsletterSubscribed
    } else {
        WebhookEvent::SubmissionCreated
    };
    webhooks::dispatch(event, webhooks::submission_data(&submission).await?).await?;

    let settings = SiteSettings::current().await?;

    if !recipients.is_empty() {
        let email = SubmissionReceived::new(&submission, recipients, &settings).await;
        mail::queue(email).await?;
    }

    if submission.r#type != Submission::NEWSLETTER && slack_webhook_url(&settings).is_some() {
        queue::dispatch(PostSubmissionToSlack {
            submission_id: submission.id,
        })
        .await?;
    }

    send_auto_reply(&submission, block.as_ref(), &settings).await?;

    Ok(submission)
}

pub fn slack_webhook_url(settings: &SiteSettings) -> Option<String> {
    let saved = settings.string("slack_webhook_url").trim().to_owned();
    let url = if saved.is_empty() {
        laravel::config()
            .section::<Slack>()
            .webhook_url
            .clone()
            .unwrap_or_default()
    } else {
        saved
    };

    (!url.trim().is_empty()).then(|| url.trim().to_owned())
}

async fn send_auto_reply(
    submission: &Submission,
    block: Option<&Block>,
    settings: &SiteSettings,
) -> laravel::Result<()> {
    let email = submission.email.as_deref().unwrap_or_default().trim().to_lowercase();

    if submission.r#type != Submission::CONTACT || email.is_empty() || !settings.mail_configured() {
        return Ok(());
    }

    let Some(content) = block.and_then(|block| block.content.as_ref()) else {
        return Ok(());
    };
    if !content.get("autoReply").is_some_and(truthy) {
        return Ok(());
    }

    let key = format!("contact-auto-reply:{}", hex::encode(Sha256::digest(email.as_bytes())));
    let limit = Limit::per_hour(AUTO_REPLIES_PER_HOUR);
    if rate_limit::check(&key, limit).await?.is_err() {
        return Ok(());
    }
    rate_limit::hit(&key, limit).await?;

    let locale = submission.locale.clone().unwrap_or_else(localization::default_locale);
    let reply = localization::with_locale(&locale, SubmissionAutoReply::new(&email, content, settings)).await;
    mail::queue(reply).await?;

    Ok(())
}

fn metadata(submission: &Submission) -> serde_json::Map<String, Value> {
    match &submission.metadata {
        Some(Value::Object(metadata)) => metadata.clone(),
        _ => serde_json::Map::new(),
    }
}

pub async fn mark_replied(submission: &Submission, replied: bool) -> laravel::Result<bool> {
    if submission.r#type == Submission::NEWSLETTER || submission.replied_at().is_some() == replied {
        return Ok(false);
    }

    let mut metadata = metadata(submission);
    if replied {
        let at = laravel::now().strftime("%Y-%m-%dT%H:%M:%S%:z").to_string();
        metadata.insert("replied".to_owned(), json!({ "at": at }));
    } else {
        metadata.remove("replied");
    }

    update!(Submission::query().filter(Submission::id.eq(submission.id)) {
        metadata: Some(Value::Object(metadata)),
        read_at: submission.read_at.or_else(|| replied.then(|| laravel::now().timestamp())),
    })
    .await?;

    Ok(true)
}

pub async fn mark_newsletter(
    submission: &Submission,
    provider: &str,
    status: &str,
    error: Option<&str>,
) -> laravel::Result<()> {
    let mut metadata = metadata(submission);
    metadata.insert(
        "newsletter".to_owned(),
        json!({
            "provider": provider,
            "status": status,
            "error": error,
            "at": laravel::now().strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        }),
    );

    update!(Submission::query().filter(Submission::id.eq(submission.id)) {
        metadata: Some(Value::Object(metadata)),
    })
    .await?;

    Ok(())
}

fn clean(value: &str) -> String {
    value.replace('|', "/").split_whitespace().collect::<Vec<_>>().join(" ")
}

pub async fn rows(submission: &Submission) -> Vec<(String, String)> {
    let mut rows = Vec::new();

    for (label, value) in [
        ("Name", &submission.name),
        ("Email", &submission.email),
        ("Phone", &submission.phone),
        ("Subject", &submission.subject),
    ] {
        if let Some(value) = value.as_deref().filter(|value| !value.is_empty()) {
            rows.push((localization::t(label).await, clean(value)));
        }
    }

    for (_, field) in submission.ordered_metadata() {
        let label = field.get("label").and_then(Value::as_str).unwrap_or_default();
        let value = match field.get("value") {
            None | Some(Value::Null) => continue,
            Some(Value::Bool(true)) => localization::t("Yes").await,
            Some(Value::Bool(false)) => localization::t("No").await,
            Some(Value::String(text)) if text.is_empty() => continue,
            Some(Value::String(text)) => clean(text),
            Some(other) => clean(&other.to_string()),
        };
        if label.is_empty() {
            continue;
        }
        rows.push((label.to_owned(), value));
    }

    rows
}

pub async fn subject(submission: &Submission) -> String {
    match submission.form_name.as_deref().filter(|name| !name.is_empty()) {
        Some(form) => localization::t_with("New submission from :form", &[("form", form)]).await,
        None => localization::t("New contact form submission").await,
    }
}

pub fn inbox_url(submission: &Submission) -> String {
    format!(
        "{}/admin/inbox/{}",
        laravel::config().app.url.trim_end_matches('/'),
        submission.id
    )
}

pub fn sender(settings: &SiteSettings) -> Address {
    let saved = settings.string("mail_from_address");
    let email = if saved.trim().is_empty() {
        laravel::config().mail.from.email().to_owned()
    } else {
        saved
    };

    Address::new(email).with_name(settings.brand_name())
}

pub struct SubmissionReceived {
    recipients: Vec<String>,
    from: Address,
    reply_to: Option<String>,
    subject: String,
    frame: MailFrame,
    data: Value,
}

impl SubmissionReceived {
    pub async fn new(submission: &Submission, recipients: &[String], settings: &SiteSettings) -> Self {
        let reply_to = submission.email.clone().filter(|email| !email.trim().is_empty());
        let message = submission.message.clone().unwrap_or_default();
        let rows: Vec<Value> = rows(submission)
            .await
            .into_iter()
            .map(|(label, value)| json!({ "label": label, "value": value }))
            .collect();
        let subject = subject(submission).await;

        Self {
            frame: mail_frame::current().await,
            recipients: recipients.to_vec(),
            from: sender(settings),
            data: json!({
                "heading": subject,
                "intro": localization::t("You received a new submission via your website.").await,
                "field": localization::t("Field").await,
                "details": localization::t("Details").await,
                "rows": rows,
                "message_label": localization::t("Message").await,
                "message": message,
                "view_label": localization::t("View message").await,
                "view_url": inbox_url(submission),
                "reply": match &reply_to {
                    Some(email) => localization::t_with("Or reply directly to :email", &[("email", email)]).await,
                    None => String::new(),
                },
                "received": localization::t_with(
                    "Received :date",
                    &[(
                        "date",
                        &viewer_clock::emailed(submission.created_at, &BookingSettings(settings).timezone()),
                    )],
                )
                .await,
                "regards": localization::t("Regards,").await,
                "brand": settings.brand_name(),
            }),
            reply_to,
            subject,
        }
    }
}

impl Mailable for SubmissionReceived {
    fn build(&self) -> laravel::Result<Message> {
        let mut message = Message::new()
            .from(self.from.clone())
            .to(self.recipients.clone())
            .subject(self.subject.clone())
            .view(view(
                "mail.submission-received",
                data! { frame => self.frame, details => self.data },
            ));
        if let Some(reply_to) = &self.reply_to {
            message = message.reply_to(reply_to.as_str());
        }

        Ok(message)
    }
}

pub struct SubmissionAutoReply {
    recipient: String,
    from: Address,
    reply_to: String,
    subject: String,
    frame: MailFrame,
    data: Value,
}

impl SubmissionAutoReply {
    pub async fn new(recipient: &str, content: &Value, settings: &SiteSettings) -> Self {
        let subject = crate::blocks::template::plain_text(&localized(content, "autoReplySubject"))
            .trim()
            .to_owned();
        let body = localized(content, "autoReplyMessage");
        let body = if crate::blocks::template::plain_text(&body).trim().is_empty() {
            format!(
                "<p>{}</p>",
                localization::t("We got your message and will reply soon.").await
            )
        } else {
            crate::services::block_html_sanitizer::value(&body)
        };

        Self {
            frame: mail_frame::current().await,
            recipient: recipient.to_owned(),
            from: sender(settings),
            reply_to: settings.contact_email(),
            subject: if subject.is_empty() {
                localization::t("Thanks for your message").await
            } else {
                subject
            },
            data: json!({
                "body": body,
                "regards": localization::t("Regards,").await,
                "brand": settings.brand_name(),
            }),
        }
    }
}

impl Mailable for SubmissionAutoReply {
    fn build(&self) -> laravel::Result<Message> {
        let mut message = Message::new()
            .from(self.from.clone())
            .to(self.recipient.as_str())
            .subject(self.subject.clone())
            .view(view(
                "mail.submission-auto-reply",
                data! { frame => self.frame, details => self.data },
            ));
        if !self.reply_to.is_empty() {
            message = message.reply_to(self.reply_to.as_str());
        }

        Ok(message)
    }
}

pub fn slack_escape(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub async fn slack_payload(submission: &Submission) -> Value {
    let subject = subject(submission).await;
    let lines: Vec<String> = rows(submission)
        .await
        .into_iter()
        .map(|(label, value)| format!("*{}:* {}", slack_escape(&label), slack_escape(&value)))
        .collect();
    let message = submission.message.as_deref().unwrap_or_default().trim().to_owned();
    let mut blocks = vec![json!({
        "type": "header",
        "text": { "type": "plain_text", "text": subject, "emoji": true },
    })];

    if !lines.is_empty() {
        blocks.push(json!({ "type": "section", "text": { "type": "mrkdwn", "text": lines.join("\n") } }));
    }
    if !message.is_empty() {
        blocks.push(json!({
            "type": "section",
            "text": { "type": "mrkdwn", "text": format!(">{}", slack_escape(&message).replace('\n', "\n>")) },
        }));
    }
    blocks.push(json!({
        "type": "actions",
        "elements": [{
            "type": "button",
            "text": { "type": "plain_text", "text": localization::t("View in inbox").await, "emoji": true },
            "url": inbox_url(submission),
        }],
    }));

    json!({ "text": subject, "blocks": blocks })
}
