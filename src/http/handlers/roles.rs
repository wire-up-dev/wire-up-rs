use std::collections::BTreeSet;

use laravel::auth::Auth;
use laravel::db::Json;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::http::handlers::users::{authorize, toast};
use crate::localization;
use crate::models::{Role, User};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::permissions::{self, CREATE, DELETE, EDIT, USE, VIEW};
use crate::services::role_presets::DEVELOPER;
use crate::services::text_slug;
use crate::services::user_guard::UserGuard;

pub const NAME_REQUIRED: &str = "Give this role a name.";
pub const NOT_HELD: &str = "You can’t change access you don’t have yourself.";
pub const STILL_IN_USE: &str = ":name still has members — reassign them first.";
pub const UPDATED: &str = "Roles have been updated.";

const ACTION_LABELS: [(&str, &str); 5] = [
    (VIEW, "View"),
    (CREATE, "Create"),
    (EDIT, "Edit"),
    (DELETE, "Delete"),
    (USE, "Use"),
];

fn action_label(action: &str) -> &'static str {
    ACTION_LABELS
        .iter()
        .find(|(key, _)| *key == action)
        .map_or("", |(_, label)| label)
}

pub async fn show(auth: Auth<User>) -> laravel::Result<Page> {
    let viewer = authorize(&auth, "roles.view").await?;
    let mut roles = Vec::new();

    for role in Role::query()
        .filter(Role::key.ne(DEVELOPER))
        .order_by(Role::id.asc())
        .get()
        .await?
    {
        roles.push(json!({
            "id": role.id,
            "key": role.key,
            "name": role.name,
            "bypass": role.bypass,
            "is_protected": role.is_protected,
            "abilities": role.abilities.0,
            "members": User::query().filter(User::role_id.eq(role.id)).count().await?,
        }));
    }

    let mut resources = Vec::new();
    for resource in permissions::resources().await? {
        let mut actions = Vec::new();
        for action in &resource.actions {
            actions.push(json!({
                "value": resource.ability(action),
                "label": localization::t(action_label(action)).await,
            }));
        }
        resources.push(json!({ "key": resource.key, "label": resource.label, "actions": actions }));
    }

    Ok(inertia::render(
        "Settings/Roles",
        props! {
            roles => roles,
            resources => resources,
            can_create => viewer.may("roles.create").await?,
            can_edit => viewer.may("roles.edit").await?,
            can_delete => viewer.may("roles.delete").await?,
        },
    ))
}

#[laravel::input]
pub struct RoleInput {
    #[serde(default)]
    id: Option<i64>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    abilities: Vec<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct RolesUpdate {
    #[serde(default)]
    roles: Vec<RoleInput>,
}

fn held_by(guard: &UserGuard, abilities: &BTreeSet<String>, valid: &[String]) -> bool {
    let relevant: Vec<String> = abilities
        .iter()
        .filter(|ability| valid.contains(ability))
        .cloned()
        .collect();

    guard.can_grant(&relevant)
}

pub async fn update(auth: Auth<User>, form: ValidRequest<RolesUpdate>) -> laravel::Result<Redirect> {
    let editor = authorize(&auth, "roles.edit").await?;
    let guard = UserGuard::for_actor(Some(&editor)).await?;
    let valid = permissions::ability_keys().await?;

    for (index, role) in form.roles.iter().enumerate() {
        if role.name.as_deref().unwrap_or_default().trim().is_empty() {
            invalid!(format!("roles.{index}.name") => localization::t(NAME_REQUIRED).await);
        }
    }

    let mut existing = Vec::new();
    for role in &form.roles {
        let current = match role.id {
            Some(id) => Some(Role::find(id).await?.ok_or_else(|| laravel::abort(404))?),
            None => None,
        };

        if current.is_none() && !editor.may("roles.create").await? {
            return Err(laravel::abort(403));
        }

        let locked = current.as_ref().is_some_and(|role| role.bypass || role.is_protected);
        let requested: BTreeSet<String> = role
            .abilities
            .iter()
            .filter(|ability| valid.contains(ability))
            .cloned()
            .collect();
        let held: BTreeSet<String> = current
            .as_ref()
            .map(|role| role.abilities.0.iter().cloned().collect())
            .unwrap_or_default();
        let changed: BTreeSet<String> = requested.symmetric_difference(&held).cloned().collect();

        if !locked && !held_by(&guard, &changed, &valid) {
            invalid!(roles => localization::t(NOT_HELD).await);
        }

        existing.push((current, requested));
    }

    let kept: Vec<i64> = form.roles.iter().filter_map(|role| role.id).collect();
    let removable = Role::query()
        .filter(Role::id.is_not_in(kept) & Role::is_protected.eq(false))
        .get()
        .await?;

    if !removable.is_empty() && !editor.may("roles.delete").await? {
        return Err(laravel::abort(403));
    }
    for role in &removable {
        if !held_by(&guard, &role.abilities.0.iter().cloned().collect(), &valid) {
            invalid!(roles => localization::t(NOT_HELD).await);
        }
        if role.is_in_use().await? {
            invalid!(roles => localization::t(STILL_IN_USE).await.replace(":name", &role.name));
        }
    }

    for role in removable {
        Role::query().filter(Role::id.eq(role.id)).delete().await?;
        entry(ActivityEvent::RoleDeleted)
            .subject("role", role.id, &role.name)
            .record()
            .await;
    }

    for (input, (current, requested)) in form.roles.iter().zip(existing) {
        let name = input.name.as_deref().unwrap_or_default().trim().to_owned();

        match current {
            Some(mut role) => {
                let held: BTreeSet<String> = role.abilities.0.iter().cloned().collect();
                let abilities = if role.bypass || role.is_protected || held == requested {
                    role.abilities.0.clone()
                } else {
                    requested.into_iter().collect()
                };
                let changed = role.name != name || role.abilities.0 != abilities;

                if changed {
                    update!(role {
                        name: name,
                        abilities: Json(abilities)
                    })
                    .await?;
                    entry(ActivityEvent::RoleUpdated)
                        .subject("role", role.id, &role.name)
                        .record()
                        .await;
                }
            }
            None => {
                let role = create!(Role {
                    key: unique_key(&name).await?,
                    name: name,
                    abilities: Json(requested.into_iter().collect::<Vec<_>>()),
                    bypass: false,
                    is_protected: false,
                })
                .await?;
                entry(ActivityEvent::RoleCreated)
                    .subject("role", role.id, &role.name)
                    .record()
                    .await;
            }
        }
    }

    Ok(Redirect::back().with("toast", toast(localization::t(UPDATED).await, "success", None)))
}

async fn unique_key(name: &str) -> laravel::Result<String> {
    let slug = text_slug::slug(name);
    let base = if slug.is_empty() { "role".to_owned() } else { slug };
    let mut key = base.clone();
    let mut suffix = 2;

    while Role::query().filter(Role::key.eq(key.clone())).exists().await? {
        key = format!("{base}-{suffix}");
        suffix += 1;
    }

    Ok(key)
}
