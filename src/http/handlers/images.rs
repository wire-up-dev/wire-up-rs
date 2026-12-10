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
