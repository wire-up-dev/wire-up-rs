use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::localization::t;
use crate::models::User;
use crate::services::role_presets::DEVELOPER;

pub const SETTINGS_HOME: &str = "/admin/settings/general";

pub struct Placeholder {
    pub path: &'static str,
    pub title: &'static str,
    pub ability: &'static str,
    pub settings: bool,
}

const fn page(path: &'static str, title: &'static str, ability: &'static str) -> Placeholder {
    Placeholder {
        path,
        title,
        ability,
        settings: false,
    }
}

const fn settings(path: &'static str, title: &'static str, ability: &'static str) -> Placeholder {
    Placeholder {
        path,
        title,
        ability,
        settings: true,
    }
}

pub const PLACEHOLDERS: &[Placeholder] = &[
    page("/admin/categories", "Categories", "categories.view"),
    page("/admin/redirects", "Redirects", "settings.view"),
    settings(SETTINGS_HOME, "General", "settings.view"),
    settings("/admin/settings/identity", "Identity", "settings.view"),
    settings("/admin/settings/social", "Social", "settings.view"),
    settings("/admin/settings/cookie-consent", "Cookie consent", "settings.view"),
    settings("/admin/settings/design", "Design", "settings.view"),
    settings("/admin/settings/menus", "Menus", "settings.view"),
    settings("/admin/settings/content-types", "Content Types", "settings.view"),
    settings("/admin/settings/translations", "Translations", "settings.view"),
    settings("/admin/settings/integrations", "App Integrations", "settings.view"),
    settings("/admin/settings/webhooks", "Webhooks", "settings.view"),
    settings("/admin/settings/updates", "Updates", "settings.view"),
    settings("/admin/settings/backups", "Backups", "settings.view"),
    settings("/admin/settings/export-import", "Export / Import", "settings.view"),
    settings("/admin/settings/developer", "Error reports", DEVELOPER),
    settings("/admin/settings/monitoring", "Monitoring", DEVELOPER),
    settings("/admin/settings/remote-mcp", "Remote MCP", DEVELOPER),
    settings("/admin/settings/errors", "Error log", DEVELOPER),
];

async fn authorize(auth: &Auth<User>, ability: &str) -> laravel::Result<()> {
    let user = auth.user().await?.ok_or_else(|| laravel::abort(403))?;

    if !user.may(ability).await? {
        return Err(laravel::abort(403));
    }

    Ok(())
}

fn render(title: String, settings: bool) -> Page {
    inertia::render("Placeholder", props! { title => title, settings => settings })
}

pub async fn show(auth: Auth<User>, request: Request) -> laravel::Result<Page> {
    let placeholder = PLACEHOLDERS
        .iter()
        .find(|placeholder| placeholder.path == request.path())
        .ok_or_else(|| laravel::abort(404))?;

    authorize(&auth, placeholder.ability).await?;

    Ok(render(t(placeholder.title).await, placeholder.settings))
}

pub async fn settings_home(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.view").await?;

    Ok(Redirect::to(SETTINGS_HOME))
}
