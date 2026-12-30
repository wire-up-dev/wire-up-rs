use std::collections::BTreeSet;

use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::localization;
use crate::models::Page;
use crate::services::menu_resolver::{BADGE_COLORS, MENU_ICONS};
use crate::services::site_settings::{BUILTIN_MENUS, Menu, SiteSettings, normalize_menu_display};
use crate::services::{field_errors, lucide, settings, text_slug};

pub const ITEM_TYPES: [&str; 4] = ["page", "link", "heading", "account"];
const MAX_ITEMS: usize = 20;
const URL_HINT: &str = "Enter a full URL (https://…), a path (/about), or an anchor link (#contact).";

struct Targets {
    auth: Vec<String>,
    pages: BTreeSet<i64>,
}

pub fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}

pub fn page_value(value: Option<&Value>) -> Option<Value> {
    match value {
        Some(Value::Number(number)) => number.as_i64().map(Value::from),
        Some(Value::String(raw)) if !raw.is_empty() => Some(
            raw.parse::<i64>()
                .map_or_else(|_| Value::String(raw.clone()), Value::from),
        ),
        _ => None,
    }
}

pub async fn auth_pages(settings: &SiteSettings) -> Vec<Value> {
    let mut options = vec![json!({ "value": "auth:login", "label": localization::t("Login").await })];

    if settings.allows_registration() {
        options.push(json!({ "value": "auth:register", "label": localization::t("Register").await }));
    }

    options
}

async fn targets(settings: &SiteSettings) -> laravel::Result<Targets> {
    Ok(Targets {
        auth: auth_pages(settings)
            .await
            .into_iter()
            .filter_map(|option| option["value"].as_str().map(str::to_owned))
            .collect(),
        pages: Page::query().pluck(Page::id).await?.into_iter().collect(),
    })
}

async fn check_item(errors: &mut InvalidInput, base: &str, item: &Value, header: bool, targets: &Targets) {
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
            localization::t("Choose an option from the list.").await,
        );
    }
    if !appearances.contains(&appearance) {
        errors.add(
            format!("{base}.appearance"),
            localization::t("Choose an option from the list.").await,
        );
    }
    if !["_self", "_blank"].contains(&text(item.get("target"))) {
        errors.add(
            format!("{base}.target"),
            localization::t("Choose an option from the list.").await,
        );
    }

    if label.trim().is_empty() && kind != "account" {
        errors.add(
            format!("{base}.label"),
            localization::t("Give this menu item a label.").await,
        );
    } else if label.chars().count() > 100 {
        errors.add(format!("{base}.label"), field_errors::too_long("label", 100).await);
    }

    match page_value(item.get("page_id")) {
        None if kind == "page" => {
            errors.add(
                format!("{base}.page_id"),
                localization::t("Choose a page for this menu item.").await,
            );
        }
        Some(Value::Number(id)) if !id.as_i64().is_some_and(|id| targets.pages.contains(&id)) => {
            errors.add(format!("{base}.page_id"), localization::t("Select a valid page.").await);
        }
        Some(Value::String(raw)) if !targets.auth.contains(&raw) => {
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
        errors.add(format!("{base}.url"), field_errors::too_long("link", 255).await);
    } else if !is_menu_url(url) {
        errors.add(format!("{base}.url"), localization::t(URL_HINT).await);
    }

    let icon = text(item.get("icon"));
    if !icon.is_empty() && !MENU_ICONS.contains(&icon) {
        errors.add(
            format!("{base}.icon"),
            localization::t("Choose an icon from the list.").await,
        );
    }
    if text(item.get("badge")).chars().count() > 20 {
        errors.add(format!("{base}.badge"), field_errors::too_long("badge", 20).await);
    }
    if !BADGE_COLORS.contains(&item.get("badgeColor").and_then(Value::as_str).unwrap_or("zinc")) {
        errors.add(
            format!("{base}.badgeColor"),
            localization::t("Choose an option from the list.").await,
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
                field_errors::too_long("Lucide icon", 60).await,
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

async fn check_items(errors: &mut InvalidInput, base: &str, items: &[Value], header: bool, targets: &Targets) {
    if items.len() > MAX_ITEMS {
        errors.add(
            base.to_owned(),
            localization::t("A menu can have up to 20 items.").await,
        );
    }

    for (position, item) in items.iter().enumerate() {
        check_item(errors, &format!("{base}.{position}"), item, header, targets).await;
    }
}

async fn clean_items(items: &[Value]) -> Value {
    let mut cleaned = Vec::with_capacity(items.len());
    for item in items {
        cleaned.push(clean_item(item).await);
    }

    Value::Array(cleaned)
}

fn items_in<'a>(menu: &'a Value, locale: &str) -> &'a [Value] {
    menu.get("items")
        .and_then(|items| items.get(locale))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub async fn save(menus: &[Value]) -> laravel::Result<()> {
    let locales = localization::active_locale_codes().await?;
    let targets = targets(&SiteSettings::current().await?).await?;
    let mut errors = InvalidInput::new();
    let mut keys = BTreeSet::new();

    for (index, menu) in menus.iter().enumerate() {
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
                field_errors::too_long("menu name", 100).await,
            );
        }

        for locale in &locales {
            let base = format!("menus.{index}.items.{locale}");
            check_items(&mut errors, &base, items_in(menu, locale), key == "header", &targets).await;
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    let mut payload = Vec::new();

    for menu in menus {
        let key = text(menu.get("key")).trim();
        let mut items = Map::new();
        for locale in &locales {
            items.insert(locale.clone(), clean_items(items_in(menu, locale)).await);
        }

        payload.push(json!({
            "key": key,
            "name": text(menu.get("name")).trim(),
            "builtin": BUILTIN_MENUS.contains(&key),
            "display": normalize_menu_display(menu.get("display")),
            "items": items,
        }));
    }

    store(Value::Array(payload)).await
}

async fn store(menus: Value) -> laravel::Result<()> {
    settings::update([("menus".to_owned(), menus)]).await?;

    Ok(())
}

pub async fn set_items(
    key: &str,
    locale: &str,
    items: &[Value],
    display: Option<&Map<String, Value>>,
) -> laravel::Result<Option<Menu>> {
    let settings = SiteSettings::current().await?;
    let mut menus = settings.all_menus();
    let Some(index) = menus.iter().position(|menu| menu.key == key) else {
        return Ok(None);
    };
    let mut errors = InvalidInput::new();
    check_items(&mut errors, "items", items, key == "header", &targets(&settings).await?).await;
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let menu = &mut menus[index];
    let mut by_locale = menu.items.as_object().cloned().unwrap_or_default();
    by_locale.insert(locale.to_owned(), clean_items(items).await);
    menu.items = Value::Object(by_locale);
    if let Some(display) = display {
        let mut merged = json!(menu.display);
        for (field, value) in display {
            merged[field] = value.clone();
        }
        menu.display = normalize_menu_display(Some(&merged));
    }
    let changed = menu.clone();
    store(json!(menus)).await?;

    Ok(Some(changed))
}

pub async fn create(name: &str, key: Option<&str>, display: &Value) -> laravel::Result<Option<Menu>> {
    let mut menus = SiteSettings::current().await?.all_menus();
    let taken = |key: &str| menus.iter().any(|menu| menu.key == key);
    let key = match key {
        Some(key) if taken(key) => return Ok(None),
        Some(key) => key.to_owned(),
        None => {
            let slug = text_slug::slug(name);
            let base = if slug.is_empty() { "menu".to_owned() } else { slug };
            let mut unique = base.clone();
            let mut counter = 1;
            while taken(&unique) {
                counter += 1;
                unique = format!("{base}-{counter}");
            }
            unique
        }
    };
    let menu = Menu {
        key,
        name: name.to_owned(),
        builtin: false,
        display: normalize_menu_display(Some(display)),
        items: json!([]),
    };
    menus.push(menu.clone());
    store(json!(menus)).await?;

    Ok(Some(menu))
}
