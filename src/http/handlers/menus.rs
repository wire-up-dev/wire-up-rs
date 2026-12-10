use std::collections::BTreeSet;

use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Map, Value, json};

use crate::http::handlers::content_list::titles;
use crate::http::handlers::users::{authorize, toast};
use crate::localization;
use crate::models::behaviours::HasPublishing;
use crate::models::{Page, User};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::content_editor::editor_locales;
use crate::services::menu_resolver::{BADGE_COLORS, MENU_ICONS};
use crate::services::site_settings::{BUILTIN_MENUS, SiteSettings, normalize_menu_display};
use crate::services::{lucide, settings};

const ITEM_TYPES: [&str; 4] = ["page", "link", "heading", "account"];
const MAX_ITEMS: usize = 20;
const URL_HINT: &str = "Enter a full URL (https://…), a path (/about), or an anchor link (#contact).";

#[laravel::input]
#[validate(anyone)]
pub struct MenusForm {
    #[serde(default)]
    menus: Vec<Value>,
}

fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}

fn page_value(value: Option<&Value>) -> Option<Value> {
    match value {
        Some(Value::Number(number)) => number.as_i64().map(Value::from),
        Some(Value::String(raw)) if !raw.is_empty() => Some(
            raw.parse::<i64>()
                .map_or_else(|_| Value::String(raw.clone()), Value::from),
        ),
        _ => None,
    }
}

fn editor_item(item: &Value) -> Value {
    let pick = |key: &str, allowed: &[&str], fallback: &str| {
        let value = text(item.get(key));
        if allowed.contains(&value) { value } else { fallback }.to_owned()
    };

    json!({
        "type": pick("type", &ITEM_TYPES, "page"),
        "appearance": pick("appearance", &["link", "button", "icon"], "link"),
        "target": pick("target", &["_self", "_blank"], "_self"),
        "label": text(item.get("label")),
        "page_id": page_value(item.get("page_id")),
        "url": text(item.get("url")),
        "icon": text(item.get("icon")),
        "icon_name": text(item.get("icon_name")),
        "badge": text(item.get("badge")),
        "badgeColor": item.get("badgeColor").and_then(Value::as_str).unwrap_or("zinc"),
    })
}

async fn auth_pages(settings: &SiteSettings) -> Vec<Value> {
    let mut options = vec![json!({ "value": "auth:login", "label": localization::t("Login").await })];

    if settings.allows_registration() {
        options.push(json!({ "value": "auth:register", "label": localization::t("Register").await }));
    }

    options
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let locales = localization::active_locale_codes().await?;
    let menus: Vec<Value> = settings
        .all_menus()
        .into_iter()
        .map(|menu| {
            let items: Map<String, Value> = locales
                .iter()
                .map(|locale| {
                    let items = menu
                        .items
                        .get(locale)
                        .and_then(Value::as_array)
                        .map(|items| items.iter().filter(|item| item.is_object()).map(editor_item).collect())
                        .unwrap_or_default();
                    (locale.clone(), Value::Array(items))
                })
                .collect();

            json!({
                "key": menu.key,
                "name": menu.name,
                "builtin": menu.builtin,
                "display": menu.display,
                "items": items,
            })
        })
        .collect();
    let published: Vec<i64> = Page::query()
        .filter(Page::published())
        .get()
        .await?
        .into_iter()
        .map(|page| page.id)
        .collect();
    let names = titles::<Page>(&published).await?;
    let untitled = localization::t("Untitled").await;
    let pages: Vec<Value> = published
        .iter()
        .map(|id| {
            let title = names.get(id).filter(|title| !title.is_empty()).unwrap_or(&untitled);
            json!({ "id": id, "title": title })
        })
        .collect();

    Ok(inertia::render(
        "Settings/Menus",
        props! {
            menus => menus,
            pages => pages,
            auth_pages => auth_pages(&settings).await,
            icons => MENU_ICONS.to_vec(),
            badge_colors => BADGE_COLORS.to_vec(),
            locale => localization::current_locale(),
            locales => editor_locales().await?,
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

async fn check_item(
    errors: &mut InvalidInput,
    base: &str,
    item: &Value,
    header: bool,
    auth_values: &[String],
    page_ids: &BTreeSet<i64>,
) {
    let kind = text(item.get("type"));
    let appearance = text(item.get("appearance"));
    let label = text(item.get("label"));
    let appearances: &[&str] = if header {
        &["link", "button", "icon"]
    } else {
        &["link", "button"]
    };

    if !ITEM_TYPES.contains(&kind) {
        errors.add(
            format!("{base}.type"),
            localization::t("The selected type is invalid.").await,
        );
    }
    if !appearances.contains(&appearance) {
        errors.add(
            format!("{base}.appearance"),
            localization::t("The selected appearance is invalid.").await,
        );
    }
    if !["_self", "_blank"].contains(&text(item.get("target"))) {
        errors.add(
            format!("{base}.target"),
            localization::t("The selected target is invalid.").await,
        );
    }

    if label.trim().is_empty() && kind != "account" {
        errors.add(
            format!("{base}.label"),
            localization::t("Give this menu item a label.").await,
        );
    } else if label.chars().count() > 100 {
        errors.add(
            format!("{base}.label"),
            localization::t("The label field must not be greater than 100 characters.").await,
        );
    }

    match page_value(item.get("page_id")) {
        None if kind == "page" => {
            errors.add(
                format!("{base}.page_id"),
                localization::t("Choose a page for this menu item.").await,
            );
        }
        Some(Value::Number(id)) if !id.as_i64().is_some_and(|id| page_ids.contains(&id)) => {
            errors.add(format!("{base}.page_id"), localization::t("Select a valid page.").await);
        }
        Some(Value::String(raw)) if !auth_values.contains(&raw) => {
            errors.add(format!("{base}.page_id"), localization::t("Select a valid page.").await);
        }
        _ => {}
    }

    let url = text(item.get("url"));
    if url.is_empty() {
        if kind == "link" {
            errors.add(
                format!("{base}.url"),
                localization::t("Enter a link for this menu item.").await,
            );
        }
    } else if url.chars().count() > 255 {
        errors.add(
            format!("{base}.url"),
            localization::t("The link field must not be greater than 255 characters.").await,
        );
    } else if !is_menu_url(url) {
        errors.add(format!("{base}.url"), localization::t(URL_HINT).await);
    }

    let icon = text(item.get("icon"));
    if !icon.is_empty() && !MENU_ICONS.contains(&icon) {
        errors.add(
            format!("{base}.icon"),
            localization::t("The selected icon is invalid.").await,
        );
    }
    if text(item.get("badge")).chars().count() > 20 {
        errors.add(
            format!("{base}.badge"),
            localization::t("The badge field must not be greater than 20 characters.").await,
        );
    }
    if !BADGE_COLORS.contains(&item.get("badgeColor").and_then(Value::as_str).unwrap_or("zinc")) {
        errors.add(
            format!("{base}.badgeColor"),
            localization::t("The selected badge color is invalid.").await,
        );
    }

    if header {
        let icon_name = text(item.get("icon_name")).trim();

        if icon_name.is_empty() {
            if appearance == "icon" {
                errors.add(
                    format!("{base}.icon_name"),
                    localization::t("Enter a Lucide icon name.").await,
                );
            }
        } else if icon_name.chars().count() > 60 {
            errors.add(
                format!("{base}.icon_name"),
                localization::t("The Lucide icon field must not be greater than 60 characters.").await,
            );
        } else if !lucide::is_valid_name(icon_name) {
            errors.add(
                format!("{base}.icon_name"),
                localization::t("Use only lowercase letters, numbers and hyphens (e.g. shopping-cart).").await,
            );
        } else if lucide::svg(icon_name).await.is_none() {
            errors.add(
                format!("{base}.icon_name"),
                localization::t("No Lucide icon named \":name\". Find names at lucide.dev/icons.")
                    .await
                    .replace(":name", icon_name),
            );
        }
    }
}

fn is_menu_url(url: &str) -> bool {
    let rest_ok = |rest: &str| !rest.chars().any(char::is_whitespace);

    if let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) {
        return !rest.is_empty() && rest_ok(rest);
    }
    if let Some(rest) = url.strip_prefix('#') {
        return !rest.is_empty() && rest_ok(rest);
    }

    url.starts_with('/') && rest_ok(url)
}

async fn clean_item(item: &Value) -> Value {
    let kind = text(item.get("type"));
    let appearance = text(item.get("appearance"));
    let icon_name = if appearance == "icon" {
        text(item.get("icon_name")).trim().to_owned()
    } else {
        String::new()
    };
    let icon_svg = if icon_name.is_empty() {
        String::new()
    } else {
        lucide::svg(&icon_name).await.unwrap_or_default()
    };

    json!({
        "type": kind,
        "appearance": appearance,
        "target": text(item.get("target")),
        "label": text(item.get("label")),
        "page_id": if kind == "page" { page_value(item.get("page_id")) } else { None },
        "url": if kind == "link" { text(item.get("url")) } else { "" },
        "icon": text(item.get("icon")),
        "icon_name": icon_name,
        "icon_svg": icon_svg,
        "badge": text(item.get("badge")),
        "badgeColor": item.get("badgeColor").and_then(Value::as_str).unwrap_or("zinc"),
    })
}

pub async fn update(auth: Auth<User>, form: ValidRequest<MenusForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let settings = SiteSettings::current().await?;
    let locales = localization::active_locale_codes().await?;
    let auth_values: Vec<String> = auth_pages(&settings)
        .await
        .into_iter()
        .filter_map(|option| option["value"].as_str().map(str::to_owned))
        .collect();
    let page_ids: BTreeSet<i64> = Page::query().get().await?.into_iter().map(|page| page.id).collect();
    let mut errors = InvalidInput::new();
    let mut keys = BTreeSet::new();

    for (index, menu) in form.menus.iter().enumerate() {
        let key = text(menu.get("key")).trim();
        let name = text(menu.get("name")).trim();

        if key.is_empty() || !keys.insert(key.to_owned()) {
            errors.add(
                format!("menus.{index}.name"),
                localization::t("This menu could not be saved. Reload the page and try again.").await,
            );
        }
        if name.is_empty() {
            errors.add(
                format!("menus.{index}.name"),
                localization::t("Give this menu a name.").await,
            );
        } else if name.chars().count() > 100 {
            errors.add(
                format!("menus.{index}.name"),
                localization::t("The menu name field must not be greater than 100 characters.").await,
            );
        }

        for locale in &locales {
            let base = format!("menus.{index}.items.{locale}");
            let items = menu
                .get("items")
                .and_then(|items| items.get(locale))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            if items.len() > MAX_ITEMS {
                errors.add(base.clone(), localization::t("A menu can have up to 20 items.").await);
            }

            for (position, item) in items.iter().enumerate() {
                check_item(
                    &mut errors,
                    &format!("{base}.{position}"),
                    item,
                    key == "header",
                    &auth_values,
                    &page_ids,
                )
                .await;
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    let mut payload = Vec::new();

    for menu in &form.menus {
        let key = text(menu.get("key")).trim();
        let mut items = Map::new();

        for locale in &locales {
            let mut cleaned = Vec::new();

            for item in menu
                .get("items")
                .and_then(|items| items.get(locale))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                cleaned.push(clean_item(item).await);
            }

            items.insert(locale.clone(), Value::Array(cleaned));
        }

        payload.push(json!({
            "key": key,
            "name": text(menu.get("name")).trim(),
            "builtin": BUILTIN_MENUS.contains(&key),
            "display": normalize_menu_display(menu.get("display")),
            "items": items,
        }));
    }

    let changed = settings::set([("menus".to_owned(), Value::Array(payload))]).await?;

    if !changed.is_empty() {
        entry(ActivityEvent::SettingsUpdated)
            .properties(json!({ "keys": changed }))
            .record()
            .await;
    }

    Ok(Redirect::back().with(
        "toast",
        toast(localization::t("Menus have been updated.").await, "success", None),
    ))
}
