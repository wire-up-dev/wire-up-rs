use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::localization;
use crate::models::User;
use crate::services::activity_log::{self, ActivityArea, Filters};
use crate::services::impersonation;

pub async fn show() -> Page {
    inertia::render("Admin", props! {})
}

pub async fn account_security() -> Page {
    inertia::render("Admin", props! {})
}

pub async fn impersonate(auth: Auth<User>, session: Session, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let actor = auth.user().await?.ok_or_else(|| laravel::abort(403))?;
    let target = User::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    impersonation::start(&auth, &session, &actor, &target).await?;

    Ok(Redirect::to("/account"))
}

#[laravel::query]
pub struct ActivityFilters {
    #[default]
    q: String,
    #[default]
    area: String,
    #[default]
    person: String,
}

pub async fn activity(auth: Auth<User>, Query(query): Query<ActivityFilters>) -> laravel::Result<Page> {
    let viewer = auth.user().await?.ok_or_else(|| laravel::abort(403))?;

    if !viewer.may("activity.view").await? {
        return Err(laravel::abort(403));
    }

    let filters = Filters {
        area: query.area,
        person: query.person,
        search: query.q,
    };
    let activities = activity_log::search(&viewer, &filters).await?;
    let mut areas = Vec::new();
    for area in ActivityArea::ALL {
        areas.push(json!({
            "value": area.value(),
            "label": localization::t(area.label()).await,
            "icon": area.icon(),
        }));
    }
    let mut staff = Vec::new();
    for person in activity_log::staff(&viewer).await? {
        staff.push(json!({ "id": person.id, "name": person.visible_name(Some(&viewer)).await? }));
    }

    Ok(inertia::render(
        "Admin",
        props! {
            activities => activities,
            areas => areas,
            staff => staff,
            filters => json!({ "q": filters.search, "area": filters.area, "person": filters.person }),
        },
    ))
}
