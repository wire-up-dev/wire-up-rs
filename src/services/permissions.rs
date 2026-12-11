use serde::Serialize;

use crate::models::RecordType;

pub const GROUP_CONTENT: &str = "content";
pub const GROUP_RECORDS: &str = "records";
pub const GROUP_COMMUNICATION: &str = "communication";
pub const GROUP_ADMINISTRATION: &str = "administration";
pub const GROUP_SHOP: &str = "shop";
pub const GROUP_BOOKINGS: &str = "bookings";

pub const VIEW: &str = "view";
pub const CREATE: &str = "create";
pub const EDIT: &str = "edit";
pub const DELETE: &str = "delete";
pub const USE: &str = "use";

pub const CRUD: [&str; 4] = [VIEW, CREATE, EDIT, DELETE];

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Resource {
    pub key: String,
    pub label: String,
    pub group: &'static str,
    pub actions: Vec<&'static str>,
}

impl Resource {
    fn new(key: &str, label: &str, group: &'static str, actions: &[&'static str]) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            group,
            actions: actions.to_vec(),
        }
    }

    pub fn ability(&self, action: &str) -> String {
        format!("{}.{action}", self.key)
    }

    pub fn abilities(&self) -> Vec<String> {
        self.actions.iter().map(|action| self.ability(action)).collect()
    }
}

pub fn static_resources() -> Vec<Resource> {
    vec![
        Resource::new("pages", "Pages", GROUP_CONTENT, &CRUD),
        Resource::new("categories", "Categories", GROUP_CONTENT, &CRUD),
        Resource::new("inbox", "Inbox", GROUP_COMMUNICATION, &[VIEW, DELETE]),
        Resource::new("users", "Users", GROUP_ADMINISTRATION, &CRUD),
        Resource::new("settings", "Settings", GROUP_ADMINISTRATION, &[VIEW, EDIT]),
        Resource::new("roles", "Roles", GROUP_ADMINISTRATION, &CRUD),
        Resource::new("assistant", "AI Assistant", GROUP_ADMINISTRATION, &[USE]),
        Resource::new("mcp", "Remote MCP", GROUP_ADMINISTRATION, &[USE]),
        Resource::new("orders", "Orders", GROUP_SHOP, &[VIEW, EDIT]),
        Resource::new("bookings", "Bookings", GROUP_BOOKINGS, &[VIEW, EDIT, DELETE]),
        Resource::new("activity", "Activity log", GROUP_ADMINISTRATION, &[VIEW]),
    ]
}

pub async fn resources() -> laravel::Result<Vec<Resource>> {
    let mut resources = static_resources();
    let Ok(record_types) = RecordType::query().order_by(RecordType::position).get().await else {
        return Ok(resources);
    };

    for record_type in record_types {
        resources.push(Resource {
            key: format!("records.{}", record_type.key),
            label: record_type.display_name().await?,
            group: GROUP_RECORDS,
            actions: CRUD.to_vec(),
        });
    }

    Ok(resources)
}

pub fn ability_keys_of(resources: &[Resource]) -> Vec<String> {
    resources.iter().flat_map(Resource::abilities).collect()
}

pub async fn ability_keys() -> laravel::Result<Vec<String>> {
    Ok(ability_keys_of(&resources().await?))
}

pub async fn is_valid_ability(ability: &str) -> laravel::Result<bool> {
    Ok(ability_keys().await?.iter().any(|key| key == ability))
}
