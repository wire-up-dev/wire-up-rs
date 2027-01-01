use std::io::Cursor;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Rgba, RgbaImage, imageops};
use laravel::http::Response;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::storage;
use sha2::{Digest, Sha256};
use tokio::sync::{Semaphore, SemaphorePermit};

use crate::config::services::MediaUploads;
use crate::models::behaviours::image_format_for;
use crate::services::photo_resize;
use crate::services::site_bundle::media_disk;
use crate::services::site_settings::SiteSettings;

pub const MAX_DIMENSION: i64 = 1920;
pub const CACHE_SECONDS: u64 = 30 * 86_400;
pub const TRANSFORMS_PER_MINUTE: u32 = 30;
pub const PRUNE_MEGABYTES: u64 = 512;
pub const LARGE_PIXELS: u64 = 4_000_000;
const SIGNATURE: &str = "signature";

pub static IMAGE_WORK: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(image_workers()));
pub static LARGE_PHOTO: Semaphore = Semaphore::const_new(1);
const KEEP_IN_PATH: &[u8] = b"/@:;,=+!*|?&#%";

pub fn image_workers() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

pub fn url(options: &str, source: &str) -> String {
    let path = format!("/img/{}/{}", encode_path(options), encode_path(source));

    match signing_key() {
        Some(key) => format!("{path}?{SIGNATURE}={}", signature(key.as_bytes(), &path)),
        None => path,
    }
}

pub fn has_valid_signature(path: &str, query: Option<&str>) -> bool {
    let mut signatures = Vec::new();
    let mut signed = Vec::new();

    for part in query.unwrap_or_default().split('&').filter(|part| !part.is_empty()) {
        match part.split_once('=') {
            Some((SIGNATURE, value)) => signatures.push(value),
            _ if part == SIGNATURE => signatures.push(""),
            _ => signed.push(part),
        }
    }

    let [signature] = signatures.as_slice() else {
        return false;
    };
    let mut payload = path.trim_end_matches('/').to_owned();
    if !signed.is_empty() {
        payload.push('?');
        payload.push_str(&signed.join("&"));
    }

    let config = laravel::config();
    config
        .app
        .key
        .iter()
        .chain(&config.app.previous_keys)
        .filter(|key| !key.is_empty())
        .any(|key| constant_time_eq(&self::signature(key.as_bytes(), &payload), signature))
}

pub async fn respond(options: &str, source: &str, request: &Request) -> laravel::Result<Response> {
    let lowered = source.to_lowercase();
    let mut response = if lowered.ends_with(".svg") {
        svg(source).await?
    } else if lowered.ends_with(".gif") {
        passthrough(source, "image/gif").await?
    } else if let Some(response) = cached(options, source).await? {
        response
    } else {
        limit_transforms(request).await?;
        transform(options, source).await?
    };

    if SiteSettings::current().await?.noindex() {
        response = response.with_header("x-robots-tag", "noindex, nofollow");
    }

    Ok(response)
}

async fn limit_transforms(request: &Request) -> laravel::Result<()> {
    if !is_public(request.ip()) {
        return Ok(());
    }

    match rate_limit::attempt(
        &format!("img-transform:{}", request.ip_network()),
        Limit::per_minute(TRANSFORMS_PER_MINUTE),
    )
    .await?
    {
        Ok(_) => Ok(()),
        Err(_) => Err(laravel::abort(429)),
    }
}

pub fn is_public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [first, ..] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || first == 0
                || first >= 240)
        }
        IpAddr::V6(ip) => {
            let [first, ..] = ip.segments();
            !(ip.is_loopback() || ip.is_unspecified() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80)
        }
    }
}

async fn source_bytes(source: &str) -> laravel::Result<Vec<u8>> {
    let disk = storage::disk(media_disk(false))?;
    if source.contains("..") || !disk.exists(source).await? {
        return Err(laravel::abort(404));
    }

    Ok(disk.get(source).await?.to_vec())
}

fn immutable(response: Response) -> Response {
    response.with_header(
        "cache-control",
        format!("public, max-age={CACHE_SECONDS}, s-maxage={CACHE_SECONDS}, immutable"),
    )
}

async fn passthrough(source: &str, mime: &'static str) -> laravel::Result<Response> {
    let bytes = source_bytes(source).await?;

    Ok(immutable(
        bytes
            .into_response()
            .with_header("content-type", mime)
            .with_header("x-content-type-options", "nosniff"),
    ))
}

async fn svg(source: &str) -> laravel::Result<Response> {
    Ok(passthrough(source, "image/svg+xml").await?.with_header(
        "content-security-policy",
        "default-src 'none'; style-src 'unsafe-inline'; sandbox",
    ))
}

pub fn cache_root() -> PathBuf {
    laravel::config()
        .section::<MediaUploads>()
        .transform_cache_path
        .clone()
        .filter(|path| !path.is_empty())
        .map_or_else(|| laravel::config().app.storage_path("framework/images"), PathBuf::from)
}

pub fn source_cache_dir(source: &str) -> PathBuf {
    cache_root().join(sha256_hex(source))
}

fn cache_file(options: &str, source: &str) -> PathBuf {
    source_cache_dir(source).join(format!("{}.{}", sha256_hex(options), output_format(options, source)))
}

async fn cached(options: &str, source: &str) -> laravel::Result<Option<Response>> {
    let file = cache_file(options, source);
    let Ok(bytes) = tokio::fs::read(&file).await else {
        return Ok(None);
    };
    touch(&file);

    Ok(Some(file_response(bytes, output_format(options, source))))
}

fn touch(file: &Path) {
    if let Ok(handle) = std::fs::File::options().write(true).open(file) {
        let _ = handle.set_modified(SystemTime::now());
    }
}

pub async fn wait_if_large(width: usize, height: usize) -> Option<SemaphorePermit<'static>> {
    if width as u64 * height as u64 <= LARGE_PIXELS {
        return None;
    }

    LARGE_PHOTO.acquire().await.ok()
}

async fn transform(options: &str, source: &str) -> laravel::Result<Response> {
    let _slot = IMAGE_WORK.acquire().await;
    if let Some(response) = cached(options, source).await? {
        return Ok(response);
    }

    let bytes = source_bytes(source).await?;
    let _large = match imagesize::blob_size(&bytes) {
        Ok(size) => wait_if_large(size.width, size.height).await,
        Err(_) => None,
    };
    let format = output_format(options, source);
    let parsed = Options::parse(options);
    let encoded = tokio::task::spawn_blocking(move || encode_image(&bytes, &parsed, format))
        .await
        .map_err(|_| laravel::abort(500))?
        .ok_or_else(|| laravel::abort(404))?;

    let file = cache_file(options, source);
    tokio::fs::create_dir_all(source_cache_dir(source)).await?;
    let partial = file.with_extension(format!("{}.tmp", laravel::str::random(8)));
    tokio::fs::write(&partial, &encoded).await?;
    tokio::fs::rename(&partial, &file).await?;

    Ok(file_response(encoded, format))
}

fn file_response(bytes: Vec<u8>, format: &str) -> Response {
    immutable(bytes.into_response().with_header("content-type", mime_for(format)))
}

fn mime_for(format: &str) -> &'static str {
    match format {
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "image/jpeg",
    }
}

pub fn output_format(options: &str, source: &str) -> &'static str {
    options
        .split(',')
        .find_map(|option| match option {
            "fm=png" => Some("png"),
            "fm=gif" => Some("gif"),
            "fm=webp" => Some("webp"),
            "fm=jpg" => Some("jpg"),
            _ => None,
        })
        .unwrap_or_else(|| image_format_for(source))
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Options {
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub crop: Option<Crop>,
    pub quality: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crop {
    pub width: i64,
    pub height: i64,
    pub x: i64,
    pub y: i64,
}

impl Options {
    pub fn parse(options: &str) -> Self {
        let mut values = std::collections::BTreeMap::new();
        for option in options.split(',') {
            if let Some((key, value)) = option.split_once('=') {
                values.insert(key, value);
            }
        }

        Self {
            width: values.get("w").map(|value| php_int(value)),
            height: values.get("h").map(|value| php_int(value)),
            crop: values.get("crop").and_then(|value| parse_crop(value)),
            quality: values.get("q").map_or(80, |value| php_int(value)).clamp(0, 100),
        }
    }
}

pub fn parse_crop(crop: &str) -> Option<Crop> {
    let parts: Vec<i64> = crop.split([',', '-']).map(php_int).collect();
    let [width, height, x, y, ..] = parts.as_slice() else {
        return None;
    };

    (*width > 0 && *height > 0 && *x >= 0 && *y >= 0).then_some(Crop {
        width: *width,
        height: *height,
        x: *x,
        y: *y,
    })
}

fn php_int(value: &str) -> i64 {
    let value = value.trim_start();
    let (sign, digits) = match value.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, value.strip_prefix('+').unwrap_or(value)),
    };
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();

    digits.parse::<i64>().map_or(0, |number| sign * number)
}

pub fn encode_image(bytes: &[u8], options: &Options, format: &str) -> Option<Vec<u8>> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    let image = if options.crop.is_some() {
        image.apply_orientation(orientation);

        resize(crop(image, options.crop), options, Orientation::NoTransforms)
    } else {
        let mut image = resize(image, options, orientation);
        image.apply_orientation(orientation);

        image
    };

    encode(image, format, options.quality)
}

fn crop(image: DynamicImage, crop: Option<Crop>) -> DynamicImage {
    let Some(crop) = crop else {
        return image;
    };
    let (source_width, source_height) = (i64::from(image.width()), i64::from(image.height()));
    let width = crop.width.min(source_width).max(1);
    let height = crop.height.min(source_height).max(1);
    let x = crop.x.min((source_width - width).max(0));
    let y = crop.y.min((source_height - height).max(0));

    image.crop_imm(to_u32(x), to_u32(y), to_u32(width), to_u32(height))
}

fn resize(image: DynamicImage, options: &Options, orientation: Orientation) -> DynamicImage {
    if options.width.is_none() && options.height.is_none() {
        return image;
    }

    let (wanted_width, wanted_height) = if lies_on_its_side(orientation) {
        (options.height, options.width)
    } else {
        (options.width, options.height)
    };
    let (width, height) = scaled_size(image.width(), image.height(), wanted_width, wanted_height);
    if (width, height) == (image.width(), image.height()) {
        return image;
    }

    photo_resize::resize(image, width, height)
}

const fn lies_on_its_side(orientation: Orientation) -> bool {
    matches!(
        orientation,
        Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH
    )
}

pub fn scaled_size(width: u32, height: u32, wanted_width: Option<i64>, wanted_height: Option<i64>) -> (u32, u32) {
    let limit = |value: i64| value.clamp(1, MAX_DIMENSION) as f64;
    let factors = [
        wanted_width.map(|wanted| limit(wanted) / f64::from(width.max(1))),
        wanted_height.map(|wanted| limit(wanted) / f64::from(height.max(1))),
        Some(1.0),
    ];
    let factor = factors.into_iter().flatten().fold(f64::INFINITY, f64::min);

    (
        ((f64::from(width) * factor).round() as u32).max(1),
        ((f64::from(height) * factor).round() as u32).max(1),
    )
}

fn encode(image: DynamicImage, format: &str, quality: i64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();

    match format {
        "png" => image.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png).ok()?,
        "gif" => image
            .to_rgba8()
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Gif)
            .ok()?,
        "webp" => {
            let quality = quality as f32;
            let encoded = if image.color().has_alpha() {
                let rgba = image.into_rgba8();
                webp::Encoder::from_rgba(&rgba, rgba.width(), rgba.height()).encode(quality)
            } else {
                let rgb = image.into_rgb8();
                webp::Encoder::from_rgb(&rgb, rgb.width(), rgb.height()).encode(quality)
            };
            bytes.extend_from_slice(&encoded);
        }
        _ => {
            let flattened = on_white(image);
            JpegEncoder::new_with_quality(&mut bytes, quality.clamp(1, 100) as u8)
                .encode_image(&flattened)
                .ok()?;
        }
    }

    Some(bytes)
}

fn on_white(image: DynamicImage) -> DynamicImage {
    if !image.color().has_alpha() {
        return DynamicImage::ImageRgb8(image.into_rgb8());
    }

    let mut canvas = RgbaImage::from_pixel(image.width(), image.height(), Rgba([255, 255, 255, 255]));
    imageops::overlay(&mut canvas, &image.to_rgba8(), 0, 0);

    DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(canvas).to_rgb8())
}

fn to_u32(value: i64) -> u32 {
    u32::try_from(value.max(0)).unwrap_or(u32::MAX)
}

pub async fn purge(source: &str) {
    let _ = tokio::fs::remove_dir_all(source_cache_dir(source)).await;
}

pub fn cache_megabytes() -> u64 {
    laravel::config()
        .section::<crate::config::services::MediaUploads>()
        .transform_cache_max_megabytes
        .unwrap_or(PRUNE_MEGABYTES)
}

pub fn prune_in(root: &Path, max_megabytes: u64) -> std::io::Result<usize> {
    if !root.is_dir() {
        return Ok(0);
    }

    let mut files = Vec::new();
    for directory in std::fs::read_dir(root)? {
        let directory = directory?.path();
        if !directory.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&directory)? {
            let file = file?;
            let metadata = file.metadata()?;
            if metadata.is_file() {
                files.push((
                    metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    metadata.len(),
                    file.path(),
                ));
            }
        }
    }
    files.sort_by_key(|(modified, _, _)| *modified);

    let budget = max_megabytes * 1024 * 1024;
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    let mut deleted = 0;

    for (_, size, path) in files {
        if total <= budget {
            break;
        }
        total -= size;
        std::fs::remove_file(path)?;
        deleted += 1;
    }

    Ok(deleted)
}

fn signing_key() -> Option<String> {
    laravel::config().app.key.clone().filter(|key| !key.is_empty())
}

fn encode_path(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) || KEEP_IN_PATH.contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }

    encoded
}

fn sha256_hex(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

pub fn signature(key: &[u8], message: &str) -> String {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }

    let inner_pad: Vec<u8> = block.iter().map(|byte| byte ^ 0x36).collect();
    let outer_pad: Vec<u8> = block.iter().map(|byte| byte ^ 0x5c).collect();
    let inner = Sha256::new()
        .chain_update(&inner_pad)
        .chain_update(message.as_bytes())
        .finalize();

    hex::encode(Sha256::new().chain_update(&outer_pad).chain_update(inner).finalize())
}

pub fn constant_time_eq(expected: &str, given: &str) -> bool {
    expected.len() == given.len()
        && expected
            .bytes()
            .zip(given.bytes())
            .fold(0u8, |difference, (left, right)| difference | (left ^ right))
            == 0
}
