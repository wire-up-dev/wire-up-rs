use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::http::handlers::users::{photo_url, toast};
use crate::localization;
use crate::models::User;
use crate::services::{admin_shell, bookings};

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

fn flash_toast(session: &Session) -> Option<serde_json::Value> {
    session
        .get::<serde_json::Value>("toast")
        .or_else(|| {
            session
                .get::<String>("warning")
                .map(|text| toast(text, "warning", None))
        })
        .or_else(|| session.get::<String>("status").map(|text| toast(text, "success", None)))
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            toast => request.session().ok().and_then(flash_toast),
            admin => admin(request).await?,
            default_locale => localization::default_locale(),
            twelve_hour => bookings::twelve_hour(&localization::current_locale()),
            day_first => bookings::day_first(&localization::current_locale()),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
