use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde_json::{Map, Value};

#[model]
pub struct ErrorLog {
    pub id: i64,
    pub fingerprint: String,
    pub r#type: String,
    pub message: String,
    pub file: String,
    pub line: u32,
    pub address: Option<String>,
    pub user_id: Option<i64>,
    pub trace: Json<Vec<String>>,
    pub context: Json<Map<String, Value>>,
    pub occurrences: u32,
    pub last_seen_at: Timestamp,
    pub resolved_at: Option<Timestamp>,
    pub resolved_by: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ErrorLog {
    pub const DAYS_KEPT: i64 = 90;

    pub fn is_resolved(&self) -> bool {
        self.resolved_at.is_some()
    }

    pub fn short_type(&self) -> &str {
        short_type(&self.r#type)
    }

    pub fn context_value(&self, key: &str) -> String {
        self.context
            .0
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_owned()
    }

    pub fn version_line(&self) -> String {
        format!(
            "Wire Up {} · Rust · {}",
            self.context_value("version"),
            self.context_value("environment")
        )
    }

    pub fn prompt_text(&self) -> String {
        let mut lines = vec![
            "This error happened on a Wire Up site, a CMS written in Rust with Laravel for Rust, Inertia and Vue. Explain the likely cause and how to fix it.".to_owned(),
            String::new(),
            format!("Error: {}", self.r#type),
            format!("Message: {}", self.message),
            format!("Where: {}:{}", self.file, self.line),
            format!(
                "Request: {}",
                self.address.as_deref().unwrap_or("Command line or queue")
            ),
            format!(
                "Occurrences: {} (first {}, last {})",
                self.occurrences,
                self.created_at.strftime("%b %d, %Y %H:%M"),
                self.last_seen_at.strftime("%b %d, %Y %H:%M")
            ),
            format!(
                "Version: Wire Up {}, Rust, {}",
                self.context_value("version"),
                self.context_value("environment")
            ),
            String::new(),
            "Stack trace:".to_owned(),
        ];
        lines.extend(self.trace.0.iter().cloned());

        lines.join("\n")
    }

    pub async fn unresolved_count() -> laravel::Result<u64> {
        Self::query().filter(Self::resolved_at.is_null()).count().await
    }
}

pub fn short_type(name: &str) -> &str {
    let base = name.split('<').next().unwrap_or(name);

    base.rsplit("::").next().unwrap_or(base)
}

#[factory(ErrorLog)]
pub struct ErrorLogFactory;

impl ErrorLogFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ErrorLog> {
        create!(ErrorLog {
            fingerprint: laravel::str::random(64),
            r#type: "laravel::error::Message",
            message: fake.sentence(),
            file: "src/http/handlers/pages.rs",
            line: 42u32,
            trace: Json(vec![
                "src/http/handlers/pages.rs:42 wireup::http::handlers::pages::index()".to_owned()
            ]),
            context: Json(Map::from_iter([
                ("version".to_owned(), Value::from("0.1.0")),
                ("environment".to_owned(), Value::from("testing")),
            ])),
            occurrences: 1u32,
            last_seen_at: laravel::now(),
        })
    }
}
