use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use app::jobs::{FetchSiteFonts, RunSiteImport};
use app::models::behaviours::BlockInput;
use app::models::{
    Activity, HasBlocks, HasTranslations, Media, Page, Passkey, RecordType, Revision, Role, Setting, Submission, User,
    Webhook,
};
use app::services::site_bundle::{self, MediaManifest, TABLES};
use app::services::{php_passkeys, settings, site_exporter, site_importer, svg_sanitizer, transfers};
use laravel::db::{self, Json};
use laravel::model::{create, update};
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

const STAMP: &str = "2026-01-01 10:00:00";

fn scratch_dir() -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    let directory = std::env::temp_dir().join(format!(
        "wireup-bundles-{}-{}-{}",
        std::process::id(),
        laravel::time::Timestamp::now().as_nanosecond(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&directory).unwrap();

    directory
}

fn write_zip(path: &Path, entries: &[(&str, Vec<u8>)]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());

    for (name, contents) in entries {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(contents).unwrap();
    }

    zip.finish().unwrap();
}

fn zip_entry(path: &Path, name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut file = zip.by_name(name).ok()?;
    let mut contents = Vec::new();
    file.read_to_end(&mut contents).unwrap();

    Some(contents)
}

fn zip_names(path: &Path) -> Vec<String> {
    let zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();

    zip.file_names().map(|name| name.unwrap().into_owned()).collect()
}

fn site_entry(path: &Path) -> Map<String, Value> {
    serde_json::from_slice::<Value>(&zip_entry(path, site_bundle::SITE_ENTRY).unwrap())
        .unwrap()
        .as_object()
        .cloned()
        .unwrap()
}

fn rows<'a>(site: &'a Map<String, Value>, table: &str) -> &'a Vec<Value> {
    site[table].as_array().unwrap()
}

fn locale_row() -> Value {
    json!({
        "id": 1, "code": "en", "name": "English", "endonym": "English", "script": "Latn", "regional": "en_GB",
        "rtl": 0, "active": 1, "published": 1, "created_at": STAMP, "updated_at": STAMP,
    })
}

fn page_row(id: i64, created_by: Option<i64>) -> Value {
    json!({
        "id": id, "metadata": "{}", "status": "published", "published_at": null, "created_by": created_by,
        "updated_by": created_by, "created_at": STAMP, "updated_at": STAMP,
    })
}

fn title_row(id: i64, page_id: i64, title: &str) -> Value {
    json!({
        "id": id, "key": "title", "body": title, "locale": "en", "translatable_type": "page",
        "translatable_id": page_id, "created_at": STAMP, "updated_at": STAMP,
    })
}

fn media_row(id: i64, source: &str, is_private: bool) -> Value {
    json!({
        "id": id, "type": "image", "source": source, "is_private": is_private, "created_at": STAMP, "updated_at": STAMP,
    })
}

fn record_type_row(fields: Value) -> Value {
    json!({
        "id": 1, "key": "events", "slug_prefix": "events", "name": "Events", "fields": fields,
        "created_at": STAMP, "updated_at": STAMP,
    })
}

fn setting_row(id: i64, key: &str, value: Value) -> Value {
    json!({ "id": id, "key": key, "value": value.to_string(), "created_at": STAMP, "updated_at": STAMP })
}

async fn make_bundle(tables: Value, files: &[(&str, &[u8])], overrides: Value) -> PathBuf {
    let mut tables = tables.as_object().cloned().unwrap_or_default();
    tables.entry("locales").or_insert_with(|| json!([locale_row()]));

    let mut site = Map::new();
    let mut counts = Vec::new();

    for table in site_bundle::tables(tables.contains_key("users")) {
        let table_rows = tables.get(table).cloned().unwrap_or_else(|| json!([]));
        counts.push((table, table_rows.as_array().map_or(0, Vec::len)));
        site.insert(table.to_owned(), table_rows);
    }

    let media = MediaManifest {
        count: files.len() as u64,
        ..MediaManifest::default()
    };
    let mut manifest = site_bundle::manifest(&counts, false, media).await.unwrap();

    for (key, value) in overrides.as_object().cloned().unwrap_or_default() {
        manifest[key] = value;
    }

    let mut entries = vec![
        (site_bundle::MANIFEST_ENTRY, manifest.to_string().into_bytes()),
        (site_bundle::SITE_ENTRY, Value::Object(site).to_string().into_bytes()),
    ];
    entries.extend(files.iter().map(|(name, contents)| (*name, contents.to_vec())));

    let path = scratch_dir().join("made.zip");
    write_zip(&path, &entries);

    path
}

async fn page_count() -> u64 {
    Page::query().count().await.unwrap()
}

async fn setting(key: &str) -> Option<Value> {
    settings::get(key).await.unwrap()
}

async fn role(key: &str, abilities: &[&str]) -> Role {
    let abilities = Json(
        abilities
            .iter()
            .map(|ability| (*ability).to_owned())
            .collect::<Vec<_>>(),
    );

    match Role::query().filter(Role::key.eq(key)).first().await.unwrap() {
        Some(mut role) => {
            update!(role { abilities }).await.unwrap();

            role
        }
        None => create!(Role {
            key,
            name: key,
            abilities
        })
        .await
        .unwrap(),
    }
}

#[test]
fn bundle_paths_must_stay_inside_the_bundle() {
    assert!(site_bundle::is_safe_relative_path("media/photo.jpg"));
    assert!(site_bundle::is_safe_relative_path("media/a..b.jpg"));
    assert!(!site_bundle::is_safe_relative_path(""));
    assert!(!site_bundle::is_safe_relative_path("/etc/passwd"));
    assert!(!site_bundle::is_safe_relative_path("media\\photo.jpg"));
    assert!(!site_bundle::is_safe_relative_path("C:media/photo.jpg"));
    assert!(!site_bundle::is_safe_relative_path("media/../escape.jpg"));
}

#[test]
fn only_media_library_file_types_are_accepted() {
    assert!(site_bundle::is_accepted_media_file("media/photo.JPG"));
    assert!(site_bundle::is_accepted_media_file("media/report.pdf"));
    assert!(site_bundle::is_accepted_media_file("media/logo.svg"));
    assert!(!site_bundle::is_accepted_media_file("media/shell.php"));
    assert!(!site_bundle::is_accepted_media_file("media/page.html"));
    assert!(!site_bundle::is_accepted_media_file("media/noextension"));
}

#[test]
fn svg_sanitizing_keeps_drawing_and_drops_script() {
    let dirty = concat!(
        r##"<?xml version="1.0"?><!-- note --><svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)">"##,
        r##"<script>alert(1)</script><circle cx="5" cy="5" r="4" fill="red" onclick="x()"/>"##,
        r##"<a href="javascript:alert(1)"><rect width="1" height="1"/></a>"##,
        r##"<use href="https://evil.test/sprite.svg#icon"/><use href="#local"/>"##,
        r##"<foreignObject><div>html</div></foreignObject></svg>"##,
    );
    let clean = svg_sanitizer::sanitize(dirty).unwrap();

    assert!(clean.contains(r#"<circle cx="5" cy="5" r="4" fill="red""#));
    assert!(clean.contains(r##"<use href="#local"/>"##));
    assert!(clean.contains("<rect"));
    assert!(!clean.contains("script"));
    assert!(!clean.contains("onload"));
    assert!(!clean.contains("onclick"));
    assert!(!clean.contains("javascript:"));
    assert!(!clean.contains("evil.test"));
    assert!(!clean.contains("foreignObject"));
    assert!(!clean.contains("<!--"));
    assert!(!clean.contains("<?xml"));
}

#[laravel::test]
async fn a_bundle_records_its_format_and_this_installs_migrations(_app: Application) {
    let manifest = site_bundle::manifest(&[("pages", 2)], true, MediaManifest::default())
        .await
        .unwrap();

    assert_eq!(manifest["format"], json!(1));
    assert_eq!(
        manifest["migrations"],
        json!(site_bundle::applied_migrations().await.unwrap())
    );
    assert_eq!(manifest["with_secrets"], json!(true));
    assert_eq!(manifest["tables"], json!({ "pages": 2 }));
    assert_eq!(manifest["media"], json!({ "count": 0, "bytes": 0, "missing": [] }));
    assert!(site_bundle::incompatibilities(&manifest).await.unwrap().is_empty());

    assert_eq!(manifest["app"], json!(site_bundle::APP));

    let foreign = json!({ "format": 2, "app": site_bundle::APP, "migrations": 9999 });
    let problems = site_bundle::incompatibilities(&foreign).await.unwrap();

    assert_eq!(problems.len(), 2);
    assert_eq!(problems[0], "This bundle uses format 2; this install reads format 1.");
    assert!(problems[1].starts_with("The bundle comes from a newer install (9999 migrations against "));

    let from_php = json!({ "format": 1, "app_version": "0.9.6", "migrations": 9999 });
    assert!(site_bundle::incompatibilities(&from_php).await.unwrap().is_empty());
}

#[laravel::test]
async fn inspecting_reports_what_a_bundle_holds_without_writing(_app: Application) {
    Page::factory().published().create().await.unwrap();
    let bundle = make_bundle(json!({ "pages": [page_row(500, None)] }), &[], json!({})).await;
    let before = page_count().await;

    let report = site_importer::inspect(&bundle, false).await.unwrap();

    assert!(!report.imported);
    assert!(report.problems.is_empty());
    assert_eq!(report.table("pages"), 1);
    assert_eq!(page_count().await, before);
    assert!(Page::find(500).await.unwrap().is_none());
}

#[laravel::test]
async fn importing_replaces_the_whole_site(_app: Application) {
    let doomed = Page::factory().published().create().await.unwrap();
    Revision::factory().create().await.unwrap();
    let bundle = make_bundle(
        json!({ "pages": [page_row(500, None)], "translations": [title_row(900, 500, "Imported Page")] }),
        &[],
        json!({}),
    )
    .await;

    let report = site_importer::import(&bundle, None, false).await.unwrap();

    assert!(report.imported);
    assert!(Page::find(doomed.id).await.unwrap().is_none());
    assert_eq!(
        Page::find(500)
            .await
            .unwrap()
            .unwrap()
            .translation("title")
            .await
            .unwrap(),
        "Imported Page"
    );
    assert_eq!(Revision::query().count().await.unwrap(), 0);
}

fn local_fonts_app() -> Application {
    app::testing::configure()
        .with_env("WIREUP_LOCAL_FONTS", "true")
        .create()
}

#[laravel::test(app = local_fonts_app)]
async fn an_import_queues_a_copy_of_the_sites_fonts(_app: Application) {
    let bundle = make_bundle(json!({}), &[], json!({})).await;
    let queue = queue::fake();

    site_importer::inspect(&bundle, false).await.unwrap();
    queue.assert_not_pushed::<FetchSiteFonts>();

    assert!(site_importer::import(&bundle, None, false).await.unwrap().imported);
    queue.assert_pushed_times::<FetchSiteFonts>(1);
}

#[laravel::test]
async fn rows_without_timestamps_get_the_import_time(_app: Application) {
    let mut title = title_row(900, 500, "Bulk Inserted");
    title["created_at"] = Value::Null;
    title["updated_at"] = Value::Null;
    let bundle = make_bundle(
        json!({ "pages": [page_row(500, None)], "translations": [title] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    let page = Page::find(500).await.unwrap().unwrap();

    assert_eq!(page.translation("title").await.unwrap(), "Bulk Inserted");
    assert_eq!(page.published_at, None);
}

#[laravel::test]
async fn imported_content_is_credited_to_the_owner(_app: Application) {
    let owner = User::factory().create().await.unwrap();
    let bundle = make_bundle(
        json!({ "pages": [page_row(501, Some(99)), page_row(502, None)] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, Some(owner.id), false).await.unwrap();

    let credited = Page::find(501).await.unwrap().unwrap();
    let uncredited = Page::find(502).await.unwrap().unwrap();

    assert_eq!(credited.created_by, Some(owner.id));
    assert_eq!(credited.updated_by, Some(owner.id));
    assert_eq!(uncredited.created_by, None);
}

#[laravel::test]
async fn a_plain_field_label_becomes_a_localized_label(_app: Application) {
    let fields = json!([
        { "key": "venue", "type": "text", "label": "Venue" },
        { "key": "when", "type": "date", "label": { "en": "When" } },
        { "key": "blank", "type": "text" },
    ]);
    let bundle = make_bundle(
        json!({ "record_types": [record_type_row(Value::String(fields.to_string()))] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    let record_type = RecordType::find(1).await.unwrap().unwrap();
    let fields = record_type.fields.unwrap();

    assert_eq!(fields[0]["label"], json!({ "en": "Venue" }));
    assert_eq!(fields[1]["label"], json!({ "en": "When" }));
    assert_eq!(fields[2]["label"], json!({ "en": "" }));
}

#[laravel::test]
async fn unusable_record_type_fields_become_an_empty_blueprint(_app: Application) {
    let bundle = make_bundle(
        json!({ "record_types": [record_type_row(json!("not json"))] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    assert_eq!(RecordType::find(1).await.unwrap().unwrap().fields, Some(json!([])));
}

#[laravel::test]
async fn media_files_are_restored_onto_their_disks(_app: Application) {
    let public = storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    let bundle = make_bundle(
        json!({ "media": [media_row(1, "media/photo.jpg", false), media_row(2, "media/contract.pdf", true)] }),
        &[("media/photo.jpg", b"jpeg-bytes"), ("media/contract.pdf", b"signed")],
        json!({}),
    )
    .await;

    let report = site_importer::import(&bundle, None, false).await.unwrap();

    assert_eq!(report.media.present, 2);
    public.assert_contents("media/photo.jpg", "jpeg-bytes").await;
    public.assert_missing("media/contract.pdf").await;
    private.assert_contents("media/contract.pdf", "signed").await;
}

#[laravel::test]
async fn a_bundle_missing_a_media_file_is_refused(_app: Application) {
    storage::fake("public").unwrap();
    let before = page_count().await;
    let bundle = make_bundle(
        json!({ "pages": [page_row(500, None)], "media": [media_row(1, "media/absent.jpg", false)] }),
        &[],
        json!({}),
    )
    .await;

    let report = site_importer::import(&bundle, None, false).await.unwrap();

    assert!(!report.imported);
    assert_eq!(
        report.problems,
        ["1 media file(s) named in the bundle are not inside it."]
    );
    assert_eq!(report.media.missing, ["media/absent.jpg"]);
    assert_eq!(page_count().await, before);
}

#[laravel::test]
async fn a_bundle_carrying_files_the_library_refuses_is_refused(_app: Application) {
    let public = storage::fake("public").unwrap();
    let bundle = make_bundle(
        json!({ "media": [media_row(1, "media/shell.php", false), media_row(2, "uploads/photo.jpg", false)] }),
        &[("media/shell.php", b"<?php"), ("uploads/photo.jpg", b"jpeg")],
        json!({}),
    )
    .await;

    let report = site_importer::import(&bundle, None, false).await.unwrap();

    assert!(!report.imported);
    assert_eq!(
        report.problems,
        ["2 media file(s) in the bundle aren’t a kind of file the media library accepts."]
    );
    public.assert_missing("media/shell.php").await;
}

#[laravel::test]
async fn imported_svgs_lose_their_scripts(_app: Application) {
    let public = storage::fake("public").unwrap();
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><circle r="4"/></svg>"#;
    let bundle = make_bundle(
        json!({ "media": [media_row(1, "media/logo.svg", false)] }),
        &[("media/logo.svg", svg)],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    let stored = String::from_utf8(
        storage::disk("public")
            .unwrap()
            .get("media/logo.svg")
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();

    public.assert_exists("media/logo.svg").await;
    assert!(stored.contains("<circle"));
    assert!(!stored.contains("script"));
}

#[laravel::test]
async fn imported_blocks_lose_dangerous_markup(_app: Application) {
    let content = json!({ "body": { "en": "<p onclick=\"steal()\">Hello</p><script>alert(1)</script>" } });
    let bundle = make_bundle(
        json!({
            "pages": [page_row(500, None)],
            "blocks": [{
                "id": 1, "blockable_type": "page", "blockable_id": 500, "type": "rich-text", "position": 0,
                "content": content.to_string(), "created_at": STAMP, "updated_at": STAMP,
            }],
        }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    let block = app::models::Block::find(1).await.unwrap().unwrap();
    let body = block.content.unwrap()["body"]["en"].as_str().unwrap().to_owned();

    assert!(body.contains("Hello"));
    assert!(!body.contains("onclick"));
    assert!(!body.contains("<script"));
}

#[laravel::test]
async fn a_bundle_from_a_newer_install_is_refused(_app: Application) {
    let before = page_count().await;
    let bundle = make_bundle(
        json!({ "pages": [page_row(500, None)] }),
        &[],
        json!({ "migrations": 9999 }),
    )
    .await;

    let report = site_importer::import(&bundle, None, false).await.unwrap();

    assert!(!report.imported);
    assert_eq!(report.problems.len(), 1);
    assert!(report.problems[0].starts_with("The bundle comes from a newer install"));
    assert_eq!(page_count().await, before);
}

#[laravel::test]
async fn cached_settings_refresh_after_an_import(_app: Application) {
    settings::set([("currency".to_owned(), json!("CAD"))]).await.unwrap();
    assert_eq!(setting("currency").await, Some(json!("CAD")));
    let bundle = make_bundle(
        json!({ "settings": [setting_row(1, "currency", json!("EUR"))] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    assert_eq!(setting("currency").await, Some(json!("EUR")));
}

#[laravel::test]
async fn credentials_in_a_bundle_are_encrypted_as_they_import(_app: Application) {
    let bundle = make_bundle(
        json!({ "settings": [setting_row(1, "pexels_api_key", json!("plain-key"))] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    let stored = Setting::query()
        .filter(Setting::key.eq("pexels_api_key"))
        .first()
        .await
        .unwrap()
        .unwrap();

    assert_ne!(stored.value, Some(json!("plain-key")));
    assert_eq!(setting("pexels_api_key").await, Some(json!("plain-key")));
}

#[laravel::test]
async fn private_settings_survive_when_the_importer_may_not_change_them(_app: Application) {
    settings::set([
        ("mail_host".to_owned(), json!("smtp.keep.test")),
        ("pexels_api_key".to_owned(), json!("keep-secret")),
    ])
    .await
    .unwrap();
    let bundle = make_bundle(
        json!({ "settings": [
            setting_row(1, "currency", json!("EUR")),
            setting_row(2, "mail_host", json!("smtp.bundle.test")),
        ] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, true).await.unwrap();

    assert_eq!(setting("currency").await, Some(json!("EUR")));
    assert_eq!(setting("mail_host").await, Some(json!("smtp.keep.test")));
    assert_eq!(setting("pexels_api_key").await, Some(json!("keep-secret")));

    site_importer::import(&bundle, None, false).await.unwrap();

    assert_eq!(setting("mail_host").await, Some(json!("smtp.bundle.test")));
    assert_eq!(setting("pexels_api_key").await, None);
}

#[laravel::test]
async fn settings_without_a_usable_id_import_alongside_the_kept_private_ones(_app: Application) {
    settings::set([("pexels_api_key".to_owned(), json!("keep-secret"))])
        .await
        .unwrap();
    let mut blank = setting_row(0, "currency", json!("EUR"));
    blank["id"] = Value::Null;
    let mut flagged = setting_row(0, "site_title", json!("Bundle"));
    flagged["id"] = json!(true);
    let bundle = make_bundle(
        json!({ "settings": [blank, flagged, setting_row(1, "contact_email", json!("owner@example.com"))] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, true).await.unwrap();

    assert_eq!(setting("currency").await, Some(json!("EUR")));
    assert_eq!(setting("site_title").await, Some(json!("Bundle")));
    assert_eq!(setting("contact_email").await, Some(json!("owner@example.com")));
    assert_eq!(setting("pexels_api_key").await, Some(json!("keep-secret")));
}

#[laravel::test]
async fn imported_redirects_work_straight_away(app: Application) {
    app.get("/old-path").await.assert_not_found();
    let bundle = make_bundle(
        json!({ "redirects": [{
            "id": 1, "from": "/old-path", "to": "/new-path", "status_code": 301, "origin": "manual", "hits": 0,
            "last_hit_at": null, "created_at": STAMP, "updated_at": STAMP,
        }] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    app.get("/old-path")
        .await
        .assert_status(301)
        .assert_redirect_to("http://localhost/new-path");
}

#[laravel::test]
async fn preset_roles_get_access_to_imported_content_types(_app: Application) {
    let admin = role("admin", &[]).await;
    let author = role("author", &["pages.view"]).await;
    let editor = role("editor", &["records.events.view"]).await;
    let viewer = role("viewer", &[]).await;
    let bundle = make_bundle(
        json!({ "record_types": [record_type_row(json!("[]"))] }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    let abilities = |role: Role| async move { Role::find(role.id).await.unwrap().unwrap().abilities.0 };

    assert_eq!(
        abilities(admin).await,
        [
            "records.events.view",
            "records.events.create",
            "records.events.edit",
            "records.events.delete"
        ]
    );
    assert_eq!(
        abilities(author).await,
        [
            "pages.view",
            "records.events.view",
            "records.events.create",
            "records.events.edit"
        ]
    );
    assert_eq!(abilities(editor).await, ["records.events.view"]);
    assert!(abilities(viewer).await.is_empty());
}

#[laravel::test]
async fn broken_bundles_fail_with_a_reason(_app: Application) {
    let directory = scratch_dir();
    let garbage = directory.join("garbage.zip");
    std::fs::write(&garbage, b"not a zip").unwrap();
    let no_manifest = directory.join("no-manifest.zip");
    write_zip(&no_manifest, &[(site_bundle::SITE_ENTRY, b"{}".to_vec())]);
    let unreadable = directory.join("unreadable.zip");
    write_zip(
        &unreadable,
        &[
            (site_bundle::MANIFEST_ENTRY, b"{not json".to_vec()),
            (site_bundle::SITE_ENTRY, b"{}".to_vec()),
        ],
    );

    let error = |path: PathBuf| async move { site_importer::inspect(&path, false).await.unwrap_err().to_string() };

    assert!(error(garbage).await.starts_with("Unable to read the bundle at "));
    assert_eq!(error(no_manifest).await, "The bundle is missing manifest.json.");
    assert_eq!(error(unreadable).await, "The bundle has an unreadable manifest.json.");
}

#[laravel::test]
async fn exporting_writes_the_manifest_rows_and_media(_app: Application) {
    let public = storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    Page::factory().published().create().await.unwrap();
    public.put("media/photo.jpg", "jpeg-bytes").await.unwrap();
    private.put("media/contract.pdf", "signed").await.unwrap();
    create!(Media {
        r#type: "image",
        source: "media/photo.jpg"
    })
    .await
    .unwrap();
    create!(Media {
        r#type: "document",
        source: "media/contract.pdf",
        is_private: true
    })
    .await
    .unwrap();
    let path = scratch_dir().join("nested/bundle.zip");

    let manifest = site_exporter::export(&path, false).await.unwrap();

    let names = zip_names(&path);
    let site = site_entry(&path);

    assert!(names.contains(&site_bundle::MANIFEST_ENTRY.to_owned()));
    assert!(names.contains(&site_bundle::SITE_ENTRY.to_owned()));
    assert_eq!(zip_entry(&path, "media/photo.jpg").unwrap(), b"jpeg-bytes");
    assert_eq!(zip_entry(&path, "media/contract.pdf").unwrap(), b"signed");
    assert_eq!(manifest["media"]["count"], json!(2));
    assert_eq!(manifest["media"]["bytes"], json!(16));
    assert_eq!(manifest["tables"]["pages"], json!(page_count().await));
    assert_eq!(site.keys().cloned().collect::<Vec<_>>(), TABLES);
    assert_eq!(rows(&site, "media").len(), 2);
}

#[laravel::test]
async fn media_rows_without_a_file_are_reported_missing(_app: Application) {
    let public = storage::fake("public").unwrap();
    public.put("media/present.jpg", "jpeg").await.unwrap();

    for source in ["media/present.jpg", "media/absent.jpg", "", "media/../escape.jpg"] {
        create!(Media {
            r#type: "image",
            source
        })
        .await
        .unwrap();
    }

    let manifest = site_exporter::export(&scratch_dir().join("bundle.zip"), false)
        .await
        .unwrap();

    assert_eq!(manifest["media"]["count"], json!(1));
    assert_eq!(
        manifest["media"]["missing"],
        json!(["media/absent.jpg", "", "media/../escape.jpg"])
    );
}

#[laravel::test]
async fn media_rows_sharing_a_file_export_it_once(_app: Application) {
    let public = storage::fake("public").unwrap();
    public.put("media/shared.jpg", "jpeg").await.unwrap();

    for _ in 0..2 {
        create!(Media {
            r#type: "image",
            source: "media/shared.jpg"
        })
        .await
        .unwrap();
    }
    let path = scratch_dir().join("bundle.zip");

    let manifest = site_exporter::export(&path, false).await.unwrap();

    assert_eq!(zip_entry(&path, "media/shared.jpg").unwrap(), b"jpeg");
    assert_eq!(manifest["media"]["count"], json!(1));
    assert_eq!(manifest["media"]["bytes"], json!(4));
    assert_eq!(rows(&site_entry(&path), "media").len(), 2);
}

#[laravel::test]
async fn credentials_stay_out_of_a_bundle_unless_asked_for(_app: Application) {
    storage::fake("public").unwrap();
    settings::set([
        ("pexels_api_key".to_owned(), json!("secret-key")),
        ("mail_host".to_owned(), json!("smtp.example.com")),
        ("currency".to_owned(), json!("CAD")),
    ])
    .await
    .unwrap();
    let path = scratch_dir().join("bundle.zip");
    let keyed = |site: &Map<String, Value>| {
        rows(site, "settings")
            .iter()
            .map(|row| (row["key"].as_str().unwrap().to_owned(), row["value"].clone()))
            .collect::<Map<String, Value>>()
    };

    site_exporter::export(&path, false).await.unwrap();
    let without = keyed(&site_entry(&path));

    assert!(!without.contains_key("pexels_api_key"));
    assert!(!without.contains_key("mail_host"));
    assert_eq!(without["currency"], json!("\"CAD\""));

    let manifest = site_exporter::export(&path, true).await.unwrap();
    let with = keyed(&site_entry(&path));

    assert_eq!(manifest["with_secrets"], json!(true));
    assert_eq!(with["pexels_api_key"], json!("\"secret-key\""));
    assert_eq!(with["mail_host"], json!("\"smtp.example.com\""));
}

#[laravel::test]
async fn signed_preview_urls_are_stripped_from_exported_json(_app: Application) {
    storage::fake("public").unwrap();
    let page = Page::factory().published().create().await.unwrap();
    let image = json!({
        "id": 7, "source": "media/hero.jpg", "preview": "https://example.test/img/hero.jpg?signature=abc",
        "crop_src": "https://example.test/img/hero.jpg?signature=def",
    });
    let content = json!({ "image": image });
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "photo".to_owned(),
        content: content.as_object().cloned().unwrap(),
    }])
    .await
    .unwrap();
    settings::set([(
        "favicon".to_owned(),
        json!({ "source": "media/hero.jpg", "preview": "x?signature=1" }),
    )])
    .await
    .unwrap();
    let stored = app::models::Block::query()
        .first()
        .await
        .unwrap()
        .unwrap()
        .content
        .unwrap();
    assert!(stored["image"].get("preview").is_some());
    let path = scratch_dir().join("bundle.zip");

    site_exporter::export(&path, false).await.unwrap();

    let raw = String::from_utf8(zip_entry(&path, site_bundle::SITE_ENTRY).unwrap()).unwrap();
    let site = site_entry(&path);
    let block = rows(&site, "blocks")
        .iter()
        .find(|row| row["blockable_id"] == json!(page.id))
        .unwrap();
    let content: Value = serde_json::from_str(block["content"].as_str().unwrap()).unwrap();

    assert!(!raw.contains("signature="));
    assert!(!raw.contains("crop_src"));
    assert!(raw.contains("media/hero.jpg"));
    assert_eq!(content["image"], json!({ "id": 7, "source": "media/hero.jpg" }));
}

#[laravel::test]
async fn exporting_leaves_json_alone_when_there_is_nothing_to_strip(_app: Application) {
    storage::fake("public").unwrap();
    let page = Page::factory().published().create().await.unwrap();
    let content = json!({ "body": { "en": "<p>Hello</p>" } });
    page.update_blocks(&[BlockInput {
        id: None,
        r#type: "rich-text".to_owned(),
        content: content.as_object().cloned().unwrap(),
    }])
    .await
    .unwrap();
    let title = BTreeMapTexts::title("{not actually json");
    page.store_translations(&title).await.unwrap();
    let path = scratch_dir().join("bundle.zip");

    site_exporter::export(&path, false).await.unwrap();

    let site = site_entry(&path);
    let block = rows(&site, "blocks")
        .iter()
        .find(|row| row["blockable_id"] == json!(page.id))
        .unwrap();
    let content: Value = serde_json::from_str(block["content"].as_str().unwrap()).unwrap();

    assert_eq!(content["body"]["en"], json!("<p>Hello</p>"));
    assert!(
        rows(&site, "translations")
            .iter()
            .any(|row| row["body"] == json!("{not actually json"))
    );
}

#[laravel::test]
async fn exporting_fails_when_the_bundle_cannot_be_written(_app: Application) {
    storage::fake("public").unwrap();
    let occupied = scratch_dir().join("occupied.zip");
    std::fs::create_dir_all(&occupied).unwrap();

    let error = site_exporter::export(&occupied, false).await.unwrap_err();

    assert!(error.to_string().starts_with("Unable to write the bundle to "));
}

#[laravel::test]
async fn a_site_survives_an_export_and_import_round_trip(_app: Application) {
    let public = storage::fake("public").unwrap();
    let page = Page::factory().published().create().await.unwrap();
    page.store_translations(&BTreeMapTexts::title("Round Trip"))
        .await
        .unwrap();
    public.put("media/photo.jpg", "jpeg-bytes").await.unwrap();
    create!(Media {
        r#type: "image",
        source: "media/photo.jpg"
    })
    .await
    .unwrap();
    settings::set([("currency".to_owned(), json!("CAD"))]).await.unwrap();
    let path = scratch_dir().join("bundle.zip");

    site_exporter::export(&path, false).await.unwrap();
    Page::query().delete().await.unwrap();
    public.delete("media/photo.jpg").await.unwrap();
    settings::set([("currency".to_owned(), json!("EUR"))]).await.unwrap();

    let report = site_importer::import(&path, None, false).await.unwrap();

    assert!(report.imported, "{:?}", report.problems);
    assert_eq!(
        Page::find(page.id)
            .await
            .unwrap()
            .unwrap()
            .translation("title")
            .await
            .unwrap(),
        "Round Trip"
    );
    public.assert_contents("media/photo.jpg", "jpeg-bytes").await;
    assert_eq!(setting("currency").await, Some(json!("CAD")));
}

#[laravel::test]
async fn the_import_job_imports_and_summarizes_a_pending_import(app: Application) {
    let bundle = make_bundle(
        json!({ "pages": [page_row(500, None)], "translations": [title_row(900, 500, "Queued Page")] }),
        &[],
        json!({}),
    )
    .await;
    transfers::mark_pending("made.zip").await.unwrap();

    app.job(RunSiteImport {
        path: bundle.display().to_string(),
        owner_id: None,
        delete_bundle: false,
    })
    .await
    .assert_succeeded();

    let state = transfers::state().await;

    assert_eq!(state.status, "finished");
    assert_eq!(
        state.output.as_deref(),
        Some("1 locales, 1 pages, 1 translations, 0 media files")
    );
    assert!(Page::find(500).await.unwrap().is_some());
    assert!(bundle.exists());
    let bundle_name = bundle.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        Activity::query()
            .get()
            .await
            .unwrap()
            .iter()
            .any(|activity| activity.event == "system.site_imported"
                && activity.subject_label.as_deref() == Some(bundle_name.as_str()))
    );
}

#[laravel::test]
async fn the_import_job_does_nothing_unless_an_import_is_pending(app: Application) {
    let bundle = make_bundle(json!({ "pages": [page_row(500, None)] }), &[], json!({})).await;

    app.job(RunSiteImport {
        path: bundle.display().to_string(),
        owner_id: None,
        delete_bundle: true,
    })
    .await
    .assert_succeeded();

    assert_eq!(transfers::state().await.status, "idle");
    assert!(Page::find(500).await.unwrap().is_none());
    assert!(bundle.exists());
}

#[laravel::test]
async fn the_import_job_records_why_a_bundle_was_rejected(app: Application) {
    let before = page_count().await;
    let bundle = make_bundle(json!({ "pages": [page_row(500, None)] }), &[], json!({ "format": 2 })).await;
    transfers::mark_pending("made.zip").await.unwrap();

    app.job(RunSiteImport {
        path: bundle.display().to_string(),
        owner_id: None,
        delete_bundle: true,
    })
    .await
    .assert_succeeded();

    let state = transfers::state().await;

    assert_eq!(state.status, "failed");
    assert_eq!(
        state.output.as_deref(),
        Some("This bundle uses format 2; this install reads format 1.")
    );
    assert_eq!(page_count().await, before);
    assert!(!bundle.exists());
}

#[laravel::test]
async fn the_import_job_deletes_a_staged_bundle_after_importing_it(app: Application) {
    let bundle = make_bundle(json!({}), &[], json!({})).await;
    transfers::mark_pending("made.zip").await.unwrap();

    app.job(RunSiteImport {
        path: bundle.display().to_string(),
        owner_id: None,
        delete_bundle: true,
    })
    .await
    .assert_succeeded();

    assert_eq!(transfers::state().await.status, "finished");
    assert!(!bundle.exists());
}

#[laravel::test]
async fn the_import_job_fails_on_an_unreadable_bundle(app: Application) {
    transfers::mark_pending("gone.zip").await.unwrap();

    app.job(RunSiteImport {
        path: scratch_dir().join("gone.zip").display().to_string(),
        owner_id: None,
        delete_bundle: false,
    })
    .await
    .assert_failed();
}

#[laravel::test]
async fn a_failed_import_job_records_the_error_and_cleans_up(_app: Application) {
    let directory = scratch_dir();
    let staged = directory.join("staged.zip");
    std::fs::write(&staged, b"not a zip").unwrap();
    transfers::mark_pending("staged.zip").await.unwrap();

    RunSiteImport {
        path: staged.display().to_string(),
        owner_id: None,
        delete_bundle: true,
    }
    .dispatch()
    .await
    .ok();

    let state = transfers::state().await;

    assert_eq!(state.status, "failed");
    assert!(state.output.unwrap().starts_with("Unable to read the bundle at "));
    assert!(!staged.exists());
}

#[laravel::test]
async fn the_import_job_runs_on_the_system_queue(_app: Application) {
    let queue = queue::fake();

    RunSiteImport {
        path: "bundle.zip".to_owned(),
        owner_id: None,
        delete_bundle: false,
    }
    .dispatch()
    .await
    .unwrap();

    queue.assert_pushed_where::<RunSiteImport>(|job| job.queue() == "system");
}

#[laravel::test]
async fn only_an_owner_replaces_private_settings_through_the_job(app: Application) {
    let owner_role = Role::factory().bypass().create().await.unwrap();
    let editor_role = role("editor", &["pages.view"]).await;
    let owner = User::factory()
        .state(move |user, _| user.role_id(Some(owner_role.id)))
        .create()
        .await
        .unwrap();
    let editor = User::factory()
        .state(move |user, _| user.role_id(Some(editor_role.id)))
        .create()
        .await
        .unwrap();

    let member = User::factory().create().await.unwrap();

    for (user, expected) in [
        (editor.id, "smtp.keep.test"),
        (member.id, "smtp.keep.test"),
        (owner.id, "smtp.bundle.test"),
    ] {
        settings::set([("mail_host".to_owned(), json!("smtp.keep.test"))])
            .await
            .unwrap();
        let bundle = make_bundle(
            json!({ "settings": [setting_row(1, "mail_host", json!("smtp.bundle.test"))] }),
            &[],
            json!({}),
        )
        .await;
        transfers::mark_pending("made.zip").await.unwrap();

        app.job(RunSiteImport {
            path: bundle.display().to_string(),
            owner_id: Some(user),
            delete_bundle: false,
        })
        .await
        .assert_succeeded();

        assert_eq!(setting("mail_host").await, Some(json!(expected)));
    }
}

#[laravel::test]
async fn transfer_state_goes_stale_when_a_worker_never_picks_it_up(app: Application) {
    assert_eq!(transfers::state().await.status, "idle");
    assert!(!transfers::importing().await);

    transfers::mark_pending("bundle.zip").await.unwrap();
    assert!(transfers::importing().await);

    app.travel(11.minutes());
    assert_eq!(transfers::state().await.status, "stalled");

    transfers::mark_running("bundle.zip", "Replacing site content")
        .await
        .unwrap();
    app.travel(29.minutes());
    assert_eq!(transfers::state().await.status, "running");
    app.travel(2.minutes());
    assert_eq!(transfers::state().await.status, "stalled");

    transfers::mark_failed("bundle.zip", &"x".repeat(2500)).await.unwrap();
    let state = transfers::state().await;
    assert_eq!(state.status, "failed");
    assert_eq!(state.output.unwrap().len(), 2000);
    assert_eq!(state.bundle.as_deref(), Some("bundle.zip"));

    transfers::clear_state().await.unwrap();
    assert_eq!(transfers::state().await.status, "idle");
}

#[laravel::test]
async fn the_import_command_dry_runs_and_refuses_a_missing_bundle(app: Application) {
    let bundle = make_bundle(json!({ "pages": [page_row(500, None)] }), &[], json!({})).await;

    app.command("wireup:import /nowhere/bundle.zip")
        .await
        .assert_exit_code(1);
    app.command(&format!("wireup:import {} --dry-run", bundle.display()))
        .await
        .assert_successful();

    assert!(Page::find(500).await.unwrap().is_none());

    app.command(&format!("wireup:import {} --force", bundle.display()))
        .await
        .assert_successful();

    assert!(Page::find(500).await.unwrap().is_some());
}

#[laravel::test]
async fn the_import_command_can_skip_the_migration_check(app: Application) {
    let newer = make_bundle(
        json!({ "pages": [page_row(500, None)] }),
        &[],
        json!({ "migrations": 9999 }),
    )
    .await;
    let other_format = make_bundle(json!({}), &[], json!({ "migrations": 9999, "format": 2 })).await;

    app.command(&format!("wireup:import {} --force", newer.display()))
        .await
        .assert_exit_code(1);
    assert!(Page::find(500).await.unwrap().is_none());

    app.command(&format!(
        "wireup:import {} --force --skip-version-check",
        other_format.display()
    ))
    .await
    .assert_exit_code(1);

    app.command(&format!(
        "wireup:import {} --force --skip-version-check",
        newer.display()
    ))
    .await
    .assert_successful();
    assert!(Page::find(500).await.unwrap().is_some());
}

#[laravel::test]
async fn the_export_command_writes_to_the_given_path(app: Application) {
    storage::fake("public").unwrap();
    let path = scratch_dir().join("explicit.zip");

    app.command(&format!("wireup:export --path={}", path.display()))
        .await
        .assert_successful();

    assert!(path.exists());
}

struct BTreeMapTexts;

impl BTreeMapTexts {
    fn title(title: &str) -> std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> {
        std::collections::BTreeMap::from([(
            "title".to_owned(),
            std::collections::BTreeMap::from([("en".to_owned(), title.to_owned())]),
        )])
    }
}

#[laravel::test]
async fn the_bundle_is_named_after_the_site_title_or_falls_back_to_site(_app: Application) {
    for (title, expected) in [
        ("Acme & Co", "acme-co-2026-09-01-200659.zip"),
        ("日本語", "site-2026-09-01-200659.zip"),
        ("!!!", "site-2026-09-01-200659.zip"),
    ] {
        settings::set([("title".to_owned(), json!({ "en": title }))])
            .await
            .unwrap();

        assert_eq!(
            site_exporter::bundle_name(Some("2026-09-01-200659")).await.unwrap(),
            expected
        );
    }
}

#[laravel::test]
async fn bundles_from_other_formats_name_the_format_they_use(_app: Application) {
    for (format, given) in [
        (json!("2"), "2"),
        (json!(true), "1"),
        (json!(false), ""),
        (Value::Null, "?"),
    ] {
        assert_eq!(
            site_bundle::incompatibilities(&json!({ "format": format }))
                .await
                .unwrap(),
            vec![format!("This bundle uses format {given}; this install reads format 1.")]
        );
    }
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn table_values_round_trip_through_every_column_kind(_app: Application) {
    laravel::db::query!(
        "CREATE TABLE bundle_kinds (id integer primary key, flag boolean, payload json, day date, price double, label text, seen_at datetime)"
    )
    .statement()
    .await
    .unwrap();
    let columns = site_bundle::TableColumns::of("bundle_kinds").await.unwrap();
    let rows = [
        json!({ "id": true, "flag": "false", "payload": "{\"a\":1}", "day": "2026-12-01 09:00:00", "price": "12.5", "label": true, "seen_at": "2026-01-01 10:00:00" }),
        json!({ "id": " 2 ", "flag": 2, "payload": "not json", "day": 5, "price": false, "label": 7, "seen_at": 5 }),
        json!({ "id": 3.0, "flag": null, "payload": { "b": [1] }, "day": null, "price": 3, "label": null, "seen_at": "2026-01-02T08:30:00" }),
        json!({ "id": null, "flag": "", "payload": null, "price": null, "label": false }),
    ];
    for row in &rows {
        laravel::db::table("bundle_kinds")
            .insert(columns.values(row.as_object().unwrap()))
            .await
            .unwrap();
    }

    let read = site_bundle::read_table("bundle_kinds").await.unwrap();

    assert_eq!(
        Value::Array(read.into_iter().map(Value::Object).collect()),
        json!([
            { "id": 1, "flag": false, "payload": "{\"a\":1}", "day": "2026-12-01", "price": 12.5, "label": "1", "seen_at": "2026-01-01 10:00:00" },
            { "id": 2, "flag": true, "payload": "\"not json\"", "day": null, "price": 0.0, "label": "7", "seen_at": null },
            { "id": 3, "flag": null, "payload": "{\"b\":[1]}", "day": null, "price": 3.0, "label": null, "seen_at": "2026-01-02 08:30:00" },
            { "id": 4, "flag": false, "payload": null, "day": null, "price": null, "label": "0", "seen_at": null },
        ])
    );

    laravel::db::table("bundle_kinds")
        .insert(columns.values(json!({ "id": 5, "seen_at": "yesterday" }).as_object().unwrap()))
        .await
        .unwrap();
    let kept = laravel::db::query!("SELECT seen_at FROM bundle_kinds WHERE id = 5")
        .select()
        .await
        .unwrap();
    assert_eq!(
        kept[0].try_get::<Option<String>>("seen_at").unwrap().as_deref(),
        Some("yesterday")
    );
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn private_flags_stored_as_numbers_or_text_pick_the_private_disk(_app: Application) {
    storage::fake("public").unwrap();
    let private = storage::fake("local").unwrap();
    private.put("media/contract.pdf", "signed").await.unwrap();
    let path = scratch_dir().join("bundle.zip");

    for (column, flag) in [
        ("integer", "1"),
        ("text", "'yes'"),
        ("integer", "0"),
        ("integer", "NULL"),
    ] {
        laravel::db::query!("DROP TABLE media").statement().await.unwrap();
        db::default_connection()
            .unwrap()
            .query(db::AssertSqlSafe(format!(
                "CREATE TABLE media (id integer primary key, source text, is_private {column})"
            )))
            .statement()
            .await
            .unwrap();
        db::default_connection()
            .unwrap()
            .query(db::AssertSqlSafe(format!(
                "INSERT INTO media (id, source, is_private) VALUES (1, 'media/contract.pdf', {flag})"
            )))
            .statement()
            .await
            .unwrap();

        let manifest = site_exporter::export(&path, false).await.unwrap();

        assert_eq!(
            manifest["media"]["count"],
            json!(u8::from(!matches!(flag, "0" | "NULL"))),
            "{column} {flag}"
        );
    }
}

#[laravel::test]
async fn exports_with_credentials_keep_empty_secrets_and_lists(_app: Application) {
    storage::fake("public").unwrap();
    settings::set([(
        "gallery".to_owned(),
        json!([{ "source": "media/a.jpg", "preview": "x?signature=1" }, ["nested"]]),
    )])
    .await
    .unwrap();
    db::table("settings")
        .insert(db::values! { key: "pexels_api_key", value: None::<String> })
        .await
        .unwrap();
    let path = scratch_dir().join("bundle.zip");

    site_exporter::export(&path, true).await.unwrap();

    let site = site_entry(&path);
    let secret = rows(&site, "settings")
        .iter()
        .find(|row| row["key"] == "pexels_api_key")
        .unwrap();
    assert_eq!(secret["value"], Value::Null);
    let gallery = rows(&site, "settings")
        .iter()
        .find(|row| row["key"] == "gallery")
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(gallery["value"].as_str().unwrap()).unwrap(),
        json!([{ "source": "media/a.jpg" }, ["nested"]])
    );
}

#[laravel::test]
async fn a_bundle_path_without_a_folder_cannot_be_written(_app: Application) {
    storage::fake("public").unwrap();

    let error = site_exporter::export(Path::new(""), false).await.unwrap_err();

    assert_eq!(error.to_string(), "Unable to write the bundle to .");
}

#[laravel::test]
async fn rows_in_other_shapes_still_import(_app: Application) {
    settings::set([("mail_host".to_owned(), json!("smtp.keep.test"))])
        .await
        .unwrap();
    let mut news = record_type_row(json!({
        "venue": { "key": "venue", "type": "text", "label": 7 },
        "open": { "key": "open", "type": "checkbox", "label": true },
    }));
    news["id"] = json!(2);
    news["key"] = json!("news");
    news["slug_prefix"] = json!("news");
    news["has_index_page"] = json!(1);
    let bundle = make_bundle(
        json!({
            "record_types": [record_type_row(json!([{ "key": "venue", "type": "text", "label": "Venue" }, "loose"])), news],
            "pages": [page_row(500, None)],
            "blocks": [{
                "id": 1, "blockable_type": "page", "blockable_id": 500, "type": "rich-text", "position": 0,
                "content": "5", "created_at": STAMP, "updated_at": STAMP,
            }],
            "settings": [
                { "id": "5", "key": "currency", "value": "\"EUR\"", "created_at": STAMP, "updated_at": STAMP },
                { "id": true, "key": "site_name", "value": "{\"en\":\"Bundle\"}", "created_at": STAMP, "updated_at": STAMP },
            ],
        }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, true).await.unwrap();

    assert_eq!(
        RecordType::find(1).await.unwrap().unwrap().fields,
        Some(json!([{ "key": "venue", "type": "text", "label": { "en": "Venue" } }, "loose"]))
    );
    assert_eq!(
        RecordType::find(2).await.unwrap().unwrap().fields,
        Some(json!({
            "venue": { "key": "venue", "type": "text", "label": { "en": "7" } },
            "open": { "key": "open", "type": "checkbox", "label": { "en": "1" } },
        }))
    );
    assert_eq!(
        app::models::Block::find(1).await.unwrap().unwrap().content,
        Some(json!({}))
    );
    assert_eq!(setting("currency").await, Some(json!("EUR")));
    assert_eq!(setting("mail_host").await, Some(json!("smtp.keep.test")));
    let kept = Setting::query()
        .filter(Setting::key.eq("mail_host"))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert!(kept.id > 5);
}

fn default_export_app() -> Application {
    app::testing::configure()
        .with_env(
            "WIREUP_TRANSFER_PATH",
            format!(
                "storage/framework/testing/transfers/default-{}",
                laravel::str::random(12)
            ),
        )
        .create()
}

#[laravel::test(app = default_export_app)]
async fn the_export_command_names_the_bundle_and_lists_missing_media(app: Application) {
    let public = storage::fake("public").unwrap();
    public.put("media/large.jpg", vec![0_u8; 1_572_864]).await.unwrap();
    for source in ["media/large.jpg", "media/gone.jpg", ""] {
        create!(Media::factory() { source: source }).await.unwrap();
    }
    let root = app::http::handlers::export_import::transfer_root();

    app.command("wireup:export")
        .await
        .assert_successful()
        .assert_output_contains("media files    1 (1.5 MB)")
        .assert_error_output_contains("2 media file(s) are recorded but missing on disk:")
        .assert_output_contains("  • media/gone.jpg")
        .assert_output_contains("  • (blank source)");

    let bundles = std::fs::read_dir(&root).unwrap().count();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(bundles, 1);
}

#[laravel::test]
async fn the_export_command_sizes_small_media_in_kilobytes(app: Application) {
    let public = storage::fake("public").unwrap();
    public.put("media/small.jpg", vec![0_u8; 2048]).await.unwrap();
    create!(Media::factory() { source: "media/small.jpg" }).await.unwrap();
    let path = scratch_dir().join("small.zip");

    app.command(&format!("wireup:export --path={}", path.display()))
        .await
        .assert_successful()
        .assert_output_contains("media files    1 (2 KB)")
        .assert_error_output_missing("missing on disk");
}

#[laravel::test]
async fn the_import_command_can_be_declined_and_defaults_to_the_first_user(app: Application) {
    let bundle = make_bundle(json!({ "pages": [page_row(500, Some(77))] }), &[], json!({})).await;
    let first = create!(User::factory() {}).await.unwrap();

    app.command(&format!("wireup:import {}", bundle.display()))
        .expects_confirmation(
            "This replaces every page, record, media item and setting on this site. Continue?",
            false,
        )
        .await
        .assert_successful()
        .assert_error_output_contains("Import cancelled.");
    assert!(Page::find(500).await.unwrap().is_none());

    app.command(&format!("wireup:import {}", bundle.display()))
        .expects_confirmation(
            "This replaces every page, record, media item and setting on this site. Continue?",
            true,
        )
        .await
        .assert_successful();
    assert_eq!(Page::find(500).await.unwrap().unwrap().created_by, Some(first.id));

    let chosen = create!(User::factory() {}).await.unwrap();
    app.command(&format!(
        "wireup:import {} --force --owner={}",
        bundle.display(),
        chosen.id
    ))
    .await
    .assert_successful();
    assert_eq!(Page::find(500).await.unwrap().unwrap().created_by, Some(chosen.id));
}

#[test]
fn a_plain_bundle_never_carries_accounts_and_no_bundle_carries_per_install_tables() {
    for table in ["users", "roles", "submissions", "revisions", "passkeys"] {
        assert!(!site_bundle::tables(false).contains(&table), "{table}");
    }

    for table in [
        "sessions",
        "migrations",
        "password_reset_tokens",
        "personal_access_tokens",
        "jobs",
        "failed_jobs",
        "cache",
        "error_logs",
        "webhook_deliveries",
    ] {
        assert!(!site_bundle::tables(true).contains(&table), "{table}");
    }
}

#[laravel::test]
async fn a_bundle_from_an_older_install_is_accepted(_: Application) {
    let applied = site_bundle::applied_migrations().await.unwrap();
    let older = json!({ "format": 1, "app": site_bundle::APP, "migrations": applied - 1 });

    assert!(site_bundle::incompatibilities(&older).await.unwrap().is_empty());
}

#[laravel::test]
async fn bundles_in_another_format_are_refused_and_a_missing_migration_count_is_fine(_: Application) {
    for format in [json!(0), Value::Null, json!("1")] {
        let mut manifest = json!({ "app": site_bundle::APP, "migrations": 1 });
        if !format.is_null() {
            manifest["format"] = format.clone();
        }
        let problems = site_bundle::incompatibilities(&manifest).await.unwrap();
        assert_eq!(problems.len(), 1, "{format}");
        assert!(problems[0].contains("format"), "{format}: {}", problems[0]);
    }

    let unnumbered = json!({ "format": 1, "app": site_bundle::APP });
    assert!(site_bundle::incompatibilities(&unnumbered).await.unwrap().is_empty());
}

#[test]
fn bundle_tables_put_parents_before_the_rows_that_point_at_them() {
    let tables = site_bundle::tables(true);
    let at = |table: &str| {
        tables
            .iter()
            .position(|name| *name == table)
            .unwrap_or_else(|| panic!("{table}"))
    };

    for (parent, child) in [
        ("record_types", "records"),
        ("media", "mediables"),
        ("locales", "slugs"),
        ("locales", "translations"),
        ("locales", "mediables"),
        ("categories", "categorizables"),
        ("pages", "blocks"),
        ("roles", "users"),
        ("users", "pages"),
        ("users", "passkeys"),
        ("pages", "submissions"),
        ("blocks", "submissions"),
        ("orders", "order_items"),
        ("orders", "bookings"),
        ("bookings", "booking_claims"),
        ("subscriptions", "subscription_items"),
    ] {
        assert!(at(parent) < at(child), "{parent} before {child}");
    }
}

#[laravel::test]
async fn a_corrupt_transfer_state_reads_as_idle_and_a_failure_keeps_its_end(_: Application) {
    laravel::cache::put(
        transfers::CACHE_KEY,
        json!("nonsense"),
        laravel::time::ToSpan::minutes(5),
    )
    .await
    .unwrap();
    assert_eq!(transfers::state().await.status, "idle");

    transfers::mark_failed("bundle.zip", &format!("{}THE-END", "a".repeat(2500)))
        .await
        .unwrap();
    let output = transfers::state().await.output.unwrap();
    assert_eq!(output.chars().count(), 2000);
    assert!(output.ends_with("THE-END"));
}

#[laravel::test]
async fn only_one_site_import_is_queued_at_a_time(_: Application) {
    let queue = queue::fake();
    let import = || RunSiteImport {
        path: "/tmp/bundle.zip".to_owned(),
        owner_id: None,
        delete_bundle: false,
    };

    queue::dispatch(import()).await.unwrap();
    queue::dispatch(import()).await.unwrap();

    queue.assert_pushed_times::<RunSiteImport>(1);
}

#[laravel::test]
async fn the_export_command_says_whether_secrets_are_included(app: Application) {
    let _public = storage::fake("public").unwrap();
    let folder = scratch_dir();

    app.command(&format!("wireup:export --path={}", folder.join("plain.zip").display()))
        .await
        .assert_successful()
        .assert_output_contains("Secrets        excluded");
    app.command(&format!(
        "wireup:export --path={} --with-secrets",
        folder.join("full.zip").display()
    ))
    .await
    .assert_successful()
    .assert_output_contains("Secrets        included");

    std::fs::remove_dir_all(folder).unwrap();
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

    bytes
        .chunks(3)
        .flat_map(|chunk| {
            let triple = chunk
                .iter()
                .enumerate()
                .fold(0u32, |acc, (index, byte)| acc | (u32::from(*byte) << (16 - 8 * index)));

            (0..=chunk.len()).map(move |position| char::from(ALPHABET[((triple >> (18 - 6 * position)) & 63) as usize]))
        })
        .collect()
}

fn php_passkey_row(user_id: i64) -> Value {
    let public_key = [
        vec![0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21, 0x58, 0x20],
        vec![1; 32],
        vec![0x22, 0x58, 0x20],
        vec![2; 32],
    ]
    .concat();
    let record = json!({
        "publicKeyCredentialId": base64url(&[4; 16]),
        "type": "public-key",
        "transports": [],
        "attestationType": "none",
        "trustPath": [],
        "aaguid": "00000000-0000-0000-0000-000000000000",
        "credentialPublicKey": base64url(&public_key),
        "userHandle": base64url(&[9; 32]),
        "counter": 3,
        "uvInitialized": true,
    });

    json!({
        "id": 1, "user_id": user_id, "name": "Phone", "credential_id": base64url(&[4; 16]),
        "credential": record.to_string(), "last_used_at": null, "created_at": STAMP, "updated_at": STAMP,
    })
}

async fn table(name: &str) -> Vec<Value> {
    site_bundle::read_table(name)
        .await
        .unwrap()
        .into_iter()
        .map(Value::Object)
        .collect()
}

#[laravel::test]
async fn a_bundle_with_accounts_replaces_them_with_their_secrets_and_history(_app: Application) {
    let developer = Role::preset("developer").await.unwrap();
    let moved = create!(User::factory().role(&developer) {}).await.unwrap();
    Submission::factory().create().await.unwrap();
    Webhook::factory().create().await.unwrap();
    let mut users = table("users").await;
    users[0]["two_factor_secret"] = json!("JBSWY3DPEHPK3PXP");
    users[0]["two_factor_recovery_codes"] = json!("[\"code-one\"]");
    users[0]["remember_token"] = json!("remembered");
    let mut webhooks = table("webhooks").await;
    webhooks[0]["secret"] = json!("webhook-signing-secret");
    let bundle = make_bundle(
        json!({
            "roles": table("roles").await,
            "users": users,
            "pages": [page_row(500, Some(moved.id))],
            "submissions": table("submissions").await,
            "webhooks": webhooks,
            "passkeys": [php_passkey_row(moved.id)],
        }),
        &[],
        json!({}),
    )
    .await;
    let stranger = User::factory().create().await.unwrap();
    db::table("sessions")
        .insert(db::values! { id: "stranger", user_id: stranger.id, payload: "", last_activity: laravel::now() })
        .await
        .unwrap();
    db::table("password_reset_tokens")
        .insert(db::values! { email: stranger.email.clone(), token: "reset" })
        .await
        .unwrap();

    let report = site_importer::import(&bundle, Some(stranger.id), false).await.unwrap();
    let user = User::find(moved.id).await.unwrap().unwrap();
    let passkey = Passkey::query().first().await.unwrap().unwrap();

    assert!(report.imported && report.accounts, "{:?}", report.problems);
    assert_eq!(report.table("passkeys"), 1);
    assert!(User::find(stranger.id).await.unwrap().is_none());
    assert_eq!(user.role_id, Some(developer.id));
    assert_eq!(
        laravel::crypt::decrypt_string(user.two_factor_secret.as_deref().unwrap()).unwrap(),
        "JBSWY3DPEHPK3PXP"
    );
    assert_eq!(app::services::two_factor::recovery_codes(&user).unwrap(), ["code-one"]);
    assert!(user.remember_token.is_none());
    assert_eq!(Page::find(500).await.unwrap().unwrap().created_by, Some(moved.id));
    assert_eq!(Submission::query().count().await.unwrap(), 1);
    assert_eq!(
        Webhook::query().first().await.unwrap().unwrap().plain_secret(),
        "webhook-signing-secret"
    );
    assert_eq!(passkey.credential_id.len(), 64);
    assert_eq!(
        php_passkeys::user_handle(&passkey.credential),
        Some("09".repeat(32).as_str())
    );
    assert_eq!(db::table("sessions").count().await.unwrap(), 0);
    assert_eq!(db::table("password_reset_tokens").count().await.unwrap(), 0);

    let full = scratch_dir().join("full.zip");
    let plain = scratch_dir().join("plain.zip");
    site_exporter::export(&full, true).await.unwrap();
    site_exporter::export(&plain, false).await.unwrap();
    let site = site_entry(&full);

    assert_eq!(rows(&site, "users")[0]["two_factor_secret"], json!("JBSWY3DPEHPK3PXP"));
    assert_eq!(rows(&site, "users")[0]["remember_token"], Value::Null);
    assert_eq!(rows(&site, "webhooks")[0]["secret"], json!("webhook-signing-secret"));
    assert_eq!(
        rows(&site, "passkeys")[0]["credential_id"],
        json!(passkey.credential_id)
    );
    assert!(!site_entry(&plain).contains_key("users"));
}

#[laravel::test]
async fn an_export_leaves_out_secrets_it_cannot_decrypt(_app: Application) {
    User::factory().create().await.unwrap();
    Webhook::factory().create().await.unwrap();
    db::table("users")
        .update(db::values! { two_factor_secret: "not-encrypted" })
        .await
        .unwrap();
    db::table("webhooks")
        .update(db::values! { secret: "not-encrypted" })
        .await
        .unwrap();
    let path = scratch_dir().join("full.zip");

    site_exporter::export(&path, true).await.unwrap();
    let site = site_entry(&path);

    assert_eq!(rows(&site, "users")[0]["two_factor_secret"], Value::Null);
    assert_eq!(rows(&site, "webhooks")[0]["secret"], Value::Null);
}

#[laravel::test]
async fn accounts_and_the_inbox_stay_when_the_importer_may_not_change_secrets(_app: Application) {
    let staff = User::factory().create().await.unwrap();
    Submission::factory().create().await.unwrap();
    let mut users = table("users").await;
    users[0]["id"] = json!(700);
    users[0]["email"] = json!("moved@example.com");
    let bundle = make_bundle(json!({ "users": users }), &[], json!({})).await;

    let inspection = site_importer::inspect(&bundle, true).await.unwrap();
    let report = site_importer::import(&bundle, Some(staff.id), true).await.unwrap();

    assert!(!inspection.accounts && !report.accounts);
    assert!(inspection.tables.iter().all(|(table, _)| table != "users"));
    assert!(User::find(staff.id).await.unwrap().is_some());
    assert!(User::find(700).await.unwrap().is_none());
    assert_eq!(Submission::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn an_imported_webhook_without_a_secret_gets_a_new_one(_app: Application) {
    User::factory().create().await.unwrap();
    Webhook::factory().create().await.unwrap();
    let mut webhooks = table("webhooks").await;
    webhooks[0]["secret"] = Value::Null;
    let bundle = make_bundle(
        json!({ "users": table("users").await, "webhooks": webhooks }),
        &[],
        json!({}),
    )
    .await;

    site_importer::import(&bundle, None, false).await.unwrap();

    assert!(
        Webhook::query()
            .first()
            .await
            .unwrap()
            .unwrap()
            .plain_secret()
            .starts_with("whsec_")
    );
}

#[laravel::test]
async fn the_import_job_credits_no_one_when_it_replaced_the_accounts(app: Application) {
    let owner_role = Role::factory().bypass().create().await.unwrap();
    let owner = User::factory()
        .state(move |user, _| user.role_id(Some(owner_role.id)))
        .create()
        .await
        .unwrap();
    let bundle = scratch_dir().join("accounts.zip");
    site_exporter::export(&bundle, true).await.unwrap();
    transfers::mark_pending("accounts.zip").await.unwrap();

    app.job(RunSiteImport {
        path: bundle.display().to_string(),
        owner_id: Some(owner.id),
        delete_bundle: false,
    })
    .await
    .assert_succeeded();

    let imported = Activity::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .find(|activity| activity.event == "system.site_imported")
        .unwrap();

    assert_eq!(imported.user_id, None);
}

#[laravel::test]
async fn the_import_command_warns_that_accounts_are_replaced(app: Application) {
    User::factory().create().await.unwrap();
    let bundle = scratch_dir().join("accounts.zip");
    site_exporter::export(&bundle, true).await.unwrap();

    app.command(&format!("wireup:import {}", bundle.display()))
        .expects_confirmation(
            "This replaces every page, record, media item, setting and account on this site, and signs everyone out. Continue?",
            false,
        )
        .await
        .assert_successful();
}
