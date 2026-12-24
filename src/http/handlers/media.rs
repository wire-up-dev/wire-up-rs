use std::collections::HashSet;
use std::io::Write;

use laravel::auth::Auth;
use laravel::http::{File, UploadedFile};
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::localization;
use crate::models::{Media, User};
use crate::services::media_store::{self, IncomingFile, MediaKind, UploadDetails, UploadError};
use crate::services::search_words::every_word;
use crate::services::site_bundle::media_disk;
use crate::services::site_exporter::zip_error;
use crate::services::{media_usage, pexels};

const PER_PAGE: u64 = 20;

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
    types: Option<String>,
    #[serde(default)]
    private: bool,
}

#[laravel::query]
pub struct FileQuery {
    #[default]
    download: bool,
}

#[laravel::query]
pub struct LibraryQuery {
    #[default]
    search: String,
    #[default]
    r#type: String,
    #[default]
    types: String,
    #[default]
    usage: String,
    #[default]
    offset: u64,
}

#[laravel::query]
pub struct PexelsQuery {
    #[default]
    query: String,
    #[default]
    kind: String,
    #[default]
    page: u32,
}

#[laravel::input]
#[validate(anyone)]
pub struct PexelsImport {
    #[serde(default)]
    kind: String,
    #[validate(required)]
    id: i64,
}

#[laravel::query]
pub struct LookupQuery {
    #[default]
    etag: String,
}

#[laravel::query]
pub struct DownloadQuery {
    #[default]
    ids: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct MediaChanges {
    #[serde(default)]
    alt_text: Option<String>,
    #[serde(default)]
    private: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct Selection {
    #[serde(default)]
    ids: Vec<i64>,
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

pub async fn index(auth: Auth<User>, Query(filters): Query<LibraryQuery>) -> laravel::Result<Json<Value>> {
    staff(&auth).await?;
    let mut query = Media::query();

    if !filters.types.trim().is_empty() {
        let kinds: Vec<&str> = accepted_kinds(&filters.types)
            .into_iter()
            .map(MediaKind::value)
            .collect();
        query = query.filter(Media::r#type.is_in(kinds));
    }
    if let Some(kind) = MediaKind::from_value(&filters.r#type) {
        query = query.filter(Media::r#type.eq(kind.value()));
    }
    match filters.usage.as_str() {
        "unused" => query = query.filter(Media::id.is_in(media_usage::unused_ids().await?)),
        "used" => query = query.filter(Media::id.is_not_in(media_usage::unused_ids().await?)),
        _ => {}
    }
    let search = filters.search.trim();
    if !search.is_empty() {
        query = query.filter(every_word(search, |word| {
            let pattern = format!("%{word}%");

            Media::filename.like(pattern.clone()) | Media::alt_text.like(pattern)
        }));
    }

    let total = query.count().await?;
    let items = query
        .order_by(Media::created_at.desc())
        .order_by(Media::id.desc())
        .offset(filters.offset)
        .limit(PER_PAGE)
        .get()
        .await?;
    let shown = filters.offset + items.len() as u64;

    Ok(Json(json!({
        "items": items.iter().map(media_store::media_json).collect::<Vec<_>>(),
        "has_more": shown < total,
        "limits": {
            "image": media_store::upload_cap_kilobytes(&[MediaKind::Image]),
            "video": media_store::upload_cap_kilobytes(&[MediaKind::Video]),
        },
        "pexels": pexels::configured().await,
    })))
}

pub async fn pexels_search(auth: Auth<User>, Query(query): Query<PexelsQuery>) -> laravel::Result<Json<Value>> {
    staff(&auth).await?;
    let kind = pexels::Kind::from_value(&query.kind).unwrap_or(pexels::Kind::Photo);

    Ok(Json(
        match pexels::search(kind, &query.query, query.page.max(1)).await {
            Ok(found) => json!({ "results": found.results, "has_more": found.has_more }),
            Err(error) => json!({
                "results": [],
                "has_more": false,
                "error": localization::t(&error.to_string()).await,
            }),
        },
    ))
}

pub async fn pexels_import(auth: Auth<User>, form: ValidRequest<PexelsImport>) -> laravel::Result<Json<Value>> {
    staff(&auth).await?;
    let kind = pexels::Kind::from_value(&form.kind).unwrap_or(pexels::Kind::Photo);

    match pexels::import(kind, form.id).await {
        Ok(media) => Ok(Json(json!({ "media": media_store::media_json(&media) }))),
        Err(error) => {
            if let pexels::PexelsError::Upload(UploadError::Failed(failure)) = &error {
                tracing::warn!(error = %failure, "Pexels import failed");
            }
            invalid!(id => localization::t(&error.to_string()).await)
        }
    }
}

pub async fn lookup(auth: Auth<User>, Query(query): Query<LookupQuery>) -> laravel::Result<Json<Value>> {
    staff(&auth).await?;
    let media = if query.etag.is_empty() {
        None
    } else {
        Media::query()
            .filter(Media::etag.eq(query.etag.as_str()))
            .first()
            .await?
    };

    Ok(Json(json!({ "media": media.as_ref().map(media_store::media_json) })))
}

pub async fn update(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<MediaChanges>,
) -> laravel::Result<Json<Value>> {
    staff(&auth).await?;
    let mut media = Media::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let alt_text = form.alt_text.as_deref().unwrap_or_default().trim().to_owned();

    if alt_text.chars().count() > 255 {
        let message = if media.r#type == MediaKind::Image.value() {
            "The description must be 255 characters or fewer."
        } else {
            "The name must be 255 characters or fewer."
        };
        invalid!(alt_text => localization::t(message).await);
    }

    update!(media {
        alt_text: Some(alt_text)
    })
    .await?;
    media_store::set_privacy(media, form.private).await?;
    let media = Media::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    Ok(Json(json!({ "media": media_store::media_json(&media) })))
}

async fn selected(ids: &[i64]) -> laravel::Result<Vec<Media>> {
    let mut media = Media::query().filter(Media::id.is_in(ids.to_vec())).get().await?;
    media.sort_by_key(|item| ids.iter().position(|id| *id == item.id));

    Ok(media)
}

pub async fn usages(auth: Auth<User>, form: ValidRequest<Selection>) -> laravel::Result<Json<Value>> {
    staff(&auth).await?;
    let mut blocked = Vec::new();

    for media in selected(&form.ids).await? {
        let labels = media_usage::labels(&media).await?;
        if !labels.is_empty() {
            blocked.push(json!({ "id": media.id, "filename": media.filename, "labels": labels }));
        }
    }

    Ok(Json(json!({ "blocked": blocked })))
}

pub async fn destroy(auth: Auth<User>, form: ValidRequest<Selection>) -> laravel::Result<Json<Value>> {
    staff(&auth).await?;
    let mut deleted = Vec::new();
    let mut blocked = Vec::new();

    for media in selected(&form.ids).await? {
        let summary = media_store::media_json(&media);
        if media_store::delete(media).await? {
            deleted.push(summary["id"].clone());
        } else {
            blocked.push(summary);
        }
    }

    Ok(Json(json!({ "deleted": deleted, "blocked": blocked })))
}

pub async fn download(auth: Auth<User>, Query(query): Query<DownloadQuery>) -> laravel::Result<Response> {
    staff(&auth).await?;
    let ids: Vec<i64> = query.ids.split(',').filter_map(|id| id.trim().parse().ok()).collect();
    let media = selected(&ids).await?;

    match media.as_slice() {
        [] => Err(laravel::abort(404)),
        [single] => {
            let disk = storage::disk(media_disk(single.is_private))?;
            if !disk.exists(&single.source).await? {
                return Err(laravel::abort(404));
            }

            Ok(disk
                .download(&single.source)?
                .name(download_name(single))
                .into_response())
        }
        many => {
            let name = format!("media-{}.zip", laravel::now().strftime("%Y-%m-%d-%H-%M-%S"));
            let path = std::env::temp_dir().join(format!("{}.zip", laravel::str::uuid()));
            write_zip(&path, many).await?;

            Ok(File::download(path).name(name).delete_after_send().into_response())
        }
    }
}

fn download_name(media: &Media) -> String {
    media
        .filename
        .clone()
        .unwrap_or_else(|| media.source.rsplit('/').next().unwrap_or_default().to_owned())
}

async fn write_zip(path: &std::path::Path, media: &[Media]) -> laravel::Result<()> {
    let mut zip = ZipWriter::new(std::fs::File::create(path)?);
    let options = SimpleFileOptions::default().large_file(true);
    let mut names = HashSet::new();

    for item in media {
        let disk = storage::disk(media_disk(item.is_private))?;
        if !disk.exists(&item.source).await? {
            continue;
        }

        zip.start_file(unique_name(&mut names, &download_name(item)), options)
            .map_err(zip_error)?;
        let mut file = disk.read_stream(&item.source).await?;
        while let Some(chunk) = file.stream.try_next().await? {
            zip.write_all(&chunk)?;
        }
    }

    zip.finish().map_err(zip_error)?;

    Ok(())
}

fn unique_name(names: &mut HashSet<String>, name: &str) -> String {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    let mut candidate = name.to_owned();
    let mut number = 2;

    while !names.insert(candidate.clone()) {
        candidate = format!("{stem} ({number}){extension}");
        number += 1;
    }

    candidate
}

pub async fn store(auth: Auth<User>, form: ValidRequest<Upload>) -> laravel::Result<Json<Value>> {
    staff(&auth).await?;
    let kinds = accepted_kinds(form.types.as_deref().unwrap_or_default());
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

    let thumbnail = form.thumbnail.as_ref().map(IncomingFile::upload);
    let details = UploadDetails {
        width: form.width,
        height: form.height,
        duration: form.duration,
        alt_text: form.alt_text.clone(),
        thumbnail: thumbnail.as_ref(),
        metadata: None,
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

    let name = download_name(&media);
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
