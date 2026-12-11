use laravel::auth::Auth;
use laravel::prelude::*;

use crate::models::User;
use crate::services::image_service;

pub async fn show(Params((options, path)): Params<(String, String)>, request: Request) -> laravel::Result<Response> {
    if !image_service::has_valid_signature(request.path(), request.uri().query()) {
        return Err(laravel::abort(404));
    }

    image_service::respond(&options, &path, request.ip()).await
}

pub async fn preview(
    auth: Auth<User>,
    Params((options, path)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    auth.user().await?.ok_or_else(|| laravel::abort(403))?;

    image_service::respond(&options, &path, request.ip()).await
}

pub async fn wire_up_mail_logo() -> Response {
    crate::services::mail_frame::WIRE_UP_LOGO
        .to_vec()
        .into_response()
        .with_header("content-type", "image/png")
        .with_header("cache-control", "public, max-age=2592000, s-maxage=2592000")
}
