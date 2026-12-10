use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::services::webhooks::{self, WebhookEvent};

#[model]
pub struct Webhook {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub secret: String,
    pub events: Json<Vec<String>>,
    pub active: bool,
    pub last_status: Option<u32>,
    pub last_error: Option<String>,
    pub last_delivered_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Webhook {
    pub const DELIVERIES_KEPT: u64 = 50;

    pub fn plain_secret(&self) -> String {
        laravel::crypt::decrypt_string(&self.secret).unwrap_or_default()
    }

    pub fn subscribes_to(&self, event: WebhookEvent) -> bool {
        event == WebhookEvent::Ping || self.events.0.iter().any(|value| value == event.value())
    }
}

#[model]
pub struct WebhookDelivery {
    pub id: i64,
    pub uuid: String,
    pub webhook_id: i64,
    pub event: String,
    pub payload: Value,
    pub status_code: Option<u32>,
    pub response_excerpt: Option<String>,
    pub error: Option<String>,
    pub attempts: u32,
    pub delivered_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl WebhookDelivery {
    pub fn succeeded(&self) -> bool {
        self.delivered_at.is_some()
    }
}

#[factory(Webhook)]
pub struct WebhookFactory;

impl WebhookFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Webhook> {
        create!(Webhook {
            name: fake.word(),
            url: "https://hooks.example.com/wire-up",
            secret: laravel::crypt::encrypt_string(&webhooks::generate_secret()).unwrap_or_default(),
            events: Json(vec![WebhookEvent::SubmissionCreated.value().to_owned()]),
            active: true,
        })
    }
}
