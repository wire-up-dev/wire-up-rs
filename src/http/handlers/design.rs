use laravel::auth::Auth;
use laravel::axum::http::StatusCode;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Map, Value, json};

use crate::http::handlers::users::{authorize, settings_saved};
use crate::http::handlers::{auth, site};
use crate::models::User;
use crate::services::site_settings::SiteSettings;
use crate::services::{design_settings, previews};
use crate::theme::{self, Choice};

fn table(entries: &[(&str, &str)]) -> Vec<Value> {
    entries
        .iter()
        .map(|(key, value)| json!({ "key": key, "value": value }))
        .collect()
}

fn layouts(entries: &[Choice]) -> Vec<Value> {
    entries
        .iter()
        .map(|choice| json!({ "key": choice.key, "label": choice.label }))
        .collect()
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let form = design_settings::form(&settings).await?;
    let options = json!({
        "presets": theme::PRESETS.iter().map(|preset| json!({
            "key": preset.key,
            "label": preset.label,
            "colors": design_settings::palette_json(&theme::palette(preset.colors)),
            "colors_dark": design_settings::palette_json(&theme::palette(preset.colors_dark)),
        })).collect::<Vec<_>>(),
        "slots": theme::SLOTS.iter().map(|slot| json!({
            "key": slot.key,
            "label": slot.label,
            "group": slot.group,
            "optional": slot.optional,
        })).collect::<Vec<_>>(),
        "fonts": theme::FONTS.iter().map(|font| json!({
            "key": font.key,
            "label": font.label,
            "stack": font.stack,
            "google": font.google,
        })).collect::<Vec<_>>(),
        "heading_sizes": table(&theme::HEADING_SIZES),
        "body_sizes": table(&theme::BODY_SIZES),
        "body_leadings": table(&theme::BODY_LEADINGS),
        "list_indents": table(&theme::LIST_INDENTS),
        "radii": table(&theme::RADII),
        "button_radii": table(&theme::BUTTON_RADII),
        "border_widths": table(&theme::BORDER_WIDTHS),
        "containers": table(&theme::CONTAINERS),
        "block_spacings": table(&theme::BLOCK_SPACINGS),
        "element_sizes": table(&theme::ELEMENT_SIZES),
        "nav_hover_states": table(&theme::NAV_HOVER_STATES),
        "header_layouts": layouts(&theme::HEADER_LAYOUTS),
        "footer_layouts": layouts(&theme::FOOTER_LAYOUTS),
        "auth_layouts": layouts(&theme::AUTH_LAYOUTS),
        "limits": design_settings::NUMBERS.iter().map(|(field, min, max, _)| (field.to_string(), json!({ "min": min, "max": max }))).collect::<Map<_, _>>(),
    });
    Ok(inertia::render(
        "Settings/Design",
        props! {
            form => Value::Object(form),
            options => options,
            has_homepage => settings.home_page(false).await?.is_some(),
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct DesignSettings {
    #[serde(default)]
    design: Map<String, Value>,
}

pub async fn preview(auth: Auth<User>, form: ValidRequest<DesignSettings>) -> laravel::Result<StatusCode> {
    let viewer = authorize(&auth, "settings.view").await?;
    let design = design_settings::checked(&form.design, false)
        .await?
        .into_iter()
        .collect();
    previews::store_design(&design, viewer.id).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn show_preview(
    auth: Auth<User>,
    Params(shown): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let viewer = authorize(&auth, "settings.view").await?;
    let design = previews::design(viewer.id).await?.ok_or_else(|| laravel::abort(404))?;
    previews::show_design(design);

    let response = match shown.as_str() {
        "homepage" => {
            let home = SiteSettings::current()
                .await?
                .home_page(false)
                .await?
                .ok_or_else(|| laravel::abort(404))?;

            site::render_page(home, None, auth, request).await?
        }
        "sample" => site::render_sample(auth, request).await?,
        "sign-in" => auth::preview_login(auth, request).await?,
        _ => return Err(laravel::abort(404)),
    };

    Ok(response
        .with_header("x-robots-tag", "noindex")
        .with_header("cache-control", "private, no-store"))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<DesignSettings>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    design_settings::save(&form.design).await?;

    Ok(settings_saved().await)
}
