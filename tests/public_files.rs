use std::path::Path;

use app::models::{Page, Role, User};
use app::services::default_files;
use laravel::model::create;
use laravel::testing::prelude::*;

struct BuiltFile(std::path::PathBuf);

impl Drop for BuiltFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

struct ReleaseFolder(std::path::PathBuf);

impl Drop for ReleaseFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(folder: &Path, prefix: &str) -> Vec<String> {
    std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .flat_map(|entry| {
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                names(&entry.path(), &format!("{name}/"))
            } else {
                vec![name]
            }
        })
        .collect()
}

#[test]
fn every_default_image_is_part_of_the_program() {
    let public = Path::new(env!("CARGO_MANIFEST_DIR")).join("public");

    for name in names(&public.join("images"), "images/") {
        assert_eq!(
            default_files::find(&name).map(|(_, bytes)| bytes.to_vec()),
            Some(std::fs::read(public.join(&name)).unwrap()),
            "{name}"
        );
    }
    assert!(default_files::find("images/missing.svg").is_none());
}

#[tokio::test]
async fn an_installed_release_serves_the_default_images() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let release = ReleaseFolder(source.join(format!(
        "storage/framework/testing/release-{}",
        laravel::str::random(16)
    )));
    std::fs::create_dir_all(release.0.join("public/build")).unwrap();
    std::os::unix::fs::symlink(source.join("resources"), release.0.join("resources")).unwrap();
    let app = app::testing::configure()
        .with_env("APP_BASE_PATH", release.0.to_str().unwrap())
        .create();

    app.get("/images/socials/github-solid.svg")
        .await
        .assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header("cache-control", "public, max-age=86400")
        .assert_header_missing("set-cookie");
    app.get("/images/apple-touch-icon.png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    app.get("/favicon.ico")
        .await
        .assert_ok()
        .assert_header("content-type", "image/x-icon");
    app.get("/images/socials/missing.svg").await.assert_not_found();
}

#[laravel::test]
async fn built_assets_are_kept_for_a_year_and_other_files_are_not(app: Application) {
    let name = format!("caching-{}.css", laravel::str::random(16));
    let folder = laravel::config().app.public_path("build/assets");
    std::fs::create_dir_all(&folder).unwrap();
    let file = BuiltFile(folder.join(&name));
    std::fs::write(&file.0, "body{}").unwrap();

    app.get(format!("/build/assets/{name}"))
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=31536000, immutable");
    app.get("/build/assets/missing.css").await.assert_not_found();
    app.get("/images/favicon.svg")
        .await
        .assert_ok()
        .assert_header_missing("cache-control");
}

#[laravel::test]
async fn public_files_win_over_page_and_record_slugs(app: Application) {
    Page::factory().published().create().await.unwrap();

    app.get("/favicon.ico")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "image/")
        .assert_header_missing("set-cookie");
    app.get("/images/favicon.svg")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "image/svg+xml");
    app.get("/images/apple-touch-icon.png").await.assert_ok();

    app.get("/images/missing.svg").await.assert_not_found();
    app.get("/images/../Cargo.toml").await.assert_not_found();
    app.get("/.env").await.assert_not_found();
}

#[laravel::test]
async fn the_admin_links_the_default_favicon(app: Application) {
    let role = Role::preset("owner").await.unwrap();
    let owner = create!(User::factory().role(&role) {}).await.unwrap();

    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see(r#"<link rel="icon" type="image/svg+xml" href="/images/favicon.svg">"#)
        .assert_see(r#"<link rel="shortcut icon" href="/favicon.ico">"#);
}
