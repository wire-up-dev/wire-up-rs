use std::io::Cursor;
use std::net::IpAddr;

use app::models::{Media, Role, User};
use app::services::media_import::{self, RemoteError};
use app::services::public_url_guard::{self, UrlError};
use app::services::settings;
use image::{ImageFormat, RgbImage};
use laravel::http::client;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

const HOST: &str = "93.184.216.34";

fn jpeg(seed: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    RgbImage::from_pixel(30, 20, image::Rgb([seed, 120, 200]))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Jpeg)
        .unwrap();

    bytes
}

async fn staff() -> User {
    let role = Role::preset("editor").await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

#[test]
fn only_public_addresses_are_allowed() {
    for address in [
        "127.0.0.1",
        "10.1.2.3",
        "172.16.0.1",
        "192.168.1.1",
        "169.254.169.254",
        "100.64.0.1",
        "0.0.0.0",
        "198.18.0.1",
        "240.0.0.1",
        "::1",
        "fc00::1",
        "fe80::1",
        "::ffff:127.0.0.1",
        "2001:db8::1",
    ] {
        assert!(
            !public_url_guard::is_public(address.parse::<IpAddr>().unwrap()),
            "{address}"
        );
    }

    for address in [HOST, "1.1.1.1", "2606:4700:4700::1111"] {
        assert!(
            public_url_guard::is_public(address.parse::<IpAddr>().unwrap()),
            "{address}"
        );
    }
}

#[laravel::test]
async fn private_hosts_and_bad_urls_are_refused_before_any_request(_: Application) {
    let http = client::fake();

    for url in [
        "http://127.0.0.1/admin",
        "http://169.254.169.254/latest/meta-data",
        "http://[::1]/",
        "http://[::ffff:10.0.0.1]/",
        "http://localhost:8080/",
    ] {
        assert!(
            matches!(public_url_guard::assert_public(url).await, Err(UrlError::Private)),
            "{url}"
        );
    }
    for url in ["ftp://example.com/file", "not a url", "file:///etc/passwd"] {
        assert!(
            matches!(public_url_guard::get(url, 5, 1024).await, Err(UrlError::Invalid)),
            "{url}"
        );
    }

    http.assert_nothing_sent();
}

#[laravel::test]
async fn url_imports_follow_safe_redirects_and_keep_their_origin(_: Application) {
    let _ = storage::fake("public");
    let _http = client::fake()
        .with(
            &format!("{HOST}/start"),
            client::response()
                .status(302)
                .header("location", "/photos/sunset.jpg?size=large"),
        )
        .with(&format!("{HOST}/photos/*"), client::response().body(jpeg(1)));

    let media = media_import::import_from_url(&format!("http://{HOST}/start"), Some("Sunset".to_owned()))
        .await
        .unwrap();

    assert_eq!(media.mime_type.as_deref(), Some("image/jpeg"));
    assert_eq!(media.filename.as_deref(), Some("start.jpg"));
    assert_eq!(media.alt_text.as_deref(), Some("Sunset"));
    assert_eq!((media.width, media.height), (Some(30), Some(20)));
    assert_eq!(
        media.metadata,
        Some(json!({ "source": "url", "origin_url": format!("http://{HOST}/start") }))
    );
    assert!(storage::disk("public").unwrap().exists(&media.source).await.unwrap());
}

#[laravel::test]
async fn redirects_into_private_networks_or_loops_are_stopped(_: Application) {
    let http = client::fake()
        .with(
            &format!("{HOST}/sneaky"),
            client::response()
                .status(301)
                .header("location", "http://127.0.0.1/secret"),
        )
        .with(
            &format!("{HOST}/loop*"),
            client::response().status(302).header("location", "/loop"),
        );

    assert!(matches!(
        public_url_guard::get(&format!("http://{HOST}/sneaky"), 5, 1024).await,
        Err(UrlError::Private)
    ));
    assert!(matches!(
        public_url_guard::get(&format!("http://{HOST}/loop"), 5, 1024).await,
        Err(UrlError::TooManyRedirects)
    ));

    http.assert_not_sent(|request| request.url().contains("127.0.0.1"));
    http.assert_sent_count(5);
}

#[laravel::test]
async fn downloads_are_capped_and_checked(_: Application) {
    let _http = client::fake()
        .with(
            &format!("{HOST}/declared"),
            client::response().header("content-length", "5000").body("small"),
        )
        .with(
            &format!("{HOST}/streamed"),
            client::response().body(vec![0_u8; 3 * 1024 * 1024]),
        )
        .with(&format!("{HOST}/missing"), client::response().status(404))
        .with(&format!("{HOST}/notes.txt"), client::response().body("just some text"))
        .with(&format!("{HOST}/empty"), client::response().body(""));

    assert!(matches!(
        public_url_guard::get(&format!("http://{HOST}/declared"), 5, 1024).await,
        Err(UrlError::TooLarge(_))
    ));
    let error = public_url_guard::get(&format!("http://{HOST}/streamed"), 5, 2 * 1024 * 1024)
        .await
        .unwrap_err();
    assert_eq!(error.to_string(), "The file is larger than the 2 MB limit.");
    assert_eq!(
        media_import::import_from_url(&format!("http://{HOST}/missing"), None)
            .await
            .unwrap_err()
            .to_string(),
        "The URL responded with status 404."
    );
    assert!(matches!(
        media_import::import_from_url(&format!("http://{HOST}/notes.txt"), None).await,
        Err(RemoteError::Unsupported)
    ));
    assert!(matches!(
        media_import::import_from_url(&format!("http://{HOST}/empty"), None).await,
        Err(RemoteError::Empty)
    ));
}

#[laravel::test]
async fn urls_without_a_file_name_import_as_imported(_: Application) {
    let _ = storage::fake("public");
    let _http = client::fake().with(&format!("{HOST}/"), client::response().body(jpeg(2)));

    let media = media_import::import_from_url(&format!("http://{HOST}/"), None)
        .await
        .unwrap();

    assert_eq!(media.filename.as_deref(), Some("imported.jpg"));
}

#[laravel::test]
async fn posts_to_unreachable_hosts_fail_cleanly(_: Application) {
    let _http = client::fake().with(&format!("{HOST}/hook"), client::failed_connection());

    assert!(matches!(
        public_url_guard::post_json(&format!("http://{HOST}/hook"), &json!({ "a": 1 }), 5).await,
        Err(UrlError::Unreachable)
    ));
}

fn photo(id: i64, original: &str) -> serde_json::Value {
    json!({
        "id": id,
        "width": 3000,
        "height": 2000,
        "url": format!("https://www.pexels.com/photo/{id}/"),
        "photographer": "Jane Doe",
        "photographer_url": "https://www.pexels.com/@jane",
        "avg_color": "#336699",
        "alt": "",
        "src": {
            "original": original,
            "large": "https://images.pexels.com/photos/large.jpeg",
            "medium": "https://images.pexels.com/photos/medium.jpeg",
        },
    })
}

#[laravel::test]
async fn pexels_search_needs_a_key_and_normalizes_results(app: Application) {
    let editor = staff().await;
    let http = client::fake()
        .with(
            "api.pexels.com/v1/search*",
            client::response().json(json!({
                "photos": [photo(11, "https://images.pexels.com/photos/11/original.jpeg")],
                "next_page": "https://api.pexels.com/v1/search?page=2",
            })),
        )
        .with("api.pexels.com/v1/curated*", client::response().status(401))
        .with(
            "api.pexels.com/videos/popular*",
            client::response().json(json!({
                "videos": [{
                    "id": 22,
                    "width": 1920,
                    "height": 1080,
                    "duration": 75,
                    "url": "https://www.pexels.com/video/22/",
                    "image": "https://images.pexels.com/videos/22/poster.jpeg",
                    "user": { "name": "Sam", "url": "https://www.pexels.com/@sam" },
                    "video_files": [
                        { "file_type": "video/mp4", "width": 640, "height": 360, "link": "https://videos.pexels.com/small.mp4" },
                        { "file_type": "video/mp4", "width": 1920, "height": 1080, "link": "https://videos.pexels.com/large.mp4" },
                    ],
                }],
            })),
        );

    let unconfigured = app
        .get("/admin/media/pexels?query=forest")
        .acting_as(&editor)
        .await
        .assert_ok()
        .json();
    assert_eq!(unconfigured["results"], json!([]));
    assert_eq!(unconfigured["error"], "Add a Pexels API key in Integrations first.");
    http.assert_nothing_sent();

    settings::set([("pexels_api_key".to_owned(), json!("test-pexels-key"))])
        .await
        .unwrap();

    let photos = app
        .get("/admin/media/pexels?query=forest&kind=image&page=1")
        .acting_as(&editor)
        .await
        .assert_ok()
        .json();
    assert_eq!(photos["has_more"], true);
    assert_eq!(photos["results"][0]["id"], 11);
    assert_eq!(
        photos["results"][0]["thumb"],
        "https://images.pexels.com/photos/medium.jpeg"
    );
    assert_eq!(photos["results"][0]["photographer"], "Jane Doe");

    let rejected = app
        .get("/admin/media/pexels")
        .acting_as(&editor)
        .await
        .assert_ok()
        .json();
    assert_eq!(
        rejected["error"],
        "Pexels didn’t accept the API key. Check it in Integrations."
    );

    let videos = app
        .get("/admin/media/pexels?kind=video")
        .acting_as(&editor)
        .await
        .assert_ok()
        .json();
    assert_eq!(videos["has_more"], false);
    assert_eq!(
        videos["results"][0]["download_url"],
        "https://videos.pexels.com/large.mp4"
    );
    assert_eq!(videos["results"][0]["duration"], 75);

    http.assert_sent(|request| {
        request.url().contains("query=forest") && request.header("authorization") == Some("test-pexels-key")
    });
}

#[laravel::test]
async fn pexels_imports_keep_attribution_and_are_not_repeated(app: Application) {
    let _ = storage::fake("public");
    let editor = staff().await;
    settings::set([("pexels_api_key".to_owned(), json!("test-pexels-key"))])
        .await
        .unwrap();
    let http = client::fake()
        .with(
            "api.pexels.com/v1/photos/31",
            client::response().json(photo(31, "https://images.pexels.com/photos/31/original.jpeg")),
        )
        .with(
            "api.pexels.com/v1/photos/32",
            client::response().json(photo(32, "http://example.com/elsewhere.jpg")),
        )
        .with("images.pexels.com/*", client::response().body(jpeg(31)));

    let imported = app
        .post("/admin/media/pexels")
        .acting_as(&editor)
        .json(json!({ "kind": "image", "id": 31 }))
        .await
        .assert_ok()
        .json();
    let media = Media::find(imported["media"]["id"].as_i64().unwrap())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(media.alt_text.as_deref(), Some("Photo by Jane Doe"));
    assert_eq!(media.filename.as_deref(), Some("jane-doe-pexels-31.jpg"));
    assert_eq!((media.width, media.height), (Some(3000), Some(2000)));
    assert_eq!(
        media.metadata,
        Some(json!({
            "source": "pexels",
            "pexels_id": 31,
            "photographer": "Jane Doe",
            "photographer_url": "https://www.pexels.com/@jane",
            "pexels_url": "https://www.pexels.com/photo/31/",
        }))
    );
    assert_eq!(imported["media"]["credit"]["name"], "Jane Doe");

    let again = app
        .post("/admin/media/pexels")
        .acting_as(&editor)
        .json(json!({ "kind": "image", "id": 31 }))
        .await
        .assert_ok()
        .json();
    assert_eq!(again["media"]["id"], imported["media"]["id"]);
    http.assert_sent_count(2);

    app.post("/admin/media/pexels")
        .acting_as(&editor)
        .json(json!({ "kind": "image", "id": 32 }))
        .await
        .assert_invalid_messages(&[("id", "Only files from Pexels can be imported this way.")]);
    http.assert_not_sent(|request| request.url().contains("example.com"));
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
async fn a_pexels_import_the_disk_cannot_store_is_refused_and_logged(app: Application) {
    let logs = support::capture_logs();
    with_pexels_key().await;
    let _http = client::fake()
        .with(
            "api.pexels.com/v1/photos/41",
            client::response().json(photo(41, "https://images.pexels.com/photos/41/original.jpeg")),
        )
        .with("images.pexels.com/*", client::response().body(jpeg(41)));

    app.post("/admin/media/pexels")
        .acting_as(&staff().await)
        .json(json!({ "kind": "image", "id": 41 }))
        .await
        .assert_invalid_messages(&[("id", "The file could not be stored.")]);

    assert_eq!(Media::query().count().await.unwrap(), 0);
    assert_eq!(logs.lines_containing("Pexels import failed").len(), 1);
}

fn mp4() -> Vec<u8> {
    let mut bytes = b"\0\0\0\x18ftypmp42\0\0\0\0mp42isom".to_vec();
    bytes.extend_from_slice(&[0; 64]);

    bytes
}

fn video(id: i64, preview: &str) -> serde_json::Value {
    json!({
        "id": id,
        "width": 1920,
        "height": 1080,
        "duration": 12,
        "url": format!("https://www.pexels.com/video/{id}/"),
        "image": preview,
        "user": { "name": "Sam Lee", "url": "https://www.pexels.com/@sam" },
        "video_files": [
            { "file_type": "video/mp4", "width": 1920, "height": 1080, "link": format!("https://videos.pexels.com/{id}.mp4") },
        ],
    })
}

async fn with_pexels_key() {
    settings::set([("pexels_api_key".to_owned(), json!("test-pexels-key"))])
        .await
        .unwrap();
}

#[laravel::test]
async fn pexels_searches_are_cached_and_failures_are_told_apart(_: Application) {
    use app::services::pexels::{self, Kind, PexelsError};

    with_pexels_key().await;
    let http = client::fake()
        .with(
            "api.pexels.com/videos/search*",
            client::response().json(json!({
                "videos": [{
                    "id": 23,
                    "width": 1280,
                    "video_files": [{ "file_type": "video/webm", "link": "https://videos.pexels.com/23.webm" }],
                    "video_pictures": [{ "picture": "https://images.pexels.com/videos/23/frame.jpeg" }],
                }],
            })),
        )
        .with(
            "api.pexels.com/v1/search*",
            client::response().json(json!({
                "photos": [
                    { "id": 12, "src": { "original": "https://images.pexels.com/photos/12/original.jpeg", "tiny": "https://images.pexels.com/photos/12/tiny.jpeg" } },
                    { "id": 13, "src": { "original": "https://images.pexels.com/photos/13/original.jpeg" } },
                ],
            })),
        )
        .with("api.pexels.com/v1/photos/404", client::response().status(404))
        .with("api.pexels.com/v1/photos/500", client::response().status(500));

    let videos = pexels::search(Kind::Video, "ocean", 1).await.unwrap();
    assert_eq!(videos.results[0]["download_url"], "https://videos.pexels.com/23.webm");
    assert_eq!(
        videos.results[0]["thumb"],
        "https://images.pexels.com/videos/23/frame.jpeg"
    );
    assert_eq!(videos.results[0]["width"], 1280);
    pexels::search(Kind::Video, "ocean", 1).await.unwrap();
    assert_eq!(
        http.sent()
            .iter()
            .filter(|request| request.url().contains("/videos/search"))
            .count(),
        1
    );

    let photos = pexels::search(Kind::Photo, "forest", 1).await.unwrap();
    assert_eq!(
        photos.results[0]["thumb"],
        "https://images.pexels.com/photos/12/tiny.jpeg"
    );
    assert_eq!(
        photos.results[1]["thumb"],
        "https://images.pexels.com/photos/13/original.jpeg"
    );
    assert_eq!(
        photos.results[1]["preview"],
        "https://images.pexels.com/photos/13/original.jpeg"
    );

    assert!(matches!(
        pexels::find(Kind::Photo, 404).await,
        Err(PexelsError::NotFound)
    ));
    assert!(matches!(
        pexels::find(Kind::Photo, 500).await,
        Err(PexelsError::Unavailable)
    ));
}

#[laravel::test]
async fn pexels_videos_are_imported_with_a_poster_when_one_can_be_read(app: Application) {
    let _public = storage::fake("public");
    let editor = staff().await;
    with_pexels_key().await;
    let _http = client::fake()
        .with(
            "api.pexels.com/videos/videos/41",
            client::response().json(video(41, "https://images.pexels.com/videos/41/poster.jpeg")),
        )
        .with(
            "api.pexels.com/videos/videos/42",
            client::response().json(video(42, "https://images.pexels.com/videos/42/poster.jpeg")),
        )
        .with(
            "api.pexels.com/videos/videos/43",
            client::response().json(video(43, "https://images.pexels.com/videos/43/poster.jpeg")),
        )
        .with("videos.pexels.com/41.mp4", client::response().body(mp4()))
        .with(
            "videos.pexels.com/42.mp4",
            client::response().body({
                let mut bytes = mp4();
                bytes.push(42);
                bytes
            }),
        )
        .with(
            "videos.pexels.com/43.mp4",
            client::response().body({
                let mut bytes = mp4();
                bytes.push(43);
                bytes
            }),
        )
        .with("images.pexels.com/videos/41/*", client::response().body(jpeg(41)))
        .with("images.pexels.com/videos/42/*", client::response().body("not an image"))
        .with("images.pexels.com/videos/43/*", client::response().status(500));

    let mut imported = Vec::new();
    for id in [41, 42, 43] {
        let response = app
            .post("/admin/media/pexels")
            .acting_as(&editor)
            .json(json!({ "kind": "video", "id": id }))
            .await
            .assert_ok()
            .json();
        imported.push(
            Media::find(response["media"]["id"].as_i64().unwrap())
                .await
                .unwrap()
                .unwrap(),
        );
    }

    assert!(imported.iter().all(|media| media.r#type == "video"));
    assert_eq!(imported[0].alt_text.as_deref(), Some("Photo by Sam Lee"));
    assert!(imported[0].thumbnail.is_some());
    assert!(imported[1].thumbnail.is_none());
    assert!(imported[2].thumbnail.is_none());
}

#[laravel::test]
async fn a_pexels_photo_keeps_its_own_description(app: Application) {
    let _public = storage::fake("public");
    let editor = staff().await;
    with_pexels_key().await;
    let mut described = photo(33, "https://images.pexels.com/photos/33/original.jpeg");
    described["alt"] = json!("Pine forest at dawn");
    let _http = client::fake()
        .with("api.pexels.com/v1/photos/33", client::response().json(described))
        .with("images.pexels.com/*", client::response().body(jpeg(33)));

    let imported = app
        .post("/admin/media/pexels")
        .acting_as(&editor)
        .json(json!({ "kind": "image", "id": 33 }))
        .await
        .assert_ok()
        .json();

    let media = Media::find(imported["media"]["id"].as_i64().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(media.alt_text.as_deref(), Some("Pine forest at dawn"));
}

#[laravel::test]
async fn downloads_ask_for_the_file_uncompressed(_: Application) {
    let http = client::fake().with(&format!("{HOST}/photo.jpg"), client::response().body(jpeg(1)));

    public_url_guard::get(&format!("http://{HOST}/photo.jpg"), 5, 1024 * 1024)
        .await
        .unwrap();

    http.assert_sent(|request| request.header("accept-encoding") == Some("identity"));
}

#[laravel::test]
async fn a_pexels_download_that_is_not_an_image_is_refused(app: Application) {
    let _ = storage::fake("public");
    settings::set([("pexels_api_key".to_owned(), json!("test-pexels-key"))])
        .await
        .unwrap();
    let _http = client::fake()
        .with(
            "api.pexels.com/v1/photos/33",
            client::response().json(photo(33, "https://images.pexels.com/photos/33/original.jpeg")),
        )
        .with(
            "images.pexels.com/*",
            client::response().body("<script>alert(1)</script>"),
        );

    app.post("/admin/media/pexels")
        .acting_as(&staff().await)
        .json(json!({ "kind": "image", "id": 33 }))
        .await
        .assert_invalid_messages(&[("id", "Pexels sent an unexpected file type.")]);
    assert_eq!(Media::query().count().await.unwrap(), 0);
}
