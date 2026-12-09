use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;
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
