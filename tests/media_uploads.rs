use app::models::{Activity, Media, Role, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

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

    let (media, json) =
        uploaded(upload(&app, &editor, Attachment::fake_image("Team Photo.png", 40, 30), &[]).await).await;

    assert_eq!(media.r#type, "image");
    assert_eq!(media.mime_type.as_deref(), Some("image/png"));
    assert_eq!((media.width, media.height), (Some(40), Some(30)));
    assert_eq!(media.filename.as_deref(), Some("Team Photo.png"));
    assert_eq!(media.alt_text.as_deref(), Some("Team Photo"));
    assert!(
        media.source.starts_with("media/") && media.source.ends_with("_team-photo.png"),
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
