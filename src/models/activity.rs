use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Activity {
    pub id: i64,
    pub user_id: Option<i64>,
    pub impersonator_id: Option<i64>,
    pub source: String,
    pub event: String,
    pub subject_type: Option<String>,
    pub subject_id: Option<i64>,
    pub subject_label: Option<String>,
    pub properties: Option<serde_json::Value>,
    pub ip: Option<String>,
    pub created_at: Timestamp,
}
