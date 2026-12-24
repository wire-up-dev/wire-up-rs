use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::http::handlers::users::toast;
use crate::localization::t;
use crate::services::settings;

const PREFIX: &str = "/admin/settings/";

const WITHOUT_SETTINGS: [&str; 8] = [
    "content-types",
    "errors",
    "export-import",
    "roles",
    "activity",
    "updates",
    "webhooks",
    "webhook-deliveries",
];

fn uses_settings(path: &str) -> bool {
    path.strip_prefix(PREFIX).is_some_and(|rest| {
        let section = rest.split('/').next().unwrap_or_default();

        !WITHOUT_SETTINGS.contains(&section) && !rest.ends_with("/download")
    })
}

#[middleware]
pub async fn require_readable_settings(request: Request, next: Next) -> laravel::Result<Response> {
    if !uses_settings(request.path()) {
        return Ok(next.run(request).await);
    }

    let Some(failure) = settings::read_failure().await? else {
        return Ok(next.run(request).await);
    };

    laravel::report(laravel::Error::msg(format!("The settings can’t be read: {failure}")));

    if request.expects_json() && request.header("x-inertia").is_none() {
        return Err(laravel::abort(503));
    }

    if request.method().is_safe() {
        let message = t("Your settings can’t be read right now. Try again in a minute.").await;

        return Ok(Redirect::to("/admin")
            .with("toast", toast(message, "danger", None))
            .into_response());
    }

    let message = t("Your settings can’t be read right now, so nothing was saved. Try again in a minute.").await;
    let mut errors = InvalidInput::new();
    errors.add("settings", &message);

    Ok(Redirect::back()
        .with_errors(errors)
        .with("toast", toast(message, "danger", None))
        .into_response())
}
