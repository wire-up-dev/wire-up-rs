use crate::services::permissions::{
    self, CREATE, CRUD, DELETE, EDIT, GROUP_COMMUNICATION, GROUP_CONTENT, GROUP_RECORDS, Resource, VIEW,
};

pub const OWNER: &str = "owner";
pub const ADMIN: &str = "admin";
pub const EDITOR: &str = "editor";
pub const AUTHOR: &str = "author";
pub const MEMBER: &str = "member";
pub const DEVELOPER: &str = "developer";

pub const RECORD_TYPE_GRANTEES: [&str; 3] = [ADMIN, EDITOR, AUTHOR];

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub key: &'static str,
    pub name: &'static str,
    pub abilities: Vec<String>,
    pub bypass: bool,
    pub is_protected: bool,
}

pub fn presets(resources: &[Resource]) -> Vec<Preset> {
    vec![
        Preset {
            key: OWNER,
            name: "Owner",
            abilities: Vec::new(),
            bypass: true,
            is_protected: true,
        },
        Preset {
            key: ADMIN,
            name: "Administrator",
            abilities: permissions::ability_keys_of(resources),
            bypass: false,
            is_protected: false,
        },
        Preset {
            key: EDITOR,
            name: "Editor",
            abilities: editor_abilities(resources),
            bypass: false,
            is_protected: false,
        },
        Preset {
            key: AUTHOR,
            name: "Author",
            abilities: author_abilities(resources),
            bypass: false,
            is_protected: false,
        },
        Preset {
            key: MEMBER,
            name: "Member",
            abilities: Vec::new(),
            bypass: false,
            is_protected: true,
        },
        Preset {
            key: DEVELOPER,
            name: "Developer",
            abilities: Vec::new(),
            bypass: true,
            is_protected: true,
        },
    ]
}

pub async fn all() -> laravel::Result<Vec<Preset>> {
    Ok(presets(&permissions::resources().await?))
}

pub async fn find(key: &str) -> laravel::Result<Option<Preset>> {
    Ok(all().await?.into_iter().find(|preset| preset.key == key))
}

pub fn record_type_actions(role_key: &str) -> &'static [&'static str] {
    match role_key {
        ADMIN | EDITOR => &CRUD,
        AUTHOR => &[VIEW, CREATE, EDIT],
        _ => &[],
    }
}

fn editor_abilities(resources: &[Resource]) -> Vec<String> {
    resources
        .iter()
        .flat_map(|resource| match resource.group {
            GROUP_CONTENT | GROUP_RECORDS => resource.abilities(),
            GROUP_COMMUNICATION => vec![resource.ability(VIEW), resource.ability(DELETE)],
            _ => Vec::new(),
        })
        .collect()
}

fn author_abilities(resources: &[Resource]) -> Vec<String> {
    resources
        .iter()
        .filter(|resource| resource.group == GROUP_RECORDS)
        .flat_map(|resource| [VIEW, CREATE, EDIT].map(|action| resource.ability(action)))
        .collect()
}
