use std::collections::BTreeSet;

use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, Rule, Rules, ValidRequest};
use serde_json::{Map, Value, json};

use crate::http::handlers::content_list::titles;
use crate::http::handlers::users::{authorize, settings_saved, toast};
use crate::localization::{self, t};
use crate::models::behaviours::HasPublishing;
use crate::models::behaviours::UNPUBLISH_AT;
use crate::models::{Locale, Page, User};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::site_forms::DomainEnding;
use crate::services::site_settings::{CURRENCIES, SiteSettings, currency_for};
use crate::services::{page_cache, settings};

#[laravel::input]
#[validate(anyone)]
pub struct GeneralSettings {
    #[serde(default)]
    languages: Vec<String>,
    home_page_id: Option<i64>,
    contact_email: Option<String>,
    currency: Option<String>,
    #[serde(default)]
    allow_registration: bool,
    #[serde(default)]
    require_two_factor: bool,
    #[serde(default)]
    page_cache: bool,
}

async fn is_email(value: &str) -> bool {
    let input = Map::from_iter([("email".to_owned(), Value::from(value))]);

    Rules::new()
        .field("email", [Rule::email(), Rule::custom(DomainEnding)])
        .validate(&input)
        .await
        .is_ok()
}

async fn homepage_options(configured: Option<i64>) -> laravel::Result<Vec<Value>> {
    let ids: Vec<i64> = Page::query()
        .filter(
            (Page::published() & Page::metadata.path(UNPUBLISH_AT).is_null())
                | Page::id.eq(configured.unwrap_or_default()),
        )
        .get()
        .await?
        .into_iter()
        .map(|page| page.id)
        .collect();
    let names = titles::<Page>(&ids).await?;
    let untitled = t("Untitled").await;

    Ok(ids
        .iter()
        .map(|id| {
            let title = names.get(id).filter(|title| !title.is_empty()).unwrap_or(&untitled);
            json!({ "id": id, "title": title })
        })
        .collect())
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let mut locales = Locale::query().order_by(Locale::name.asc()).get().await?;
    locales.sort_by_key(|locale| !locale.active);
    let languages: Vec<&str> = locales
        .iter()
        .filter(|locale| locale.active)
        .map(|locale| locale.code.as_str())
        .collect();
    let all_locales: Vec<Value> = locales
        .iter()
        .map(|locale| {
            let label = match locale.endonym.as_deref().filter(|endonym| !endonym.is_empty()) {
                Some(endonym) => format!("{} ({endonym})", locale.name),
                None => locale.name.clone(),
            };
            json!({ "code": locale.code, "label": label })
        })
        .collect();
    let home_page_id = settings.home_page(false).await?.map(|page| page.id);
    let currencies: Vec<Value> = CURRENCIES
        .iter()
        .map(|currency| {
            json!({
                "code": currency.code,
                "label": format!("{} — {} ({})", currency.code, currency.name, currency.symbol.trim()),
            })
        })
        .collect();

    Ok(inertia::render(
        "Settings/General",
        props! {
            form => json!({
                "languages": languages,
                "home_page_id": home_page_id,
                "contact_email": settings.contact_email(),
                "currency": settings.currency().await?,
                "allow_registration": settings.allows_registration(),
                "require_two_factor": settings.requires_two_factor(),
                "page_cache": settings.caches_pages(),
            }),
            locales => all_locales,
            pages => homepage_options(home_page_id).await?,
            currencies => currencies,
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

async fn update_languages(codes: &[String]) -> laravel::Result<()> {
    let default = localization::default_locale();
    let mut wanted: Vec<String> = Vec::new();

    for code in codes.iter().chain(std::iter::once(&default)) {
        if !wanted.contains(code) {
            wanted.push(code.clone());
        }
    }

    let before: BTreeSet<String> = Locale::query()
        .filter(Locale::active.eq(true))
        .get()
        .await?
        .into_iter()
        .map(|locale| locale.code)
        .collect();
    let after: BTreeSet<String> = wanted.iter().cloned().collect();

    if before == after {
        return Ok(());
    }

    update!(Locale::query().filter(Locale::code.is_in(wanted.clone())) { active: true }).await?;
    update!(Locale::query().filter(Locale::code.is_not_in(wanted.clone())) { active: false }).await?;
    localization::flush_locales().await;
    page_cache::flush().await?;

    entry(ActivityEvent::LanguagesUpdated)
        .label(&wanted.join(", "))
        .properties(json!({
            "added": after.difference(&before).collect::<Vec<_>>(),
            "removed": before.difference(&after).collect::<Vec<_>>(),
        }))
        .record()
        .await;

    Ok(())
}

pub async fn update(auth: Auth<User>, form: ValidRequest<GeneralSettings>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let mut errors = InvalidInput::new();
    let known: BTreeSet<String> = Locale::query()
        .get()
        .await?
        .into_iter()
        .map(|locale| locale.code)
        .collect();
    let contact_email = form.contact_email.as_deref().unwrap_or_default().trim().to_owned();
    let currency = form.currency.as_deref().unwrap_or_default();
    let home_page = match form.home_page_id {
        Some(id) => Page::find(id).await?,
        None => None,
    };

    if form.languages.is_empty() || form.languages.iter().any(|code| !known.contains(code)) {
        errors.add("languages", t("Select at least one language.").await);
    }

    if home_page.is_none() {
        errors.add("home_page_id", t("Select a homepage.").await);
    } else if home_page.is_some_and(|page| page.unpublish_at().is_some()) {
        errors.add(
            "home_page_id",
            t("This page has a take-down date. Remove it first.").await,
        );
    }

    if !contact_email.is_empty() && (contact_email.len() > 255 || !is_email(&contact_email).await) {
        errors.add("contact_email", t("Enter a valid communication email address.").await);
    }

    if currency_for(currency).is_none() {
        errors.add("currency", t("Select a currency.").await);
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    update_languages(&form.languages).await?;
    settings::update([
        ("home_page_id".to_owned(), json!(form.home_page_id)),
        ("contact_email".to_owned(), json!(contact_email)),
        ("currency".to_owned(), json!(currency)),
        ("allow_registration".to_owned(), json!(form.allow_registration)),
        ("require_two_factor".to_owned(), json!(form.require_two_factor)),
        ("page_cache".to_owned(), json!(form.page_cache)),
    ])
    .await?;

    Ok(settings_saved().await)
}

pub async fn clear_page_cache(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    page_cache::flush().await?;

    Ok(Redirect::back().with(
        "toast",
        toast(t("Saved copies of your pages were cleared.").await, "success", None),
    ))
}
