use image::ImageDecoder as _;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::process::Process;
use laravel::storage::{self, Bytes};
use laravel::validation::invalid;
use md5::{Digest, Md5};
use std::path::{Path, PathBuf};

use tokio::io::AsyncReadExt;

use crate::config::services::MediaUploads;
use crate::models::Media;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::site_bundle::media_disk;
use crate::services::text_slug;
use crate::services::{field_errors, image_service, media_usage, svg_sanitizer};

pub const IMAGE_MAX_KILOBYTES: u64 = 10_240;
pub const VIDEO_MAX_KILOBYTES: u64 = 307_200;
const HEADER_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Audio,
    Document,
    Image,
    Video,
}

impl MediaKind {
    pub const ALL: [Self; 4] = [Self::Audio, Self::Document, Self::Image, Self::Video];

    pub fn from_mime(mime_type: &str) -> Self {
        if mime_type.starts_with("image/") {
            Self::Image
        } else if mime_type.starts_with("video/") {
            Self::Video
        } else if mime_type.starts_with("audio/") {
            Self::Audio
        } else {
            Self::Document
        }
    }

    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.value() == value)
    }

    pub const fn value(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Document => "document",
            Self::Image => "image",
            Self::Video => "video",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Audio => "speaker-wave",
            Self::Document => "document",
            Self::Image => "photo",
            Self::Video => "video-camera",
        }
    }

    pub const fn allowed_mime_types(self) -> &'static [&'static str] {
        match self {
            Self::Image => &[
                "image/jpeg",
                "image/png",
                "image/gif",
                "image/webp",
                "image/svg+xml",
                "image/heic",
                "image/heif",
            ],
            Self::Video => &["video/mp4", "video/quicktime", "video/x-msvideo"],
            Self::Audio => &["audio/mpeg", "audio/wav", "audio/ogg"],
            Self::Document => &[
                "application/pdf",
                "application/msword",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                "application/vnd.ms-excel",
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                "application/vnd.ms-powerpoint",
                "application/vnd.openxmlformats-officedocument.presentationml.presentation",
                "application/vnd.oasis.opendocument.text",
                "application/vnd.oasis.opendocument.spreadsheet",
                "application/vnd.oasis.opendocument.presentation",
                "application/epub+zip",
                "text/plain",
                "text/csv",
                "application/csv",
                "application/rtf",
                "text/rtf",
                "application/zip",
                "application/x-rar-compressed",
                "application/vnd.rar",
                "application/x-7z-compressed",
                "application/x-tar",
                "application/gzip",
                "application/x-gzip",
            ],
        }
    }
}

pub fn allows_mime(mime_type: &str, kinds: &[MediaKind]) -> bool {
    kinds.iter().any(|kind| kind.allowed_mime_types().contains(&mime_type))
}

pub fn upload_cap_kilobytes(kinds: &[MediaKind]) -> u64 {
    let cap = if kinds.contains(&MediaKind::Video) {
        VIDEO_MAX_KILOBYTES
    } else {
        IMAGE_MAX_KILOBYTES
    };
    let configured = laravel::config()
        .section::<MediaUploads>()
        .max_upload_kilobytes
        .filter(|value| *value > 0);

    configured.map_or(cap, |configured| cap.min(configured))
}

#[derive(Debug, thiserror::Error)]
pub enum UploadError {
    #[error("This kind of file can’t be uploaded.")]
    Unsupported,
    #[error("This SVG file could not be read.")]
    InvalidSvg,
    #[error("The image could not be converted. Upload it as a JPG or PNG instead.")]
    Heic,
    #[error("The file could not be stored.")]
    Failed(laravel::Error),
}

impl From<laravel::Error> for UploadError {
    fn from(error: laravel::Error) -> Self {
        Self::Failed(error)
    }
}

impl From<std::io::Error> for UploadError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.into())
    }
}

#[derive(Debug, Default)]
pub struct UploadDetails<'a> {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<u64>,
    pub alt_text: Option<String>,
    pub thumbnail: Option<&'a IncomingFile>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug)]
pub struct IncomingFile {
    path: PathBuf,
    name: String,
    mime_type: Option<String>,
    size: u64,
}

impl IncomingFile {
    pub fn new(path: PathBuf, name: impl Into<String>, mime_type: impl Into<String>, size: u64) -> Self {
        Self {
            path,
            name: name.into(),
            mime_type: Some(mime_type.into()),
            size,
        }
    }

    pub fn upload(file: &UploadedFile) -> Self {
        Self {
            path: file.path().to_owned(),
            name: file.client_name().to_owned(),
            mime_type: detected_mime(file),
            size: file.size(),
        }
    }

    pub async fn local(path: &Path) -> std::io::Result<Self> {
        let size = tokio::fs::metadata(path).await?.len();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut header = Vec::new();
        tokio::fs::File::open(path)
            .await?
            .take(HEADER_BYTES)
            .read_to_end(&mut header)
            .await?;

        Ok(Self {
            mime_type: local_mime(&name, &header),
            path: path.to_owned(),
            name,
            size,
        })
    }
}

pub fn local_mime(name: &str, header: &[u8]) -> Option<String> {
    let sniffed = match imagesize::image_type(header) {
        Ok(imagesize::ImageType::Jpeg) => Some("image/jpeg"),
        Ok(imagesize::ImageType::Png) => Some("image/png"),
        Ok(imagesize::ImageType::Gif) => Some("image/gif"),
        Ok(imagesize::ImageType::Webp) => Some("image/webp"),
        Ok(imagesize::ImageType::Heif(imagesize::Compression::Hevc)) => Some("image/heic"),
        Ok(imagesize::ImageType::Heif(_)) => Some("image/avif"),
        _ => None,
    };
    if let Some(sniffed) = sniffed {
        return Some(sniffed.to_owned());
    }
    if looks_like_svg(header) {
        return Some("image/svg+xml".to_owned());
    }

    let extension = client_extension(name);
    if extension == "svg" {
        return Some("image/svg+xml".to_owned());
    }

    mime_guess::from_ext(&extension)
        .first_raw()
        .map(normalized_mime)
        .filter(|mime_type| !mime_type.starts_with("image/"))
        .map(str::to_owned)
}

pub fn looks_like_svg(header: &[u8]) -> bool {
    let text = String::from_utf8_lossy(&header[..header.len().min(4096)]);
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();

    loop {
        if let Some(after) = rest.strip_prefix("<?") {
            let Some(end) = after.find("?>") else { return false };
            rest = after[end + 2..].trim_start();
        } else if let Some(after) = rest.strip_prefix("<!--") {
            let Some(end) = after.find("-->") else { return false };
            rest = after[end + 3..].trim_start();
        } else if rest.len() >= 9 && rest[..9].eq_ignore_ascii_case("<!doctype") {
            let Some(end) = rest.find('>') else { return false };
            rest = rest[end + 1..].trim_start();
        } else {
            break;
        }
    }

    rest.get(..4).is_some_and(|start| start.eq_ignore_ascii_case("<svg"))
        && rest[4..].starts_with(|next: char| next.is_whitespace() || next == '>' || next == '/')
}

fn file_header(path: &Path) -> Vec<u8> {
    let mut header = Vec::new();
    if let Ok(file) = std::fs::File::open(path) {
        let _ = std::io::Read::read_to_end(&mut std::io::Read::take(file, 4096), &mut header);
    }

    header
}

pub fn detected_mime(file: &UploadedFile) -> Option<String> {
    let sniffed = file.content_type().map(normalized_mime);
    if sniffed.is_none_or(|mime_type| !mime_type.starts_with("image/") || mime_type == "image/svg+xml")
        && looks_like_svg(&file_header(file.path()))
    {
        return Some("image/svg+xml".to_owned());
    }

    if let Some(sniffed) = sniffed {
        return Some(sniffed.to_owned());
    }

    match client_extension(file.client_name()).as_str() {
        "svg" => Some("image/svg+xml".to_owned()),
        "txt" | "text" | "log" => Some("text/plain".to_owned()),
        "csv" => Some("text/csv".to_owned()),
        "rtf" => Some("application/rtf".to_owned()),
        _ => None,
    }
}

fn normalized_mime(mime_type: &str) -> &str {
    match mime_type {
        "audio/x-wav" | "audio/wave" | "audio/vnd.wave" => "audio/wav",
        "image/heic-sequence" => "image/heic",
        "image/heif-sequence" => "image/heif",
        "video/avi" | "video/msvideo" => "video/x-msvideo",
        "application/x-zip-compressed" => "application/zip",
        other => other,
    }
}

fn client_extension(name: &str) -> String {
    std::path::Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_lowercase()
}

fn basename(name: &str) -> String {
    std::path::Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.trim().is_empty())
        .unwrap_or("file")
        .to_owned()
}

fn extension_for(mime_type: &str, original: &str) -> String {
    let known = mime_guess::get_mime_extensions_str(mime_type).unwrap_or_default();
    if !original.is_empty() && known.contains(&original) {
        return original.to_owned();
    }

    let preferred = match mime_type {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        "video/x-msvideo" => "avi",
        "audio/mpeg" => "mp3",
        "audio/wav" => "wav",
        "audio/ogg" => "ogg",
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        "text/csv" | "application/csv" => "csv",
        "application/rtf" | "text/rtf" => "rtf",
        "application/gzip" | "application/x-gzip" => "gz",
        "application/vnd.rar" | "application/x-rar-compressed" => "rar",
        _ => "",
    };
    if !preferred.is_empty() {
        return preferred.to_owned();
    }

    known
        .first()
        .map_or_else(|| "bin".to_owned(), |extension| (*extension).to_owned())
}

async fn md5_of(path: &std::path::Path) -> std::io::Result<String> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Md5::new();
    let mut buffer = vec![0; 64 * 1024];

    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(hex::encode(hasher.finalize()))
}

async fn image_size(path: &std::path::Path) -> Option<(u32, u32)> {
    let file = tokio::fs::File::open(path).await.ok()?;
    let mut header = Vec::new();
    file.take(HEADER_BYTES).read_to_end(&mut header).await.ok()?;
    let size = imagesize::blob_size(&header).ok()?;

    Some((u32::try_from(size.width).ok()?, u32::try_from(size.height).ok()?))
}

struct ConvertedFile {
    path: PathBuf,
    size: u64,
}

impl Drop for ConvertedFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.path).ok();
    }
}

async fn converted_heic(source: &Path) -> Result<ConvertedFile, UploadError> {
    let mut converted = ConvertedFile {
        path: std::env::temp_dir().join(format!("wireup-heic-{}.jpg", laravel::str::uuid())),
        size: 0,
    };
    let input = source.display().to_string();
    let output = converted.path.display().to_string();
    let converters = [
        vec!["heif-convert", "-q", "85", &input, &output],
        vec!["magick", &input, "-orient", "TopLeft", "-quality", "85", &output],
        vec![
            "sips",
            "-s",
            "format",
            "jpeg",
            "-s",
            "formatOptions",
            "85",
            &input,
            "--out",
            &output,
        ],
    ];

    for converter in converters {
        let Ok(result) = Process::new(converter).run().await else {
            continue;
        };
        let size = tokio::fs::metadata(&converted.path)
            .await
            .map(|metadata| metadata.len())
            .unwrap_or_default();

        if result.successful() && size > 0 {
            converted.size = upright(&converted.path).await.unwrap_or(size);
            return Ok(converted);
        }
    }

    Err(UploadError::Heic)
}

async fn upright(path: &Path) -> Option<u64> {
    let path = path.to_path_buf();
    let _slot = image_service::IMAGE_WORK.acquire().await;
    let _large = match imagesize::size(&path) {
        Ok(size) => image_service::wait_if_large(size.width, size.height).await,
        Err(_) => None,
    };

    tokio::task::spawn_blocking(move || {
        let mut decoder = image::ImageReader::open(&path)
            .ok()?
            .with_guessed_format()
            .ok()?
            .into_decoder()
            .ok()?;
        let orientation = decoder.orientation().ok()?;
        if orientation == image::metadata::Orientation::NoTransforms {
            return None;
        }
        let mut image = image::DynamicImage::from_decoder(decoder).ok()?;
        image.apply_orientation(orientation);
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85)
            .encode_image(&image.into_rgb8())
            .ok()?;
        std::fs::write(&path, &jpeg).ok()?;

        Some(jpeg.len() as u64)
    })
    .await
    .ok()
    .flatten()
}

pub async fn store_upload(
    file: &UploadedFile,
    details: UploadDetails<'_>,
    private: bool,
) -> Result<Media, UploadError> {
    store(&IncomingFile::upload(file), details, private).await
}

pub async fn store(file: &IncomingFile, details: UploadDetails<'_>, private: bool) -> Result<Media, UploadError> {
    let etag = md5_of(&file.path).await?;

    if let Some(existing) = Media::query().filter(Media::etag.eq(&etag)).first().await? {
        if private {
            set_privacy(existing.clone(), true).await?;
            return Ok(Media::query().find_or_fail(existing.id).await?);
        }

        return Ok(existing);
    }

    let mime_type = file.mime_type.clone().ok_or(UploadError::Unsupported)?;
    if !allows_mime(&mime_type, &MediaKind::ALL) {
        return Err(UploadError::Unsupported);
    }
    let converted = if matches!(mime_type.as_str(), "image/heic" | "image/heif") {
        Some(converted_heic(&file.path).await?)
    } else {
        None
    };
    let (path, file_size, mime_type) = match &converted {
        Some(jpeg) => (jpeg.path.clone(), jpeg.size, "image/jpeg".to_owned()),
        None => (file.path.clone(), file.size, mime_type),
    };

    let kind = MediaKind::from_mime(&mime_type);
    let private = private && kind == MediaKind::Document;
    let disk = storage::disk(media_disk(private))?;
    let basename = basename(&file.name);
    let slug = text_slug::slug(&basename);
    let slug = if slug.is_empty() { "file".to_owned() } else { slug };
    let original_extension = client_extension(&file.name);
    let is_svg = mime_type == "image/svg+xml";
    let extension = if is_svg {
        "svg".to_owned()
    } else {
        extension_for(&mime_type, &original_extension)
    };
    let filename = format!("{}_{slug}.{extension}", laravel::str::uuid());
    let source = format!("media/{filename}");
    let mut width = details.width;
    let mut height = details.height;

    let size = if is_svg {
        let bytes = tokio::fs::read(&path).await?;
        let text = std::str::from_utf8(&bytes).map_err(|_| UploadError::InvalidSvg)?;
        let clean = svg_sanitizer::sanitize(text).map_err(|_| UploadError::InvalidSvg)?;
        let size = clean.len() as u64;
        disk.put(&source, clean).await?;
        size
    } else {
        if width.is_none()
            && kind == MediaKind::Image
            && let Some((detected_width, detected_height)) = image_size(&path).await
        {
            width = Some(detected_width);
            height = Some(detected_height);
        }
        disk.write_stream(&source, chunks(tokio::fs::File::open(&path).await?))
            .await?;
        file_size
    };

    let thumbnail = match details.thumbnail {
        Some(thumbnail) => store_thumbnail(thumbnail, &slug, private).await?,
        None => None,
    };

    let media = create!(Media {
        r#type: kind.value(),
        source: source,
        etag: Some(etag),
        filename: Some(format!("{basename}.{extension}")),
        alt_text: details
            .alt_text
            .filter(|alt| !alt.trim().is_empty())
            .or_else(|| (kind != MediaKind::Image).then(|| basename.clone())),
        mime_type: Some(mime_type),
        thumbnail: thumbnail,
        size: Some(size),
        duration: details.duration,
        width: width,
        height: height,
        is_private: private,
        metadata: details.metadata,
    })
    .await?;

    entry(ActivityEvent::MediaUploaded)
        .subject("media", media.id, media.filename.as_deref().unwrap_or_default())
        .record()
        .await;

    Ok(media)
}

fn chunks(mut file: tokio::fs::File) -> impl laravel::stream::Stream<Item = std::io::Result<Bytes>> + Send + 'static {
    laravel::stream::try_stream! {
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let read = file.read(&mut buffer).await?;
            if read == 0 {
                break;
            }
            yield Bytes::copy_from_slice(&buffer[..read]);
        }
    }
}

async fn store_thumbnail(thumbnail: &IncomingFile, slug: &str, private: bool) -> laravel::Result<Option<String>> {
    let extension = match thumbnail.mime_type.as_deref() {
        Some("image/png") => "png",
        Some("image/jpeg") => "jpg",
        Some("image/webp") => "webp",
        Some("image/gif") => "gif",
        _ => return Ok(None),
    };
    let path = format!("media/{}_{slug}_thumb.{extension}", laravel::str::uuid());

    storage::disk(media_disk(private))?
        .write_stream(&path, chunks(tokio::fs::File::open(&thumbnail.path).await?))
        .await?;

    Ok(Some(path))
}

pub async fn set_privacy(mut media: Media, private: bool) -> laravel::Result<()> {
    if media.is_private == private || (private && media.r#type != MediaKind::Document.value()) {
        return Ok(());
    }

    let from = storage::disk(media_disk(media.is_private))?;
    let to = storage::disk(media_disk(private))?;
    for path in std::iter::once(&media.source).chain(media.thumbnail.as_ref()) {
        if from.exists(path).await? {
            from.move_to_disk(&to, path).await?;
        }
        image_service::purge(path).await;
    }

    update!(media { is_private: private }).await?;

    let event = if private {
        ActivityEvent::MediaMadePrivate
    } else {
        ActivityEvent::MediaMadePublic
    };
    entry(event)
        .subject("media", media.id, media.filename.as_deref().unwrap_or_default())
        .record()
        .await;

    Ok(())
}

pub async fn change(mut media: Media, alt_text: Option<&str>, private: Option<bool>) -> laravel::Result<Media> {
    let id = media.id;

    if let Some(alt_text) = alt_text {
        let alt_text = alt_text.trim().to_owned();
        if alt_text.chars().count() > 255 {
            invalid!(alt_text => field_errors::too_long("description", 255).await);
        }

        update!(media {
            alt_text: Some(alt_text)
        })
        .await?;
    }
    if let Some(private) = private {
        set_privacy(media, private).await?;
    }

    Media::find(id).await?.ok_or_else(|| laravel::abort(404))
}

pub fn readable_size(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;

    while size >= 1024.0 && unit < units.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }

    format!("{size:.0} {}", units[unit])
}

const PREVIEW_OPTIONS: &str = "w=350,h=200";

pub fn file_url(media: &Media) -> String {
    if media.is_private {
        format!("/admin/media/{}/file", media.id)
    } else {
        crate::blocks::template::media_url(&media.source)
    }
}

const CROP_SOURCE_OPTIONS: &str = "w=1200";

pub fn media_json(media: &Media) -> serde_json::Value {
    serde_json::json!({
        "id": media.id,
        "type": media.r#type,
        "filename": media.filename,
        "alt_text": media.alt_text,
        "mime_type": media.mime_type,
        "size": media.size,
        "width": media.width,
        "height": media.height,
        "duration": media.duration,
        "is_private": media.is_private,
        "url": file_url(media),
        "thumbnail_url": media
            .thumbnail
            .as_deref()
            .filter(|_| !media.is_private)
            .map(crate::blocks::template::media_url),
        "preview_url": preview_url(media),
        "crop_url": (media.r#type == MediaKind::Image.value() && !media.is_private)
            .then(|| image_service::url(CROP_SOURCE_OPTIONS, &media.source)),
        "credit": media
            .metadata
            .as_ref()
            .filter(|metadata| metadata["source"] == "pexels")
            .map(|metadata| serde_json::json!({
                "name": metadata["photographer"],
                "url": metadata["photographer_url"],
            })),
        "icon": MediaKind::from_value(&media.r#type).map_or("document", MediaKind::icon),
        "created_at": media.created_at,
    })
}

fn preview_url(media: &Media) -> Option<String> {
    if media.is_private {
        return None;
    }

    if media.r#type == MediaKind::Image.value() {
        return Some(image_service::url(PREVIEW_OPTIONS, &media.source));
    }

    media
        .thumbnail
        .as_deref()
        .map(|thumbnail| image_service::url(PREVIEW_OPTIONS, thumbnail))
}

pub async fn delete(media: Media) -> laravel::Result<bool> {
    if media_usage::is_in_use(&media).await? {
        return Ok(false);
    }

    Media::query().filter(Media::id.eq(media.id)).delete().await?;
    for source in std::iter::once(&media.source).chain(media.thumbnail.as_ref()) {
        image_service::purge(source).await;
    }

    entry(ActivityEvent::MediaDeleted)
        .subject("media", media.id, media.filename.as_deref().unwrap_or_default())
        .record()
        .await;

    let disk = storage::disk(media_disk(media.is_private))?;
    for path in std::iter::once(&media.source).chain(media.thumbnail.as_ref()) {
        if disk.exists(path).await? {
            disk.delete(path).await?;
        }
    }

    Ok(true)
}
