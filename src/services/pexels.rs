use laravel::cache;
use laravel::http::client;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::config::services::Pexels;
use crate::models::Media;
use crate::services::media_import::{TemporaryFile, extension_for, sniff};
use crate::services::media_store::{self, UploadDetails, UploadError};
use crate::services::public_url_guard::{self, UrlError};
use crate::services::site_settings::SiteSettings;
use crate::services::text_slug;

const PHOTO_BASE: &str = "https://api.pexels.com/v1";
const VIDEO_BASE: &str = "https://api.pexels.com/videos";
const HOSTS: [&str; 3] = ["images.pexels.com", "videos.pexels.com", "player.vimeo.com"];
const PER_PAGE: u32 = 24;
const MAX_IMAGE_BYTES: u64 = 30 * 1024 * 1024;
const MAX_VIDEO_BYTES: u64 = 150 * 1024 * 1024;
const DOWNLOAD_SECONDS: i64 = 60;
const PEXELS_NEEDLE: &str = "%pexels%";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Photo,
    Video,
}

impl Kind {
    pub fn from_value(value: &str) -> Option<Self> {
        match value {
            "image" => Some(Self::Photo),
            "video" => Some(Self::Video),
            _ => None,
        }
    }

    const fn media_type(self) -> &'static str {
        match self {
            Self::Photo => "image",
            Self::Video => "video",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PexelsError {
    #[error("Add a Pexels API key in Integrations first.")]
    NotConfigured,
    #[error("Pexels didn’t accept the API key. Check it in Integrations.")]
    Rejected,
    #[error("Pexels couldn’t be reached. Try again in a moment.")]
    Unavailable,
    #[error("That Pexels file couldn’t be found.")]
    NotFound,
    #[error("Only files from Pexels can be imported this way.")]
    ForeignHost,
    #[error("Pexels sent an unexpected file type.")]
    UnexpectedType,
    #[error(transparent)]
    Url(#[from] UrlError),
    #[error(transparent)]
    Upload(#[from] UploadError),
}

#[derive(Debug, Default)]
pub struct SearchResults {
    pub results: Vec<Value>,
    pub has_more: bool,
}

pub async fn api_key() -> Option<String> {
    let stored = SiteSettings::current()
        .await
        .map(|settings| settings.string("pexels_api_key"))
        .unwrap_or_default();

    Some(stored)
        .filter(|key| !key.trim().is_empty())
        .or_else(|| laravel::config().section::<Pexels>().key.clone())
        .map(|key| key.trim().to_owned())
        .filter(|key| !key.is_empty())
}

pub async fn configured() -> bool {
    api_key().await.is_some()
}

async fn request(url: &str, query: &[(&str, String)]) -> Result<Value, PexelsError> {
    let key = api_key().await.ok_or(PexelsError::NotConfigured)?;
    let cache_key = format!(
        "pexels:{url}?{}",
        query
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("&")
    );

    if let Ok(Some(cached)) = cache::get::<Value>(&cache_key).await {
        return Ok(cached);
    }

    let response = client::get(url)
        .header("authorization", key)
        .query(query)
        .timeout(15.seconds())
        .retry(2, 100.milliseconds())
        .send()
        .await
        .map_err(
            |error| match error.response().map(|response| response.status().as_u16()) {
                Some(401 | 403) => PexelsError::Rejected,
                Some(404) => PexelsError::NotFound,
                _ => PexelsError::Unavailable,
            },
        )?;
    let body: Value = response.json().map_err(|_| PexelsError::Unavailable)?;

    cache::put(&cache_key, &body, 30.minutes()).await.ok();

    Ok(body)
}

pub async fn search(kind: Kind, query: &str, page: u32) -> Result<SearchResults, PexelsError> {
    let query = query.trim();
    let endpoint = match (kind, query.is_empty()) {
        (Kind::Photo, true) => format!("{PHOTO_BASE}/curated"),
        (Kind::Photo, false) => format!("{PHOTO_BASE}/search"),
        (Kind::Video, true) => format!("{VIDEO_BASE}/popular"),
        (Kind::Video, false) => format!("{VIDEO_BASE}/search"),
    };
    let mut parameters = vec![("page", page.max(1).to_string()), ("per_page", PER_PAGE.to_string())];
    if !query.is_empty() {
        parameters.insert(0, ("query", query.to_owned()));
    }

    let body = request(&endpoint, &parameters).await?;
    let list = match kind {
        Kind::Photo => &body["photos"],
        Kind::Video => &body["videos"],
    };

    Ok(SearchResults {
        results: list
            .as_array()
            .map(|items| items.iter().map(|item| normalize(kind, item)).collect())
            .unwrap_or_default(),
        has_more: body["next_page"].as_str().is_some_and(|next| !next.is_empty()),
    })
}

pub async fn find(kind: Kind, id: i64) -> Result<Value, PexelsError> {
    let endpoint = match kind {
        Kind::Photo => format!("{PHOTO_BASE}/photos/{id}"),
        Kind::Video => format!("{VIDEO_BASE}/videos/{id}"),
    };

    Ok(normalize(kind, &request(&endpoint, &[]).await?))
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

pub fn normalize(kind: Kind, item: &Value) -> Value {
    match kind {
        Kind::Photo => {
            let original = text(&item["src"]["original"]);
            let thumb = item["src"]["medium"]
                .as_str()
                .or_else(|| item["src"]["tiny"].as_str())
                .map_or_else(|| original.clone(), str::to_owned);

            json!({
                "id": item["id"].as_i64().unwrap_or_default(),
                "type": "image",
                "thumb": thumb,
                "preview": item["src"]["large"].as_str().map_or_else(|| original.clone(), str::to_owned),
                "width": item["width"].as_u64().unwrap_or_default(),
                "height": item["height"].as_u64().unwrap_or_default(),
                "duration": null,
                "photographer": text(&item["photographer"]),
                "photographer_url": text(&item["photographer_url"]),
                "pexels_url": text(&item["url"]),
                "alt": text(&item["alt"]),
                "avg_color": text(&item["avg_color"]),
                "download_url": original,
            })
        }
        Kind::Video => {
            let files = item["video_files"].as_array().cloned().unwrap_or_default();
            let best = files
                .iter()
                .filter(|file| {
                    file["file_type"] == "video/mp4" && file["link"].as_str().is_some_and(|link| !link.is_empty())
                })
                .max_by_key(|file| file["width"].as_u64().unwrap_or_default())
                .or_else(|| files.first())
                .cloned()
                .unwrap_or(Value::Null);
            let thumb = item["image"]
                .as_str()
                .or_else(|| item["video_pictures"][0]["picture"].as_str())
                .unwrap_or_default()
                .to_owned();

            json!({
                "id": item["id"].as_i64().unwrap_or_default(),
                "type": "video",
                "thumb": thumb,
                "preview": thumb,
                "width": best["width"].as_u64().or_else(|| item["width"].as_u64()).unwrap_or_default(),
                "height": best["height"].as_u64().or_else(|| item["height"].as_u64()).unwrap_or_default(),
                "duration": item["duration"].as_u64().unwrap_or_default(),
                "photographer": text(&item["user"]["name"]),
                "photographer_url": text(&item["user"]["url"]),
                "pexels_url": text(&item["url"]),
                "alt": "",
                "avg_color": "",
                "download_url": text(&best["link"]),
            })
        }
    }
}

async fn already_imported(kind: Kind, id: i64) -> laravel::Result<Option<Media>> {
    Ok(Media::query()
        .filter(Media::r#type.eq(kind.media_type()))
        .filter(laravel::db::col("metadata").like(PEXELS_NEEDLE))
        .get()
        .await?
        .into_iter()
        .find(|media| {
            media
                .metadata
                .as_ref()
                .is_some_and(|metadata| metadata["source"] == "pexels" && metadata["pexels_id"].as_i64() == Some(id))
        }))
}

pub fn is_pexels_url(url: &str) -> bool {
    client::reqwest::Url::parse(url)
        .is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some_and(|host| HOSTS.contains(&host)))
}

async fn download(url: &str, max_bytes: u64) -> Result<Vec<u8>, PexelsError> {
    if !is_pexels_url(url) {
        return Err(PexelsError::ForeignHost);
    }

    Ok(public_url_guard::get(url, DOWNLOAD_SECONDS, max_bytes).await?.bytes)
}

pub async fn import(kind: Kind, id: i64) -> Result<Media, PexelsError> {
    if let Some(existing) = already_imported(kind, id).await.map_err(UploadError::from)? {
        return Ok(existing);
    }

    let item = find(kind, id).await?;
    let max_bytes = match kind {
        Kind::Photo => MAX_IMAGE_BYTES,
        Kind::Video => MAX_VIDEO_BYTES,
    };
    let bytes = download(&text(&item["download_url"]), max_bytes).await?;
    let mime_type = sniff(&bytes)
        .filter(|mime_type| mime_type.starts_with(&format!("{}/", kind.media_type())))
        .ok_or(PexelsError::UnexpectedType)?;

    let photographer = text(&item["photographer"]);
    let stem = text_slug::slug(&format!("{photographer}-pexels-{id}"));
    let source = TemporaryFile::write(&bytes).await.map_err(UploadError::from)?;
    let file = source.incoming(format!("{stem}.{}", extension_for(mime_type)), mime_type, bytes.len());

    let thumbnail_file = match (kind, item["preview"].as_str()) {
        (Kind::Video, Some(preview)) if !preview.is_empty() => match download(preview, MAX_IMAGE_BYTES).await {
            Ok(preview) => match sniff(&preview).filter(|mime_type| mime_type.starts_with("image/")) {
                Some(mime_type) => {
                    let temporary = TemporaryFile::write(&preview).await.map_err(UploadError::from)?;
                    let incoming = temporary.incoming(format!("{stem}_thumb.jpg"), mime_type, preview.len());
                    Some((temporary, incoming))
                }
                None => None,
            },
            Err(_) => None,
        },
        _ => None,
    };

    let alt = text(&item["alt"]);
    let details = UploadDetails {
        width: item["width"]
            .as_u64()
            .and_then(|width| u32::try_from(width).ok())
            .filter(|width| *width > 0),
        height: item["height"]
            .as_u64()
            .and_then(|height| u32::try_from(height).ok())
            .filter(|height| *height > 0),
        duration: item["duration"].as_u64(),
        alt_text: Some(if alt.is_empty() {
            format!("Photo by {photographer}").trim().to_owned()
        } else {
            alt
        }),
        thumbnail: thumbnail_file.as_ref().map(|(_, incoming)| incoming),
        metadata: Some(json!({
            "source": "pexels",
            "pexels_id": id,
            "photographer": photographer,
            "photographer_url": text(&item["photographer_url"]),
            "pexels_url": text(&item["pexels_url"]),
        })),
    };

    Ok(media_store::store(&file, details, false).await?)
}
