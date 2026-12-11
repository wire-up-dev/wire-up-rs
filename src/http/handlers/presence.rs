use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::cache;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::http::handlers::users::photo_url;
use crate::models::User;
use crate::services::user_guard::UserGuard;

const FRESH_SECONDS: i64 = 45;

#[laravel::input]
#[validate(anyone)]
pub struct PresenceForm {
    #[validate(required, max_length(200))]
    path: String,
    #[serde(default)]
    leave: bool,
}

fn cache_key(path: &str) -> Option<String> {
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    let editable = segments.len() >= 3
        && segments[0] == "admin"
        && segments.iter().all(|segment| {
            !segment.is_empty()
                && segment
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        && segments
            .iter()
            .any(|segment| segment.chars().all(|c| c.is_ascii_digit()));

    editable.then(|| format!("presence:{}", segments.join("/")))
}

pub async fn heartbeat(auth: Auth<User>, form: ValidRequest<PresenceForm>) -> laravel::Result<Json<Value>> {
    let viewer = auth.user().await?.ok_or_else(|| laravel::abort(403))?;
    let Some(key) = cache_key(&form.path) else {
        return Ok(Json(json!({ "editors": [] })));
    };

    let now = laravel::now().timestamp().as_second();
    let mut seen: BTreeMap<i64, i64> = cache::get(&key).await.ok().flatten().unwrap_or_default();
    seen.retain(|_, at| now - *at < FRESH_SECONDS);
    if form.leave {
        seen.remove(&viewer.id);
    } else {
        seen.insert(viewer.id, now);
    }
    cache::put(&key, &seen, (FRESH_SECONDS * 2).seconds()).await?;

    let others: Vec<i64> = seen.keys().copied().filter(|id| *id != viewer.id).collect();
    if others.is_empty() || form.leave {
        return Ok(Json(json!({ "editors": [] })));
    }

    let mut query = User::query().filter(User::id.is_in(others));
    if !viewer.is_developer().await? {
        query = query.filter(User::id.is_not_in(UserGuard::developer_ids().await?));
    }

    let mut editors = Vec::new();
    for user in query.order_by(User::id.asc()).get().await? {
        editors.push(json!({
            "id": user.id,
            "name": user.visible_name(Some(&viewer)).await?,
            "photo_url": photo_url(&user).await?,
        }));
    }

    Ok(Json(json!({ "editors": editors })))
}
