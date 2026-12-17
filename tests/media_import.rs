use std::io::Cursor;
use std::path::{Path, PathBuf};

use app::models::Media;
use app::services::media_import::{self, ImportFile};
use app::services::media_store::{UploadError, local_mime};
use image::{ImageFormat, RgbImage};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

fn jpeg() -> Vec<u8> {
    let mut bytes = Vec::new();
    RgbImage::from_pixel(30, 20, image::Rgb([10, 120, 200]))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Jpeg)
        .unwrap();

    bytes
}

fn folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("wireup-import-{}", laravel::str::uuid()));
    std::fs::create_dir_all(&folder).unwrap();

    folder.canonicalize().unwrap()
}

fn write(folder: &Path, name: &str, contents: &[u8]) -> PathBuf {
    let path = folder.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, contents).unwrap();

    path
}

#[test]
fn local_files_are_typed_by_their_bytes_or_extension() {
    assert_eq!(local_mime("photo.png", &jpeg()).as_deref(), Some("image/jpeg"));
    assert_eq!(local_mime("logo.SVG", b"<svg/>").as_deref(), Some("image/svg+xml"));
    assert_eq!(local_mime("notes.txt", b"hello").as_deref(), Some("text/plain"));
    assert_eq!(local_mime("guide.pdf", b"%PDF-1.7").as_deref(), Some("application/pdf"));
    assert_eq!(local_mime("song.mp3", b"ID3").as_deref(), Some("audio/mpeg"));
    assert_eq!(local_mime("page.jpg", b"<html>").as_deref(), None);
    assert_eq!(local_mime("archive", b"data").as_deref(), None);
    assert_eq!(
        local_mime("logo.svg", b"not markup yet").as_deref(),
        Some("image/svg+xml")
    );
    assert_eq!(local_mime("clip.heics", b"zzzz").as_deref(), None);
    assert_eq!(local_mime("clip.heifs", b"zzzz").as_deref(), None);
    assert_eq!(
        local_mime("x", &encoded(ImageFormat::Png)).as_deref(),
        Some("image/png")
    );
    assert_eq!(
        local_mime("x", &encoded(ImageFormat::Gif)).as_deref(),
        Some("image/gif")
    );
    assert_eq!(
        local_mime("x", b"RIFF\x24\x00\x00\x00WEBPVP8 \x18\x00\x00\x00").as_deref(),
        Some("image/webp")
    );
    assert_eq!(
        local_mime("x", b"\0\0\0\x18ftypheic\0\0\0\0mif1heic").as_deref(),
        Some("image/heic")
    );
    assert_eq!(
        local_mime("x", b"\0\0\0\x18ftypavif\0\0\0\0mif1avif").as_deref(),
        Some("image/avif")
    );
}

#[test]
fn remote_files_are_typed_by_their_bytes() {
    let cases: [(&[u8], Option<&str>, &str); 8] = [
        (&jpeg(), Some("image/jpeg"), "jpg"),
        (&encoded(ImageFormat::Png), Some("image/png"), "png"),
        (&encoded(ImageFormat::Gif), Some("image/gif"), "gif"),
        (
            b"RIFF\x24\x00\x00\x00WEBPVP8 \x18\x00\x00\x00",
            Some("image/webp"),
            "webp",
        ),
        (b"%PDF-1.7", Some("application/pdf"), "pdf"),
        (b"\0\0\0\x14ftypqt  \0\0\0\0", Some("video/quicktime"), "mov"),
        (b"\0\0\0\x18ftypisom\0\0\0\0", Some("video/mp4"), "mp4"),
        (b"plain text", None, "bin"),
    ];

    for (bytes, mime_type, extension) in cases {
        assert_eq!(media_import::sniff(bytes), mime_type);
        assert_eq!(
            media_import::extension_for(mime_type.unwrap_or("text/plain")),
            extension
        );
    }
}

fn encoded(format: ImageFormat) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]))
        .write_to(&mut Cursor::new(&mut bytes), format)
        .unwrap();

    bytes
}

#[test]
fn the_import_folder_lists_nested_files_and_skips_hidden_ones() {
    let root = folder();
    write(&root, "logo.svg", b"<svg/>");
    write(&root, "brand/Hero.PNG", b"png");
    write(&root, ".DS_Store", b"x");
    write(&root, ".cache/hidden.png", b"x");
    write(&root, "docs/guide.pdf", b"%PDF");
    std::os::unix::fs::symlink(root.join("logo.svg"), root.join("link.svg")).unwrap();

    assert_eq!(
        media_import::files(&root, None).unwrap(),
        vec![
            ImportFile {
                path: "brand/Hero.PNG".to_owned(),
                bytes: 3
            },
            ImportFile {
                path: "docs/guide.pdf".to_owned(),
                bytes: 4
            },
            ImportFile {
                path: "logo.svg".to_owned(),
                bytes: 6
            },
        ]
    );
    assert_eq!(
        media_import::files(&root, Some(".png"))
            .unwrap()
            .into_iter()
            .map(|file| file.path)
            .collect::<Vec<_>>(),
        vec!["brand/Hero.PNG"]
    );

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn only_files_inside_the_import_folder_resolve() {
    let root = folder();
    let outside = folder();
    let logo = write(&root, "brand/logo.svg", b"<svg/>");
    let secret = write(&outside, "secret.txt", b"secret");
    std::os::unix::fs::symlink(&secret, root.join("link.txt")).unwrap();

    assert_eq!(
        media_import::resolve_within(&root, "brand/logo.svg"),
        Some(logo.clone())
    );
    assert_eq!(media_import::resolve_within(&root, logo.to_str().unwrap()), Some(logo));
    assert_eq!(media_import::resolve_within(&root, "brand"), None);
    assert_eq!(media_import::resolve_within(&root, "missing.png"), None);
    assert_eq!(media_import::resolve_within(&root, "../secret.txt"), None);
    assert_eq!(media_import::resolve_within(&root, secret.to_str().unwrap()), None);
    assert_eq!(media_import::resolve_within(&root, "link.txt"), None);

    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(outside).unwrap();
}

#[laravel::test]
async fn local_files_are_stored_like_uploads(_: Application) {
    let public = storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    let root = folder();

    let photo = write(&root, "Team Photo.png", &jpeg());
    let media = media_import::import_file(&photo, Some("Our team".to_owned()), false, true)
        .await
        .unwrap();
    assert_eq!(media.r#type, "image");
    assert_eq!(media.mime_type.as_deref(), Some("image/jpeg"));
    assert_eq!((media.width, media.height), (Some(30), Some(20)));
    assert_eq!(media.filename.as_deref(), Some("Team Photo.jpg"));
    assert_eq!(media.alt_text.as_deref(), Some("Our team"));
    assert_eq!(media.metadata, Some(json!({ "source": "import" })));
    assert!(media.source.starts_with("media/") && media.source.ends_with("_team-photo.jpg"));
    assert_eq!(public.get(&media.source).await.unwrap().to_vec(), jpeg());

    let again = media_import::import_file(&photo, None, false, true).await.unwrap();
    assert_eq!(again.id, media.id);

    let logo = write(
        &root,
        "logo.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><rect width="1"/></svg>"#,
    );
    let svg = media_import::import_file(&logo, None, false, false).await.unwrap();
    let stored = String::from_utf8(public.get(&svg.source).await.unwrap().to_vec()).unwrap();
    assert!(stored.contains("<rect") && !stored.contains("script"));
    assert_eq!(svg.alt_text.as_deref(), Some("logo"));
    assert_eq!(svg.metadata, None);

    let contract = write(&root, "contract.pdf", b"%PDF-1.7 contract");
    let document = media_import::import_file(&contract, None, true, false).await.unwrap();
    assert!(document.is_private);
    private.assert_exists(&document.source).await;
    public.assert_missing(&document.source).await;

    let disguised = write(&root, "page.jpg", b"<html><script>alert(1)</script></html>");
    assert!(matches!(
        media_import::import_file(&disguised, None, false, false).await,
        Err(UploadError::Unsupported)
    ));

    std::fs::remove_dir_all(root).unwrap();
}

#[laravel::test]
async fn the_import_command_stores_each_file_and_reports_failures(app: Application) {
    storage::fake("public").unwrap();
    let root = folder();
    let notes = write(&root, "notes.txt", b"Opening hours");
    let photo = write(&root, "photo.jpg", &jpeg());

    app.command(&format!(
        "wireup:media:import {} {} --alt=Imported",
        notes.display(),
        photo.display()
    ))
    .await
    .assert_successful();

    let imported = Media::query().get().await.unwrap();
    assert_eq!(imported.len(), 2);
    assert!(
        imported
            .iter()
            .all(|media| media.alt_text.as_deref() == Some("Imported"))
    );

    app.command(&format!("wireup:media:import {} /nowhere/missing.png", notes.display()))
        .await
        .assert_exit_code(1);
    assert_eq!(Media::query().count().await.unwrap(), 2);

    std::fs::remove_dir_all(root).unwrap();
}

#[laravel::test]
async fn the_import_command_names_files_it_refuses(app: Application) {
    storage::fake("public").unwrap();
    let root = folder();
    let disguised = write(&root, "page.jpg", b"<html><script>alert(1)</script></html>");

    app.command(&format!("wireup:media:import {}", disguised.display()))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("page.jpg: ");
    assert_eq!(Media::query().count().await.unwrap(), 0);

    std::fs::remove_dir_all(root).unwrap();
}

#[laravel::test]
async fn the_import_command_keeps_going_after_a_missing_file(app: Application) {
    storage::fake("public").unwrap();
    let root = folder();
    let notes = write(&root, "notes.txt", b"Opening hours");

    app.command(&format!("wireup:media:import /nowhere/missing.png {}", notes.display()))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("missing.png");

    let imported = Media::query().get().await.unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].filename.as_deref(), Some("notes.txt"));

    std::fs::remove_dir_all(root).unwrap();
}
