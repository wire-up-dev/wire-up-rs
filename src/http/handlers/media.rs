use laravel::auth::Auth;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::localization;
use crate::models::{Media, User};
use crate::services::media_store::{self, MediaKind, UploadDetails, UploadError};
use crate::services::site_bundle::media_disk;

#[laravel::input]
#[validate(anyone)]
pub struct Upload {
    #[validate(required)]
    file: UploadedFile,
    thumbnail: Option<UploadedFile>,
    width: Option<u32>,
    height: Option<u32>,
    duration: Option<u64>,
    alt_text: Option<String>,
    #[serde(default)]
    types: String,
    #[serde(default)]
    private: bool,
}

#[laravel::query]
pub struct FileQuery {
    #[default]
    download: bool,
}

async fn staff(auth: &Auth<User>) -> laravel::Result<User> {
    auth.user().await?.ok_or_else(|| laravel::abort(403))
}

fn accepted_kinds(types: &str) -> Vec<MediaKind> {
    let kinds: Vec<MediaKind> = types
        .split(',')
        .filter_map(|kind| MediaKind::from_value(kind.trim()))
        .collect();

    if kinds.is_empty() {
        MediaKind::ALL.to_vec()
    } else {
        kinds
    }
}

pub async fn store(auth: Auth<User>, form: ValidRequest<Upload>) -> laravel::Result<Json<Value>> {
    staff(&auth).await?;
    let kinds = accepted_kinds(&form.types);
    let limit = media_store::upload_cap_kilobytes(&kinds) * 1024;

    if form.file.size() > limit {
        invalid!(file => localization::t_with(
            "It is :size, and the limit is :limit.",
            &[
                ("size", &media_store::readable_size(form.file.size())),
                ("limit", &media_store::readable_size(limit)),
            ],
        ).await);
    }

    if !media_store::detected_mime(&form.file).is_some_and(|mime| media_store::allows_mime(&mime, &kinds)) {
        invalid!(file => localization::t(&UploadError::Unsupported.to_string()).await);
    }

    let details = UploadDetails {
        width: form.width,
        height: form.height,
        duration: form.duration,
        alt_text: form.alt_text.clone(),
        thumbnail: form.thumbnail.as_ref(),
    };

    match media_store::store_upload(&form.file, details, form.private).await {
        Ok(media) => Ok(Json(json!({ "media": media_store::media_json(&media) }))),
        Err(UploadError::Failed(error)) => Err(error),
        Err(error) => invalid!(file => localization::t(&error.to_string()).await),
    }
}

pub async fn file(
    auth: Auth<User>,
    Params(id): Params<i64>,
    Query(query): Query<FileQuery>,
) -> laravel::Result<Response> {
    staff(&auth).await?;
    let media = Media::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let disk = storage::disk(media_disk(media.is_private))?;

    if !disk.exists(&media.source).await? {
        return Err(laravel::abort(404));
    }

    let name = media
        .filename
        .clone()
        .unwrap_or_else(|| media.source.rsplit('/').next().unwrap_or_default().to_owned());
    let response = if query.download {
        disk.download(&media.source)?
    } else {
        disk.response(&media.source)?
    };

    Ok(response
        .name(name)
        .into_response()
        .with_header("cache-control", "private, no-store")
        .with_header("x-robots-tag", "noindex"))
}
