use laravel::db::Condition;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str::Str;
use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::Block;
use crate::models::behaviours::{excerpt, strip_tags};

#[model]
pub struct Submission {
    pub id: i64,
    pub page_id: Option<i64>,
    pub block_id: Option<i64>,
    pub r#type: String,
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
    pub read_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Submission {
    pub const CONTACT: &'static str = "contact";
    pub const NEWSLETTER: &'static str = "newsletter";

    pub fn ordered_metadata(&self) -> Vec<(String, Value)> {
        let Some(Value::Object(metadata)) = &self.metadata else {
            return Vec::new();
        };
        let mut fields: Vec<(String, Value)> = metadata
            .iter()
            .map(|(key, field)| (key.clone(), field.clone()))
            .collect();
        fields.sort_by_key(|(_, field)| field.get("position").and_then(Value::as_i64).unwrap_or(i64::MAX));

        fields
    }

    pub async fn inbox_in_use() -> laravel::Result<bool> {
        Ok(Self::query().exists().await?
            || Block::query()
                .filter(Block::r#type.is_in(vec!["contact-form", "newsletter"]))
                .exists()
                .await?)
    }

    pub async fn unread_count() -> laravel::Result<u64> {
        Self::query().filter(Self::read_at.is_null()).count().await
    }

    pub fn summary(&self, length: usize) -> String {
        self.subject
            .clone()
            .filter(|subject| !subject.is_empty())
            .unwrap_or_else(|| {
                excerpt(
                    &strip_tags(self.message.as_deref().unwrap_or_default()).squish(),
                    length,
                )
            })
    }

    pub fn replied_at(&self) -> Option<&str> {
        self.metadata.as_ref()?.get("replied")?.get("at")?.as_str()
    }

    pub fn replied() -> Condition {
        Self::metadata.path("replied").is_not_null()
    }

    pub fn awaits_reply() -> Condition {
        Self::r#type.ne(Self::NEWSLETTER) & Self::metadata.path("replied").is_null()
    }

    pub fn newsletter_status(&self) -> Option<&str> {
        self.metadata.as_ref()?.get("newsletter")?.get("status")?.as_str()
    }
}

#[factory(Submission)]
pub struct SubmissionFactory;

impl SubmissionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Submission> {
        create!(Submission {
            r#type: Submission::CONTACT,
            name: Some(fake.name()),
            email: Some(fake.email()),
            message: Some(fake.sentence()),
        })
    }
}
