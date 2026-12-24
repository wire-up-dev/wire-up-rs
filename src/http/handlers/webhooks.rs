use laravel::auth::Auth;
use laravel::db::Json as JsonColumn;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization::t;
use crate::models::{User, Webhook, WebhookDelivery};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::viewer_clock;
use crate::services::webhooks::{self, WebhookEvent};

const NEW_SECRET: &str = "webhook_secret";
const DELIVERIES_SHOWN: u64 = 20;

#[laravel::input]
#[validate(anyone)]
pub struct WebhookForm {
    name: Option<String>,
    url: Option<String>,
    events: Option<Vec<String>>,
    active: Option<bool>,
}

struct ValidWebhook {
    name: String,
    url: String,
    events: Vec<String>,
    active: bool,
}

async fn validate(form: &WebhookForm) -> laravel::Result<ValidWebhook> {
    let mut errors = InvalidInput::new();
    let name = form.name.as_deref().unwrap_or_default().trim().to_owned();
    let url = form.url.as_deref().unwrap_or_default().trim().to_owned();

    if name.is_empty() {
        errors.add("name", t("Enter a name.").await);
    } else if name.chars().count() > 100 {
        errors.add("name", t("Keep the name under 100 characters.").await);
    }

    if url.is_empty() {
        errors.add("url", t("Enter the address to send to.").await);
    } else if url.chars().count() > 2000 {
        errors.add("url", t("The address is too long.").await);
    } else if !url.to_ascii_lowercase().starts_with("https://") {
        errors.add("url", t("Use an address that starts with https://.").await);
    } else if laravel::http::client::reqwest::Url::parse(&url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_owned))
        .is_none()
    {
        errors.add("url", t("Enter a valid address.").await);
    }

    let mut events: Vec<String> = Vec::new();
    for event in form.events.clone().unwrap_or_default() {
        if !events.contains(&event) {
            events.push(event);
        }
    }
    if events.is_empty() {
        errors.add("events", t("Choose at least one thing to send.").await);
    } else if events
        .iter()
        .any(|event| !WebhookEvent::SUBSCRIBABLE.iter().any(|known| known.value() == event))
    {
        errors.add("events", t("Choose from the listed events.").await);
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(ValidWebhook {
        name,
        url,
        events,
        active: form.active.unwrap_or(true),
    })
}

async fn find(id: i64) -> laravel::Result<Webhook> {
    Webhook::find(id).await?.ok_or_else(|| laravel::abort(404))
}

async fn log(event: ActivityEvent, webhook: &Webhook) {
    entry(event)
        .subject("webhook", webhook.id, &webhook.name)
        .record()
        .await;
}

async fn saved(text: &str) -> Redirect {
    Redirect::back().with("toast", toast(t(text).await, "success", None))
}

fn iso(timestamp: laravel::time::Timestamp) -> String {
    timestamp.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

pub async fn index(auth: Auth<User>, session: Session) -> laravel::Result<Page> {
    let viewer = authorize(&auth, "settings.view").await?;
    let can_edit = viewer.may("settings.edit").await?;

    let mut rows = Vec::new();
    for webhook in Webhook::query().order_by(Webhook::id.desc()).get().await? {
        let mut events = Vec::new();
        for event in &webhook.events.0 {
            events.push(json!({ "value": event, "label": webhooks::label_of(event).await }));
        }
        rows.push(json!({
            "id": webhook.id,
            "name": webhook.name,
            "url": webhook.url,
            "events": events,
            "active": webhook.active,
            "last_status": webhook.last_status,
            "last_error": webhook.last_error,
            "last_delivered_at": webhook.last_delivered_at.map(iso),
            "secret": can_edit.then(|| webhook.plain_secret()),
        }));
    }

    let mut events = Vec::new();
    for event in WebhookEvent::SUBSCRIBABLE {
        events.push(json!({ "value": event.value(), "label": t(event.label()).await }));
    }

    Ok(inertia::render(
        "Settings/Webhooks",
        props! {
            webhooks => rows,
            events => events,
            new_secret => if can_edit { session.get::<String>(NEW_SECRET) } else { None },
            can_edit => can_edit,
        },
    ))
}

pub async fn store(auth: Auth<User>, form: ValidRequest<WebhookForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let valid = validate(&form).await?;
    let secret = webhooks::generate_secret();

    let webhook = create!(Webhook {
        name: valid.name,
        url: valid.url,
        secret: webhooks::encrypted_secret(&secret)?,
        events: JsonColumn(valid.events),
        active: valid.active,
    })
    .await?;
    log(ActivityEvent::WebhookCreated, &webhook).await;

    Ok(Redirect::back().with(NEW_SECRET, secret))
}

pub async fn update(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<WebhookForm>,
) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let webhook = find(id).await?;
    let valid = validate(&form).await?;

    let changed = webhook.name != valid.name
        || webhook.url != valid.url
        || webhook.events.0 != valid.events
        || webhook.active != valid.active;
    if changed {
        update!(Webhook::query().filter(Webhook::id.eq(id)) {
            name: valid.name,
            url: valid.url,
            events: JsonColumn(valid.events),
            active: valid.active,
        })
        .await?;
        log(ActivityEvent::WebhookUpdated, &find(id).await?).await;
    }

    Ok(saved("Webhook saved.").await)
}

pub async fn regenerate_secret(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let webhook = find(id).await?;

    update!(Webhook::query().filter(Webhook::id.eq(id)) {
        secret: webhooks::encrypted_secret(&webhooks::generate_secret())?,
    })
    .await?;
    log(ActivityEvent::WebhookUpdated, &webhook).await;

    Ok(saved("New signing secret created. Update it in the app that receives the webhook.").await)
}

pub async fn toggle(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let webhook = find(id).await?;

    update!(Webhook::query().filter(Webhook::id.eq(id)) {
        active: !webhook.active,
    })
    .await?;
    log(ActivityEvent::WebhookUpdated, &webhook).await;

    Ok(Redirect::back())
}

pub async fn test(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let delivery = webhooks::test(&find(id).await?).await?;

    if delivery.succeeded() {
        return Ok(saved("Test delivered.").await);
    }

    let text = t("The test didn’t go through: :reason")
        .await
        .replace(":reason", delivery.error.as_deref().unwrap_or_default());

    Ok(Redirect::back().with("toast", toast(text, "danger", None)))
}

pub async fn deliveries(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Json<Value>> {
    authorize(&auth, "settings.view").await?;
    let webhook = find(id).await?;

    let mut rows = Vec::new();
    for delivery in WebhookDelivery::query()
        .filter(WebhookDelivery::webhook_id.eq(webhook.id))
        .order_by(WebhookDelivery::id.desc())
        .limit(DELIVERIES_SHOWN)
        .get()
        .await?
    {
        rows.push(json!({
            "id": delivery.id,
            "event": webhooks::label_of(&delivery.event).await,
            "created_at": viewer_clock::shown(delivery.created_at),
            "succeeded": delivery.succeeded(),
            "error": delivery.error,
        }));
    }

    Ok(Json(json!({ "deliveries": rows })))
}

pub async fn redeliver(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let delivery = WebhookDelivery::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    webhooks::redeliver(&delivery).await?;

    Ok(saved("Sent again.").await)
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    if let Some(webhook) = Webhook::find(id).await? {
        log(ActivityEvent::WebhookDeleted, &webhook).await;
        webhook.delete().await?;
    }

    Ok(saved("Webhook deleted.").await)
}
