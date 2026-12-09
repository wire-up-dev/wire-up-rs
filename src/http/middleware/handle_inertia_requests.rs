use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::http::handlers::users::photo_url;
use crate::models::User;
use crate::services::admin_shell;

pub struct HandleInertiaRequests;

async fn admin(request: &Request) -> laravel::Result<Option<serde_json::Value>> {
    let Some(user) = request.user::<User>().await? else {
        return Ok(None);
    };
    if !user.can_access_admin().await? {
        return Ok(None);
    }

    let photo = photo_url(&user).await?;

    Ok(Some(admin_shell::navigation(&user, photo).await?))
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            toast => request.session().ok().and_then(|session| session.get::<serde_json::Value>("toast")),
            admin => admin(request).await?,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
