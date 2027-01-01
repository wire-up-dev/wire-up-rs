use std::io::Cursor;
use std::net::IpAddr;
use std::path::PathBuf;

use app::models::{HasMedia, Media, MediaItemInput, Page, Role, User};
use app::services::image_service::{self, Options};
use app::services::media_urls::{image_url, media_image_srcset, media_image_url};
use app::services::settings;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

fn picture(format: ImageFormat, width: u32, height: u32) -> Vec<u8> {
    let image = RgbaImage::from_fn(width, height, |x, y| {
        Rgba([
            (x * 2) as u8,
            (y * 3) as u8,
            120,
            if format == ImageFormat::Png { 128 } else { 255 },
        ])
    });
    let image = if format == ImageFormat::Png {
        DynamicImage::ImageRgba8(image)
    } else {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(image).to_rgb8())
    };
    let mut bytes = Vec::new();
    image.write_to(&mut Cursor::new(&mut bytes), format).unwrap();

    bytes
}

async fn stored(extension: &str, bytes: Vec<u8>) -> String {
    let source = format!("media/{}.{extension}", laravel::str::uuid());
    let _ = storage::fake("public");
    storage::disk("public").unwrap().put(&source, bytes).await.unwrap();

    source
}

async fn photo() -> String {
    stored("jpg", picture(ImageFormat::Jpeg, 100, 80)).await
}

fn cached_files(source: &str) -> Vec<PathBuf> {
    std::fs::read_dir(image_service::source_cache_dir(source))
        .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
        .unwrap_or_default()
}

fn cached_image(source: &str) -> DynamicImage {
    let files = cached_files(source);
    assert_eq!(files.len(), 1, "{files:?}");

    image::load_from_memory(&std::fs::read(&files[0]).unwrap()).unwrap()
}

async fn staff() -> User {
    let role = Role::preset("editor").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

#[laravel::test]
async fn images_are_cropped_scaled_and_encoded_from_the_options(app: Application) {
    let source = photo().await;

    app.get(image_service::url("w=50,h=50,crop=30-20-10-10,q=80,fm=webp", &source))
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp")
        .assert_header("cache-control", "public, max-age=2592000, s-maxage=2592000, immutable");
    let image = cached_image(&source);
    assert_eq!((image.width(), image.height()), (30, 20));
    assert!(
        cached_files(&source)[0]
            .extension()
            .is_some_and(|extension| extension == "webp")
    );

    let other = photo().await;
    app.get(image_service::url("w=40", &other)).await.assert_ok();
    let image = cached_image(&other);
    assert_eq!((image.width(), image.height()), (40, 32));

    image_service::purge(&source).await;
    image_service::purge(&other).await;
    assert!(cached_files(&source).is_empty());
}

#[test]
fn scaling_fits_inside_the_box_and_never_enlarges() {
    assert_eq!(image_service::scaled_size(100, 80, Some(40), None), (40, 32));
    assert_eq!(image_service::scaled_size(100, 80, None, Some(40)), (50, 40));
    assert_eq!(image_service::scaled_size(100, 80, Some(50), Some(50)), (50, 40));
    assert_eq!(image_service::scaled_size(100, 80, Some(400), None), (100, 80));
    assert_eq!(image_service::scaled_size(4000, 2000, Some(5000), None), (1920, 960));
    assert_eq!(image_service::scaled_size(100, 80, Some(0), None), (1, 1));
}

#[test]
fn options_parse_like_the_php_app() {
    let options = Options::parse("w=50,h=abc,crop=10-20-3-4,q=95,junk");
    assert_eq!(options.width, Some(50));
    assert_eq!(options.height, Some(0));
    assert_eq!(options.quality, 95);
    assert_eq!(
        options.crop.map(|crop| (crop.width, crop.height, crop.x, crop.y)),
        Some((10, 20, 3, 4))
    );

    assert_eq!(Options::parse("w=10").quality, 80);
    assert!(image_service::parse_crop("10-20-3").is_none());
    assert!(image_service::parse_crop("0-20-3-4").is_none());
    assert_eq!(image_service::output_format("w=1,fm=png", "a.jpg"), "png");
    assert_eq!(image_service::output_format("w=1,fm=bmp", "a.jpg"), "webp");
    assert_eq!(image_service::output_format("w=1", "a.heic"), "jpg");
}

#[laravel::test]
async fn image_urls_need_a_valid_signature(app: Application) {
    let source = photo().await;
    let signed = image_service::url("w=50", &source);
    let unsigned = signed.split('?').next().unwrap().to_owned();

    app.get(&unsigned).await.assert_not_found();
    app.get(format!("{signed}tampered")).await.assert_not_found();
    app.get(signed.replace("w=50", "w=51")).await.assert_not_found();
    app.get(&unsigned).acting_as(&staff().await).await.assert_not_found();
    app.get(&signed).await.assert_ok();

    image_service::purge(&source).await;
}

#[laravel::test]
fn signatures_are_hmac_sha256_of_the_relative_url(_: Application) {
    assert_eq!(
        image_service::signature(b"Jefe", "what do ya want for nothing?"),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );

    let key = laravel::config().app.key.clone().unwrap();
    assert_eq!(
        image_service::url("w=50,q=80", "media/a b.jpg"),
        format!(
            "/img/w=50,q=80/media/a%20b.jpg?signature={}",
            image_service::signature(key.as_bytes(), "/img/w=50,q=80/media/a%20b.jpg")
        )
    );
}

#[laravel::test]
async fn staff_preview_images_without_a_signature(app: Application) {
    let source = photo().await;
    let path = format!("/admin/img/w=50/{source}");

    app.get(&path)
        .acting_as(&staff().await)
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp");
    app.get(&path).await.assert_redirect_to("/login");

    image_service::purge(&source).await;
}

#[laravel::test]
async fn the_design_preview_logo_url_returns_the_cropped_logo(app: Application) {
    let source = photo().await;

    let response = app
        .get(format!("/admin/img/h=160,q=80,fm=png,crop=30-20-5-5/{source}"))
        .acting_as(&staff().await)
        .await;
    response.assert_ok().assert_header("content-type", "image/png");
    let logo = image::load_from_memory(response.bytes()).unwrap();
    assert_eq!((logo.width(), logo.height()), (30, 20));

    image_service::purge(&source).await;
}

#[laravel::test]
async fn images_are_served_without_cookies(app: Application) {
    let source = photo().await;

    app.get(image_service::url("w=50", &source))
        .await
        .assert_ok()
        .assert_header_missing("set-cookie");

    image_service::purge(&source).await;
}

#[laravel::test]
async fn transformed_images_are_cached_and_served_again_from_the_cache(app: Application) {
    let source = photo().await;
    let url = image_service::url("w=50,q=80,fm=webp", &source);

    assert!(cached_files(&source).is_empty());
    app.get(&url).await.assert_ok();
    assert_eq!(cached_files(&source).len(), 1);

    let file = &cached_files(&source)[0];
    std::fs::write(file, b"cached").unwrap();
    let response = app.get(&url).await;
    response.assert_ok().assert_header("content-type", "image/webp");
    assert_eq!(response.text(), "cached");
    assert_eq!(cached_files(&source).len(), 1);

    image_service::purge(&source).await;
}

#[laravel::test]
async fn transforms_wait_for_a_free_slot_and_serve_a_variant_made_meanwhile(app: Application) {
    let source = photo().await;
    let url = image_service::url("w=40", &source);
    app.get(&url).await.assert_ok();
    let file = cached_files(&source).remove(0);
    std::fs::remove_file(&file).unwrap();

    let slots = u32::try_from(image_service::image_workers()).unwrap();
    let held = image_service::IMAGE_WORK.acquire_many(slots).await.unwrap();
    let (response, ()) = tokio::join!(async { app.get(&url).await }, async {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        std::fs::write(&file, b"made while waiting").unwrap();
        drop(held);
    });

    response.assert_ok();
    assert_eq!(response.text(), "made while waiting");

    image_service::purge(&source).await;
}

#[laravel::test]
async fn png_sources_become_webp_unless_another_format_is_asked_for(app: Application) {
    let source = stored("png", picture(ImageFormat::Png, 40, 40)).await;

    app.get(image_service::url("w=20", &source))
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp");
    assert!(cached_image(&source).color().has_alpha());

    let flattened = stored("png", picture(ImageFormat::Png, 40, 40)).await;
    app.get(image_service::url("w=20,fm=jpg", &flattened))
        .await
        .assert_ok()
        .assert_header("content-type", "image/jpeg");
    assert!(
        cached_files(&flattened)[0]
            .extension()
            .is_some_and(|extension| extension == "jpg")
    );

    let jpeg = photo().await;
    app.get(image_service::url("w=30,fm=png", &jpeg))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    let gif = photo().await;
    app.get(image_service::url("w=30,fm=gif", &gif))
        .await
        .assert_ok()
        .assert_header("content-type", "image/gif");

    for source in [source, flattened, jpeg, gif] {
        image_service::purge(&source).await;
    }
}

#[laravel::test]
async fn svgs_and_gifs_are_served_as_they_are(app: Application) {
    let markup = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#;
    let svg = stored("svg", markup.as_bytes().to_vec()).await;

    let response = app.get(image_service::url("w=350,h=200", &svg)).await;
    response
        .assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("content-security-policy", "sandbox");
    assert_eq!(response.text(), markup);

    let spinner = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff!\xf9\x04\x01\x00\x00\x01\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x01L\x00;".to_vec();
    let gif = stored("gif", spinner.clone()).await;
    let response = app.get(image_service::url("w=350,h=200,q=80,fm=jpg", &gif)).await;
    response.assert_ok().assert_header("content-type", "image/gif");
    assert_eq!(response.text(), String::from_utf8_lossy(&spinner));
    assert!(cached_files(&gif).is_empty());

    app.get(image_service::url("w=10", "media/missing.svg"))
        .await
        .assert_not_found();
    app.get(image_service::url("w=10", "media/missing.gif"))
        .await
        .assert_not_found();
    app.get(image_service::url("w=10", "media/missing.jpg"))
        .await
        .assert_not_found();
    let broken = stored("jpg", b"not an image".to_vec()).await;
    app.get(image_service::url("w=10", &broken)).await.assert_not_found();
}

#[laravel::test]
async fn images_carry_a_noindex_header_when_search_engines_are_discouraged(app: Application) {
    let source = photo().await;
    let svg = stored("svg", br#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#.to_vec()).await;

    app.get(image_service::url("w=50", &source))
        .await
        .assert_ok()
        .assert_header_missing("x-robots-tag");

    settings::set(vec![("noindex".to_owned(), json!(true))]).await.unwrap();

    app.get(image_service::url("w=50", &source))
        .await
        .assert_header("x-robots-tag", "noindex, nofollow");
    app.get(image_service::url("w=50", &svg))
        .await
        .assert_header("x-robots-tag", "noindex, nofollow");

    image_service::purge(&source).await;
}

#[laravel::test]
async fn addresses_in_one_ipv6_network_share_the_transform_limit(app: Application) {
    app.freeze_time();
    let source = photo().await;
    let limit = laravel::rate_limit::Limit::per_minute(image_service::TRANSFORMS_PER_MINUTE);
    for _ in 0..image_service::TRANSFORMS_PER_MINUTE {
        laravel::rate_limit::hit("img-transform:2a00:1450:1:2::/64", limit)
            .await
            .unwrap();
    }

    for (network, status) in [(2, 429), (3, 200)] {
        app.get(image_service::url("w=40", &source))
            .with_ip([0x2a00, 0x1450, 1, network, 0, 0, 0, 7])
            .await
            .assert_status(status);
    }

    image_service::purge(&source).await;
}

#[laravel::test]
async fn transforms_are_rate_limited_per_address_but_cached_images_are_not(app: Application) {
    app.freeze_time();
    let source = photo().await;
    let ip: IpAddr = "203.0.113.42".parse().unwrap();
    let cached = image_service::url("w=40", &source);
    app.get(&cached).with_ip(ip).await.assert_ok();

    for width in 41..=70 {
        let response = app
            .get(image_service::url(&format!("w={width}"), &source))
            .with_ip(ip)
            .await;
        if width < 70 {
            response.assert_ok();
        } else {
            response.assert_status(429);
        }
    }

    app.get(&cached).with_ip(ip).await.assert_ok();
    app.get(image_service::url("w=71", &source))
        .with_ip("127.0.0.1".parse::<IpAddr>().unwrap())
        .await
        .assert_ok();

    image_service::purge(&source).await;
}

#[test]
fn only_public_addresses_are_rate_limited() {
    for public in ["203.0.113.42", "8.8.8.8", "2001:4860:4860::8888"] {
        assert!(image_service::is_public(public.parse().unwrap()), "{public}");
    }
    for private in [
        "127.0.0.1",
        "10.0.0.1",
        "192.168.1.1",
        "169.254.1.1",
        "0.0.0.0",
        "::1",
        "fd00::1",
        "fe80::1",
    ] {
        assert!(!image_service::is_public(private.parse().unwrap()), "{private}");
    }
}

#[test]
fn pruning_deletes_the_least_recently_used_variants_first() {
    let root = std::env::temp_dir().join(format!("wireup-prune-{}", std::process::id()));
    let folder = root.join("source");
    std::fs::create_dir_all(&folder).unwrap();
    let now = std::time::SystemTime::now();
    for (index, name) in ["old.webp", "middle.webp", "new.webp"].into_iter().enumerate() {
        let path = folder.join(name);
        std::fs::write(&path, vec![0u8; 600 * 1024]).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(now - std::time::Duration::from_secs(300 - index as u64 * 100))
            .unwrap();
    }

    assert_eq!(image_service::prune_in(&root, 2).unwrap(), 0);
    assert_eq!(image_service::prune_in(&root, 1).unwrap(), 2);
    assert!(folder.join("new.webp").exists());
    assert!(!folder.join("old.webp").exists());
    assert_eq!(image_service::prune_in(&root.join("missing"), 1).unwrap(), 0);

    std::fs::write(root.join("stray.txt"), b"x").unwrap();
    std::fs::create_dir_all(folder.join("nested")).unwrap();
    assert_eq!(image_service::prune_in(&root, 0).unwrap(), 1);
    assert!(root.join("stray.txt").exists());
    assert!(folder.join("nested").is_dir());

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn encoding_without_options_keeps_the_picture_as_it_is() {
    let bytes = image_service::encode_image(&picture(ImageFormat::Jpeg, 20, 10), &Options::default(), "jpg").unwrap();
    let image = image::load_from_memory(&bytes).unwrap();

    assert_eq!(image::guess_format(&bytes).unwrap(), ImageFormat::Jpeg);
    assert_eq!((image.width(), image.height()), (20, 10));
    assert_eq!(Options::parse("w=-5,h=+7").width, Some(-5));
    assert_eq!(Options::parse("w=-5,h=+7").height, Some(7));
}

fn photo_pixels(width: u32, height: u32) -> DynamicImage {
    DynamicImage::ImageRgb8(image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([
            (x * 7 % 256) as u8,
            ((x + y) * 5 % 256) as u8,
            if (x / 9 + y / 7) % 2 == 0 { 250 } else { 5 },
        ])
    }))
}

fn with_orientation(jpeg: &[u8], orientation: u8) -> Vec<u8> {
    let exif = [
        &b"\xff\xe1\x00\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0"[..],
        &[orientation],
        &[0; 6],
    ]
    .concat();

    [&jpeg[..2], &exif, &jpeg[2..]].concat()
}

fn largest_difference(one: &DynamicImage, other: &DynamicImage) -> u8 {
    assert_eq!((one.width(), one.height()), (other.width(), other.height()));
    assert_eq!(one.color(), other.color());

    one.as_bytes()
        .iter()
        .zip(other.as_bytes())
        .map(|(one, other)| one.abs_diff(*other))
        .max()
        .unwrap()
}

#[test]
fn photos_are_shrunk_row_by_row_with_the_same_result() {
    for (width, height) in [(61, 47), (200, 11), (1, 1), (7, 150), (203, 151), (260, 170)] {
        for photo in [
            photo_pixels(203, 151),
            DynamicImage::ImageLuma8(photo_pixels(203, 151).to_luma8()),
        ] {
            let expected = photo.resize_exact(width, height, image::imageops::FilterType::Lanczos3);
            let shrunk = app::services::photo_resize::resize(photo, width, height);

            assert!(largest_difference(&shrunk, &expected) <= 1, "{width}x{height}");
        }
    }
}

#[test]
fn photos_taken_sideways_are_turned_after_they_are_shrunk() {
    let mut jpeg = Vec::new();
    photo_pixels(120, 80)
        .write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg)
        .unwrap();
    let decoded = image::load_from_memory(&jpeg).unwrap();

    for exif in 1..=8_u8 {
        let mut turned = decoded.clone();
        turned.apply_orientation(image::metadata::Orientation::from_exif(exif).unwrap());
        let wanted = if exif > 4 { (30, 45) } else { (30, 20) };
        let bytes =
            image_service::encode_image(&with_orientation(&jpeg, exif), &Options::parse("w=30"), "png").unwrap();
        let shrunk = image::load_from_memory(&bytes).unwrap();
        let expected = turned.resize_exact(wanted.0, wanted.1, image::imageops::FilterType::Lanczos3);

        assert!(largest_difference(&shrunk, &expected) <= 1, "orientation {exif}");
    }
}

#[test]
fn a_crop_is_cut_from_the_upright_photo() {
    let mut jpeg = Vec::new();
    photo_pixels(120, 80)
        .write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg)
        .unwrap();
    let mut turned = image::load_from_memory(&jpeg).unwrap();
    turned.apply_orientation(image::metadata::Orientation::Rotate90);

    let bytes =
        image_service::encode_image(&with_orientation(&jpeg, 6), &Options::parse("crop=40-60-5-10"), "png").unwrap();

    assert_eq!(
        largest_difference(
            &image::load_from_memory(&bytes).unwrap(),
            &turned.crop_imm(5, 10, 40, 60)
        ),
        0
    );
}

#[tokio::test]
async fn large_photos_are_resized_one_at_a_time() {
    assert!(image_service::wait_if_large(2000, 2000).await.is_none());

    let first = image_service::wait_if_large(4032, 3024).await;
    assert!(first.is_some());
    assert!(image_service::LARGE_PHOTO.try_acquire().is_err());

    drop(first);
    assert!(image_service::LARGE_PHOTO.try_acquire().is_ok());
}

#[laravel::test]
fn signatures_cover_the_other_query_parameters(_: Application) {
    let key = laravel::config().app.key.clone().unwrap();
    let signature = image_service::signature(key.as_bytes(), "/img/w=50/media/a.jpg?v=2");

    assert!(image_service::has_valid_signature(
        "/img/w=50/media/a.jpg/",
        Some(&format!("v=2&signature={signature}"))
    ));
    assert!(!image_service::has_valid_signature(
        "/img/w=50/media/a.jpg",
        Some(&format!("v=3&signature={signature}"))
    ));
    assert!(!image_service::has_valid_signature(
        "/img/w=50/media/a.jpg",
        Some("signature")
    ));
    assert!(!image_service::has_valid_signature(
        "/img/w=50/media/a.jpg",
        Some(&format!("v=2&signature={signature}&signature={signature}"))
    ));
}

#[test]
fn keys_longer_than_a_block_are_hashed_first() {
    assert_eq!(
        image_service::signature(&[0xaa; 131], "Test Using Larger Than Block-Size Key - Hash Key First"),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
}

fn app_without_a_key() -> Application {
    app::testing::configure().with_env("APP_KEY", "").create()
}

#[laravel::test(app = app_without_a_key)]
fn image_urls_are_unsigned_without_an_app_key(_: Application) {
    assert_eq!(image_service::url("w=50", "media/a b.jpg"), "/img/w=50/media/a%20b.jpg");
}

#[laravel::test]
async fn read_only_cached_variants_are_still_served(app: Application) {
    use std::os::unix::fs::PermissionsExt;

    let source = photo().await;
    let url = image_service::url("w=50", &source);
    app.get(&url).await.assert_ok();
    let file = cached_files(&source).remove(0);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();

    app.get(&url)
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp");

    image_service::purge(&source).await;
    assert!(cached_files(&source).is_empty());
}

#[laravel::test]
async fn cropped_media_urls_and_srcsets_follow_the_saved_crop(_: Application) {
    let page = Page::factory().create().await.unwrap();
    let media = Media::factory().create().await.unwrap();
    page.sync_media_for_role(
        "cover",
        "en",
        &[MediaItemInput {
            id: media.id,
            crop: Some(json!({ "default": { "crop_w": "500.7", "crop_h": 400.5, "crop_x": 10, "crop_y": true } })),
            metadata: None,
        }],
    )
    .await
    .unwrap();
    let item = page.all_media("image", "cover").await.unwrap().remove(0);
    let at = |width: i64| image_url(&format!("w={width},q=80,fm=webp,crop=500-400-10-0"), &media.source);

    assert_eq!(media_image_url(&item, 800), at(800));
    assert_eq!(
        media_image_srcset(&item, &[400, 800]),
        format!("{} 400w, {} 500w", at(400), at(500))
    );
}

fn pruning_app() -> Application {
    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("storage/framework/testing/prune")
        .join(laravel::str::random(12));
    std::fs::create_dir_all(&base).unwrap();

    app::testing::configure()
        .with_env("APP_BASE_PATH", base.to_string_lossy().into_owned())
        .with_env("MEDIA_TRANSFORM_CACHE_MAX_MEGABYTES", "0")
        .create()
}

#[laravel::test(app = pruning_app)]
async fn the_prune_command_reports_what_it_removed(app: Application) {
    let variant = image_service::source_cache_dir("media/photo.jpg").join("w-100.webp");
    std::fs::create_dir_all(variant.parent().unwrap()).unwrap();
    std::fs::write(&variant, b"webp").unwrap();

    app.command("wireup:prune-image-cache")
        .await
        .assert_successful()
        .assert_output_contains("Pruned 1 cached image variants.");
    assert!(!variant.exists());

    app.command("wireup:prune-image-cache")
        .await
        .assert_successful()
        .assert_output_contains("Image cache is within its size cap.");

    std::fs::remove_dir_all(&laravel::config().app.base_path).unwrap();
}

#[laravel::test]
async fn an_oversized_crop_is_clamped_to_the_picture(app: Application) {
    let source = photo().await;

    app.get(image_service::url("crop=5059-3372-255-56,q=80,fm=jpg", &source))
        .await
        .assert_ok();

    let image = cached_image(&source);
    assert_eq!((image.width(), image.height()), (100, 80));
    image_service::purge(&source).await;
}

#[laravel::test]
fn tests_keep_transformed_images_out_of_the_site_image_cache(_: Application) {
    let root = image_service::cache_root();

    assert!(
        root.starts_with("storage/framework/testing/images"),
        "{}",
        root.display()
    );
}
