use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::json;

use crate::http::middleware::McpCaller;
use crate::models::User;

pub async fn handle(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let user = auth.user().await?.ok_or_else(|| laravel::abort(401))?;
    let access = request
        .extension::<McpCaller>()
        .map(|caller| caller.token.level().as_str());
    let mut response = Json(json!({
        "error": "The MCP server is not available yet.",
        "user": user.id,
        "access": access,
    }))
    .into_response();
    *response.status_mut() = StatusCode::NOT_IMPLEMENTED;

    Ok(response)
}
