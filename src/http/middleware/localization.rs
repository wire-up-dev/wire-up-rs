use laravel::axum::extract::OriginalUri;
use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;

use crate::localization;

#[middleware]
pub async fn set_locale(request: Request, next: Next) -> Response {
    let segment = localization::first_segment(request.path()).to_owned();

    if segment.is_empty() || !localization::is_active_locale(&segment).await {
        return next.run(request).await;
    }

    if segment == localization::default_locale() {
        if is_write(request.method()) {
            return next.run(request).await;
        }

        let path_and_query = request
            .uri()
            .path_and_query()
            .map_or_else(|| request.path().to_owned(), ToString::to_string);
        let target = localization::strip_default_locale(&path_and_query);

        return Redirect::to(target)
            .into_response()
            .with_header("vary", "Accept-Language");
    }

    localization::set_current_locale(&segment);

    let mut request = request.into_http();
    let stripped = localization::without_first_segment(request.uri().path());
    let target = match request.uri().query() {
        Some(query) => format!("{stripped}?{query}"),
        None => stripped,
    };
    if let Ok(uri) = target.parse::<laravel::axum::http::Uri>() {
        request.extensions_mut().insert(OriginalUri(uri.clone()));
        *request.uri_mut() = uri;
    }

    next.run(Request::from_http(request)).await
}

#[middleware]
pub async fn share_locale(request: Request, next: Next) -> Response {
    let locale = localization::current_locale();

    laravel::view::share("locale", &locale);
    laravel::view::share("locale_dir", localization::locale_direction(Some(&locale)).await);
    laravel::view::share(localization::UI_STRINGS_VIEW_KEY, localization::ui_lines(&locale).await);

    next.run(request).await
}

fn is_write(method: &Method) -> bool {
    [Method::POST, Method::PUT, Method::PATCH, Method::DELETE].contains(method)
}
