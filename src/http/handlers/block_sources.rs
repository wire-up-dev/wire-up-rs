use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::User;
use crate::services::admin_shell::Access;
use crate::services::block_sources;

#[laravel::query]
pub struct SourceQuery {
    #[default]
    q: String,
    #[default]
    exclude_type: String,
    #[default]
    exclude_id: i64,
}

async fn access(auth: &Auth<User>) -> laravel::Result<Access> {
    let user = auth.user().await?.ok_or_else(|| laravel::abort(403))?;

    Access::of(&user).await
}

pub async fn index(auth: Auth<User>, Query(query): Query<SourceQuery>) -> laravel::Result<Json<Value>> {
    let access = access(&auth).await?;
    let exclude = (query.exclude_id > 0).then_some((query.exclude_type.as_str(), query.exclude_id));

    Ok(Json(
        json!({ "groups": block_sources::search(&access, &query.q, exclude).await? }),
    ))
}

pub async fn show(auth: Auth<User>, Params((kind, id)): Params<(String, i64)>) -> laravel::Result<Json<Value>> {
    let access = access(&auth).await?;
    let source = block_sources::viewable(&access, &kind, id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(Json(block_sources::blocks_of(&access, &source).await?))
}

pub async fn copy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Json<Value>> {
    let access = access(&auth).await?;

    Ok(Json(
        block_sources::copyable(&access, id)
            .await?
            .ok_or_else(|| laravel::abort(404))?,
    ))
}
