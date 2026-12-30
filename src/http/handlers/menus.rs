use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Map, Value, json};

use crate::http::handlers::content_list::titles;
use crate::http::handlers::users::{authorize, settings_saved};
use crate::localization;
use crate::models::behaviours::HasPublishing;
use crate::models::{Page, User};
use crate::services::content_editor::{LocaleQuery, editor_locales, requested_or_current_locale};
use crate::services::menu_editor::{self, ITEM_TYPES, auth_pages, page_value, text};
use crate::services::menu_resolver::{BADGE_COLORS, MENU_ICONS};
use crate::services::site_settings::SiteSettings;

#[laravel::input]
#[validate(anyone)]
pub struct MenusForm {
    #[serde(default)]
    menus: Vec<Value>,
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

pub async fn edit(auth: Auth<User>, Query(query): Query<LocaleQuery>) -> laravel::Result<InertiaPage> {
    let language_options = editor_locales().await?;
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
            locale => requested_or_current_locale(&query.locale, &language_options),
            locales => language_options,
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<MenusForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    menu_editor::save(&form.menus).await?;

    Ok(settings_saved().await)
}
