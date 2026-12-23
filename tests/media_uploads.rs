use std::path::PathBuf;

use app::models::{Activity, Media, Role, User};
use app::services::media_store::{self, IncomingFile, MediaKind, UploadDetails, UploadError};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt as _;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn staff() -> User {
    let role = Role::preset("editor").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn upload(app: &Application, user: &User, file: Attachment, fields: &[(&str, &str)]) -> TestResponse {
    app.post("/admin/media")
        .attach("file", file)
        .form(fields)
        .acting_as(user)
        .await
}

async fn uploaded(response: TestResponse) -> (Media, Value) {
    response.assert_ok();
    let json = response.json()["media"].clone();
    let media = Media::find(json["id"].as_i64().unwrap()).await.unwrap().unwrap();

    (media, json)
}

fn pdf() -> Vec<u8> {
    b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\ntrailer\n<<>>\n%%EOF\n".to_vec()
}

#[laravel::test]
async fn images_are_stored_once_with_their_details(app: Application) {
    let disk = storage::fake("public").unwrap();
    let editor = staff().await;

    let (media, json) = uploaded(
        upload(
            &app,
            &editor,
            Attachment::fake_image("Équipe Photo 📸.png", 40, 30),
            &[],
        )
        .await,
    )
    .await;

    assert_eq!(media.r#type, "image");
    assert_eq!(media.mime_type.as_deref(), Some("image/png"));
    assert_eq!((media.width, media.height), (Some(40), Some(30)));
    assert_eq!(media.filename.as_deref(), Some("Équipe Photo 📸.png"));
    assert_eq!(media.alt_text, None);
    assert!(
        media.source.starts_with("media/") && media.source.ends_with("_equipe-photo.png"),
        "{}",
        media.source
    );
    assert_eq!(media.etag.as_deref().map(str::len), Some(32));
    disk.assert_exists(&media.source).await;
    assert_eq!(json["url"], Value::from(format!("/storage/{}", media.source)));

    let again = uploaded(
        upload(
            &app,
            &editor,
            Attachment::fake_image("copy.png", 40, 30),
            &[("types", "")],
        )
        .await,
    )
    .await
    .0;
    assert_eq!(again.id, media.id);
    assert_eq!(Media::query().count().await.unwrap(), 1);
    assert_eq!(
        Activity::query()
            .filter(Activity::event.eq("media.uploaded"))
            .count()
            .await
            .unwrap(),
        1
    );
}

#[laravel::test]
async fn svg_uploads_are_cleaned_and_broken_ones_refused(app: Application) {
    let disk = storage::fake("public").unwrap();
    let editor = staff().await;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" onload="alert(1)"><script>alert(1)</script><circle r="4"/></svg>"#;

    let media = uploaded(
        upload(
            &app,
            &editor,
            Attachment::from_data(svg.as_bytes().to_vec(), "logo.svg"),
            &[],
        )
        .await,
    )
    .await
    .0;

    assert_eq!(media.mime_type.as_deref(), Some("image/svg+xml"));
    disk.assert_contents(
        &media.source,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle r="4"/></svg>"#,
    )
    .await;

    upload(
        &app,
        &editor,
        Attachment::from_data(b"<svg><g></svg>".to_vec(), "broken.svg"),
        &[],
    )
    .await
    .assert_invalid_messages(&[("file", "This SVG file could not be read.")]);
}

#[laravel::test]
async fn uploads_must_be_an_accepted_kind_and_size(app: Application) {
    storage::fake("public").unwrap();
    let editor = staff().await;

    upload(
        &app,
        &editor,
        Attachment::from_data(b"MZ\x90\x00binary".to_vec(), "tool.exe"),
        &[],
    )
    .await
    .assert_invalid_messages(&[("file", "This kind of file can’t be uploaded.")]);
    upload(
        &app,
        &editor,
        Attachment::from_data(pdf(), "menu.pdf"),
        &[("types", "image")],
    )
    .await
    .assert_invalid_messages(&[("file", "This kind of file can’t be uploaded.")]);
    upload(
        &app,
        &editor,
        Attachment::fake("huge.png", 10_241).mime("image/png"),
        &[("types", "image")],
    )
    .await
    .assert_invalid_messages(&[("file", "It is 10 MB, and the limit is 10 MB.")]);

    assert_eq!(Media::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn private_documents_live_on_the_private_disk_behind_the_admin(app: Application) {
    let public = storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    let editor = staff().await;

    let document = uploaded(
        app.post("/admin/media")
            .attach("file", Attachment::from_data(pdf(), "Menu.pdf"))
            .attach("thumbnail", Attachment::fake_image("page.png", 4, 4))
            .acting_as(&editor)
            .await,
    )
    .await
    .0;
    assert_eq!(document.alt_text.as_deref(), Some("Menu"));
    let thumbnail = document.thumbnail.clone().unwrap();
    assert!(thumbnail.ends_with("_menu_thumb.png"), "{thumbnail}");
    public.assert_exists(&thumbnail).await;
    assert!(!document.is_private);
    public.assert_exists(&document.source).await;

    let again = uploaded(
        upload(
            &app,
            &editor,
            Attachment::from_data(pdf(), "Menu.pdf"),
            &[("private", "1")],
        )
        .await,
    )
    .await
    .0;
    assert_eq!(again.id, document.id);
    assert!(again.is_private);
    public.assert_missing(&document.source).await;
    private.assert_exists(&document.source).await;
    public.assert_missing(&thumbnail).await;
    private.assert_exists(&thumbnail).await;

    let response = app
        .get(format!("/admin/media/{}/file?download=1", document.id))
        .acting_as(&editor)
        .await;
    response
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-robots-tag", "noindex");
    assert!(
        response
            .header("content-disposition")
            .unwrap_or_default()
            .contains("attachment"),
        "{:?}",
        response.header("content-disposition")
    );

    let image = uploaded(
        upload(
            &app,
            &editor,
            Attachment::fake_image("photo.png", 2, 2),
            &[("private", "1")],
        )
        .await,
    )
    .await
    .0;
    assert!(!image.is_private);
}

#[laravel::test]
async fn svg_content_under_another_extension_is_cleaned_and_saved_as_svg(app: Application) {
    let disk = storage::fake("public").unwrap();
    let editor = staff().await;
    let svg = "<?xml version=\"1.0\"?>\n<!-- promo -->\n<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(document.cookie)</script><rect width=\"4\" height=\"4\"/></svg>";

    let media = uploaded(
        upload(
            &app,
            &editor,
            Attachment::from_data(svg.as_bytes().to_vec(), "promo.html"),
            &[],
        )
        .await,
    )
    .await
    .0;

    assert_eq!(media.mime_type.as_deref(), Some("image/svg+xml"));
    assert!(media.source.ends_with(".svg"));
    assert_eq!(media.filename.as_deref(), Some("promo.svg"));
    assert!(!String::from_utf8_lossy(&disk.get(&media.source).await.unwrap()).contains("<script"));
}

#[test]
fn only_markup_that_opens_with_an_svg_element_counts_as_svg() {
    use app::services::media_store::looks_like_svg;

    assert!(looks_like_svg(
        b"\xEF\xBB\xBF  <!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"x\"><SVG width=\"1\"/>"
    ));
    assert!(!looks_like_svg(b"<svgfoo/>"));
    assert!(!looks_like_svg(b"<html><svg/></html>"));
    assert!(!looks_like_svg(b"<?xml version=\"1.0\""));
}

fn incoming(name: &str, mime_type: &str, contents: &[u8]) -> IncomingFile {
    let folder = std::env::temp_dir().join(format!("wireup-store-{}", laravel::str::uuid()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, contents).unwrap();

    IncomingFile::new(path, name, mime_type, contents.len() as u64)
}

fn missing(name: &str, mime_type: &str) -> IncomingFile {
    IncomingFile::new(
        PathBuf::from(format!("/nonexistent/{}/{name}", laravel::str::uuid())),
        name,
        mime_type,
        1,
    )
}

#[laravel::test]
async fn untyped_uploads_are_named_from_their_kind(app: Application) {
    storage::fake("public").unwrap();
    let editor = staff().await;

    for (name, contents, mime_type) in [
        ("server.log", b"plain words".to_vec(), "text/plain"),
        ("people.csv", b"name,email".to_vec(), "text/csv"),
        ("letter.rtf", b"plain words too".to_vec(), "application/rtf"),
        (
            "chime",
            b"RIFF\x24\x00\x00\x00WAVEfmt \x10\x00\x00\x00".to_vec(),
            "audio/wav",
        ),
    ] {
        let (media, json) = uploaded(upload(&app, &editor, Attachment::from_data(contents, name), &[]).await).await;
        assert_eq!(media.mime_type.as_deref(), Some(mime_type), "{name}");
        if mime_type == "audio/wav" {
            assert_eq!(json["icon"], "speaker-wave");
            assert!(media.source.ends_with("_chime.wav"), "{}", media.source);
        }
    }

    for (name, message) in [
        ("notes.xyz", "This kind of file can’t be uploaded."),
        ("broken.svg", "This SVG file could not be read."),
    ] {
        upload(
            &app,
            &editor,
            Attachment::from_data(format!("{name} words").into_bytes(), name),
            &[],
        )
        .await
        .assert_invalid_messages(&[("file", message)]);
    }
}

#[laravel::test]
async fn stored_files_get_the_usual_extension_for_their_type(_: Application) {
    storage::fake("public").unwrap();

    for (mime_type, extension) in [
        ("image/png", "png"),
        ("image/gif", "gif"),
        ("image/webp", "webp"),
        ("video/mp4", "mp4"),
        ("video/quicktime", "mov"),
        ("video/x-msvideo", "avi"),
        ("audio/mpeg", "mp3"),
        ("audio/wav", "wav"),
        ("audio/ogg", "ogg"),
        ("application/pdf", "pdf"),
        ("text/plain", "txt"),
        ("application/csv", "csv"),
        ("text/rtf", "rtf"),
        ("application/x-gzip", "gz"),
        ("application/vnd.rar", "rar"),
        ("application/vnd.oasis.opendocument.text", "odt"),
    ] {
        let media = media_store::store(
            &incoming("upload", mime_type, mime_type.as_bytes()),
            UploadDetails::default(),
            false,
        )
        .await
        .unwrap();

        assert!(
            media.source.ends_with(&format!("_upload.{extension}")),
            "{mime_type}: {}",
            media.source
        );
    }
}

#[laravel::test]
async fn unusable_files_and_thumbnails_are_refused(_: Application) {
    let disk = storage::fake("public").unwrap();
    let store = |file: IncomingFile, thumbnail: Option<IncomingFile>| async move {
        media_store::store(
            &file,
            UploadDetails {
                thumbnail: thumbnail.as_ref(),
                ..UploadDetails::default()
            },
            false,
        )
        .await
    };

    assert!(matches!(
        store(incoming("tool.exe", "application/x-msdownload", b"MZ"), None).await,
        Err(UploadError::Unsupported)
    ));
    assert!(matches!(
        store(missing("gone.mp4", "video/mp4"), None).await,
        Err(UploadError::Failed(_))
    ));
    assert!(matches!(
        store(
            incoming("clip.mp4", "video/mp4", b"clip one"),
            Some(missing("poster.png", "image/png"))
        )
        .await,
        Err(UploadError::Failed(_))
    ));

    for (contents, thumbnail, extension) in [
        (
            b"clip two".as_slice(),
            incoming("poster.webp", "image/webp", b"webp"),
            Some("webp"),
        ),
        (
            b"clip three".as_slice(),
            incoming("poster.gif", "image/gif", b"gif"),
            Some("gif"),
        ),
        (
            b"clip four".as_slice(),
            incoming("poster.bmp", "image/bmp", b"bmp"),
            None,
        ),
    ] {
        let media = store(incoming("clip.mp4", "video/mp4", contents), Some(thumbnail))
            .await
            .unwrap();

        assert_eq!(
            media.thumbnail.as_deref().and_then(|path| path.rsplit('.').next()),
            extension
        );
        if let Some(path) = media.thumbnail.as_deref() {
            disk.assert_exists(path).await;
        }
    }
    assert_eq!(
        UploadError::Failed(laravel::Error::msg("x")).to_string(),
        "The file could not be stored."
    );
}

fn app_with_unwritable_media() -> Application {
    app::testing::configure()
        .with_config(|config, _| {
            config.filesystems.disks.insert(
                "public".into(),
                laravel::config::filesystems::DiskConfig::Local(
                    laravel::config::filesystems::LocalDisk::new(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
                        .mount("/storage")
                        .public(),
                ),
            );
        })
        .create()
}

#[laravel::test(app = app_with_unwritable_media)]
async fn an_upload_the_disk_cannot_store_fails_without_a_media_row(app: Application) {
    let editor = staff().await;

    upload(&app, &editor, Attachment::fake_image("Broken.png", 4, 4), &[])
        .await
        .assert_status(500);

    assert_eq!(Media::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn privacy_changes_move_documents_only(app: Application) {
    let public = storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    let editor = staff().await;
    let menu = media_store::store(
        &incoming("menu.pdf", "application/pdf", &pdf()),
        UploadDetails::default(),
        true,
    )
    .await
    .unwrap();
    let photo = media_store::store(
        &incoming("photo.png", "image/png", b"png"),
        UploadDetails::default(),
        false,
    )
    .await
    .unwrap();
    private.assert_exists(&menu.source).await;

    app.put(format!("/admin/media/{}", menu.id))
        .json(json!({ "alt_text": "Menu", "private": false }))
        .acting_as(&editor)
        .await
        .assert_ok();
    app.put(format!("/admin/media/{}", photo.id))
        .json(json!({ "alt_text": "Photo", "private": true }))
        .acting_as(&editor)
        .await
        .assert_ok();

    public.assert_exists(&menu.source).await;
    private.assert_missing(&menu.source).await;
    assert!(!Media::find(photo.id).await.unwrap().unwrap().is_private);
    assert_eq!(
        Activity::query()
            .filter(Activity::event.eq("media.made_public"))
            .count()
            .await
            .unwrap(),
        1
    );
}

#[laravel::test]
async fn files_already_gone_from_the_disk_can_still_be_deleted(app: Application) {
    storage::fake("public").unwrap();
    let photo = Media::factory().create().await.unwrap();

    app.post("/admin/media/delete")
        .json(json!({ "ids": [photo.id] }))
        .acting_as(&staff().await)
        .await
        .assert_ok();

    assert!(Media::find(photo.id).await.unwrap().is_none());
}

fn app_with_an_upload_limit() -> Application {
    app::testing::configure()
        .with_env("MEDIA_MAX_UPLOAD_KILOBYTES", "100")
        .create()
}

#[laravel::test(app = app_with_an_upload_limit)]
fn a_configured_upload_limit_lowers_the_cap(_: Application) {
    assert_eq!(media_store::upload_cap_kilobytes(&[MediaKind::Image]), 100);
    assert_eq!(media_store::upload_cap_kilobytes(&[MediaKind::Video]), 100);
}

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbImage::new(width, height)
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Jpeg)
        .unwrap();

    bytes
}

#[laravel::test]
async fn heic_photos_are_converted_to_jpg_with_the_first_converter_the_server_has(_: Application) {
    use laravel::process::{self, Invocation};

    let disk = storage::fake("public").unwrap();
    let written = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let output = written.clone();
    let processes = process::fake()
        .with(
            "heif-convert *",
            process::result().failed_to_start(std::io::ErrorKind::NotFound),
        )
        .with("magick *", move |process: &Invocation| {
            let target = process.arguments().last().unwrap().clone();
            std::fs::write(&target, jpeg(40, 30)).unwrap();
            *output.lock().unwrap() = target.to_string_lossy().into_owned();
            process::result()
        })
        .prevent_stray_processes();

    let media = media_store::store(
        &incoming("Holiday photo.heic", "image/heic", b"heic bytes"),
        UploadDetails::default(),
        false,
    )
    .await
    .unwrap();

    assert_eq!(media.mime_type.as_deref(), Some("image/jpeg"));
    assert_eq!(media.filename.as_deref(), Some("Holiday photo.jpg"));
    assert!(media.source.ends_with(".jpg"));
    assert_eq!((media.width, media.height), (Some(40), Some(30)));
    assert_eq!(disk.get(&media.source).await.unwrap(), jpeg(40, 30));
    processes.assert_ran_where(|process| {
        process.program() == "magick" && process.arguments()[1..4] == ["-orient", "TopLeft", "-quality"]
    });
    let target = written.lock().unwrap().clone();
    assert!(target.ends_with(".jpg"));
    assert!(!std::path::Path::new(&target).exists());
}

#[laravel::test]
async fn a_heic_photo_is_refused_when_no_converter_works(_: Application) {
    use laravel::process;

    let _disk = storage::fake("public").unwrap();
    let processes = process::fake()
        .with(
            "heif-convert *",
            process::result().failed_to_start(std::io::ErrorKind::NotFound),
        )
        .with(
            "magick *",
            process::result().error_output("no decode delegate").exit_code(1),
        )
        .with("sips *", process::result())
        .prevent_stray_processes();

    let refused = media_store::store(
        &incoming("photo.heic", "image/heic", b"heic"),
        UploadDetails::default(),
        false,
    )
    .await;

    assert!(matches!(refused, Err(UploadError::Heic)));
    assert_eq!(Media::query().count().await.unwrap(), 0);
    processes.assert_ran_where(|process| process.program() == "sips");
}

#[laravel::test]
async fn web_pages_are_refused_even_when_named_as_a_picture(app: Application) {
    let disk = storage::fake("public").unwrap();
    let editor = staff().await;
    let page = b"<!doctype html><html><body><script>alert(1)</script></body></html>".to_vec();

    for (bytes, name) in [
        (page.clone(), "page.html"),
        (page, "logo.svg"),
        (b"<img src=x onerror=alert(1)>".to_vec(), "logo.svg"),
    ] {
        upload(&app, &editor, Attachment::from_data(bytes, name), &[])
            .await
            .assert_invalid(&["file"]);
    }

    assert_eq!(Media::query().count().await.unwrap(), 0);
    assert!(disk.all_files("").try_next().await.unwrap().is_none());
}

const GIF: &[u8] = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff!\xf9\x04\x01\x00\x00\x01\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x01L\x00;";

#[laravel::test]
async fn a_file_is_stored_under_the_kind_its_bytes_show_not_its_name(app: Application) {
    let disk = storage::fake("public").unwrap();
    let editor = staff().await;
    let disguised = [GIF, b"<?php system($_GET['c']); ?>".as_slice()].concat();

    let (media, _) = uploaded(upload(&app, &editor, Attachment::from_data(disguised, "shell.php"), &[]).await).await;

    assert!(media.source.ends_with(".gif"), "{}", media.source);
    assert_eq!(media.filename.as_deref(), Some("shell.gif"));
    assert_eq!(media.mime_type.as_deref(), Some("image/gif"));
    let mut files = disk.all_files("");
    while let Some(file) = files.try_next().await.unwrap() {
        assert!(!file.ends_with(".php"), "{file}");
    }
}

#[laravel::test]
async fn a_web_page_named_as_a_phone_photo_is_refused_without_converting_it(app: Application) {
    let _disk = storage::fake("public").unwrap();
    let processes = laravel::process::fake().prevent_stray_processes();
    let editor = staff().await;

    upload(
        &app,
        &editor,
        Attachment::from_data(
            b"<!doctype html><html><script>alert(1)</script></html>".to_vec(),
            "page.heic",
        ),
        &[],
    )
    .await
    .assert_invalid_messages(&[("file", "This kind of file can’t be uploaded.")]);

    assert_eq!(Media::query().count().await.unwrap(), 0);
    processes.assert_nothing_ran();
}

fn sideways_phone_photo() -> Vec<u8> {
    let stored = image::RgbImage::from_fn(64, 32, |x, _| {
        if x < 16 {
            image::Rgb([220, 20, 20])
        } else {
            image::Rgb([20, 20, 220])
        }
    });
    let mut jpeg = Vec::new();
    stored
        .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .unwrap();
    let exif = [
        b"\xff\xe1\x00\x22Exif\x00\x00MM\x00\x2a\x00\x00\x00\x08".as_slice(),
        b"\x00\x01\x01\x12\x00\x03\x00\x00\x00\x01\x00\x06\x00\x00\x00\x00\x00\x00",
    ]
    .concat();

    [&jpeg[..2], &exif, &jpeg[2..]].concat()
}

#[laravel::test]
async fn a_converted_phone_photo_is_stored_upright_without_an_orientation_tag(_: Application) {
    use image::ImageDecoder as _;
    use laravel::process::{self, Invocation};

    let disk = storage::fake("public").unwrap();
    let _processes = process::fake()
        .with(
            "heif-convert *",
            process::result().failed_to_start(std::io::ErrorKind::NotFound),
        )
        .with("sips *", |process: &Invocation| {
            std::fs::write(process.arguments().last().unwrap(), sideways_phone_photo()).unwrap();
            process::result()
        })
        .with(
            "magick *",
            process::result().failed_to_start(std::io::ErrorKind::NotFound),
        )
        .prevent_stray_processes();

    let media = media_store::store(
        &incoming("portrait.heic", "image/heic", b"heic bytes"),
        UploadDetails::default(),
        false,
    )
    .await
    .unwrap();

    assert_eq!((media.width, media.height), (Some(32), Some(64)));
    let stored = disk.get(&media.source).await.unwrap();
    assert_eq!(media.size, Some(stored.len() as u64));
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(stored.to_vec()))
        .with_guessed_format()
        .unwrap()
        .into_decoder()
        .unwrap();
    assert_eq!(
        decoder.orientation().unwrap(),
        image::metadata::Orientation::NoTransforms
    );
    let upright = image::DynamicImage::from_decoder(decoder).unwrap().to_rgb8();
    assert_eq!(upright.dimensions(), (32, 64));
    assert!(upright.get_pixel(16, 4)[0] > 200 && upright.get_pixel(16, 4)[2] < 60);
    assert!(upright.get_pixel(16, 60)[2] > 200);
}

#[laravel::test]
async fn private_documents_link_to_the_admin_and_are_deleted_from_the_private_disk(app: Application) {
    storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    let editor = staff().await;

    let (document, json) = uploaded(
        app.post("/admin/media")
            .attach("file", Attachment::from_data(pdf(), "Menu.pdf"))
            .attach("thumbnail", Attachment::fake_image("page.png", 4, 4))
            .form([("private", "1")])
            .acting_as(&editor)
            .await,
    )
    .await;
    let thumbnail = document.thumbnail.clone().unwrap();
    assert!(document.is_private);
    assert_eq!(json["url"], format!("/admin/media/{}/file", document.id));
    assert_eq!(json["thumbnail_url"], Value::Null);
    assert_eq!(json["preview_url"], Value::Null);
    private.assert_exists(&document.source).await;
    private.assert_exists(&thumbnail).await;

    app.post("/admin/media/delete")
        .json(json!({ "ids": [document.id] }))
        .acting_as(&editor)
        .await
        .assert_ok();

    private.assert_missing(&document.source).await;
    private.assert_missing(&thumbnail).await;
    assert!(Media::find(document.id).await.unwrap().is_none());
}

#[laravel::test]
async fn a_png_named_heic_is_kept_as_the_png_it_is(app: Application) {
    use laravel::process;

    let disk = storage::fake("public").unwrap();
    let processes = process::fake().prevent_stray_processes();
    let mut png = Vec::new();
    image::RgbImage::new(20, 10)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();

    let (media, _) = uploaded(
        upload(
            &app,
            &staff().await,
            Attachment::from_data(png.clone(), "photo.heic"),
            &[],
        )
        .await,
    )
    .await;

    assert_eq!(media.mime_type.as_deref(), Some("image/png"));
    assert_eq!(media.filename.as_deref(), Some("photo.png"));
    assert!(media.source.ends_with(".png"));
    assert_eq!(disk.get(&media.source).await.unwrap(), png);
    processes.assert_nothing_ran();
}
