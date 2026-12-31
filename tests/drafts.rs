use std::collections::BTreeMap;

use app::models::behaviours::{REVISIONS_KEPT, RevisionSource};
use app::models::{
    Activity, Category, ContentStatus, HasCategories, HasRevisions, HasSlugs, HasTranslations, Locale, Media, Page,
    Record, RecordType, Redirect, Revision, Role, User,
};
use app::services::content_editor;
use app::services::{content_actions, content_drafts, media_usage, previews};
use laravel::db::Json;
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

pub async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

pub fn titles(title: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )])
}

pub async fn page(title: &str, status: ContentStatus) -> Page {
    let page = Page::factory()
        .state(move |page, _| {
            page.status(status)
                .published_at((status == ContentStatus::Published).then(|| laravel::now() - 1.hours()))
                .metadata(Some(json!({ "published_locales": ["en"] })))
        })
        .create()
        .await
        .unwrap();
    page.store_translations(&titles(title)).await.unwrap();
    page.set_slugs().await.unwrap();

    page
}

pub async fn live(title: &str) -> Page {
    page(title, ContentStatus::Published).await
}

pub async fn product_type(admin_only: bool) -> RecordType {
    RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .key("products".to_owned())
                .slug_prefix("products".to_owned())
                .name("Products".to_owned())
                .admin_only(admin_only)
                .sellable(true)
                .has_detail_page(true)
                .fields(Some(json!([
                    { "key": "material", "type": "text", "required": true, "label": { "en": "Material" }, "placement": "main" },
                    { "key": "photo", "type": "photo", "required": true, "label": { "en": "Photo" }, "placement": "main" },
                ])))
        })
        .create()
        .await
        .unwrap()
}

pub async fn product(record_type: &RecordType, title: &str) -> Record {
    let record = Record::factory()
        .for_(Record::record_type, record_type)
        .state(|record, _| {
            record
                .status(ContentStatus::Published)
                .published_at(laravel::now() - 1.hours())
                .stock(Some(5))
                .metadata(Some(json!({ "published_locales": ["en"] })))
                .data(Some(json!({ "material": "Oak" })))
        })
        .create()
        .await
        .unwrap();
    record.store_translations(&titles(title)).await.unwrap();
    record.set_slugs().await.unwrap();

    record
}

pub async fn image(name: &str) -> Media {
    let name = name.to_owned();

    Media::factory()
        .state(move |media, _| {
            media
                .r#type("image".to_owned())
                .source(format!("media/{name}"))
                .filename(name.clone())
        })
        .create()
        .await
        .unwrap()
}

pub async fn form<C: HasRevisions>(content: &C, changes: Value) -> Value {
    let mut form = json!({
        "version": content_editor::version(content).await.unwrap(),
        "title": { "en": content.translation("title").await.unwrap() },
        "description": { "en": "" },
        "slugs": { "en": content.slug().await.unwrap() },
        "status": "published",
        "published_locales": ["en"],
        "categories": [],
        "layout": {
            "hideHeader": false,
            "hideFooter": false,
            "backgroundColor": null,
            "backgroundFixed": false,
            "customCss": "",
            "structuredData": "",
            "sidebar": { "menus": [] },
        },
        "blocks": [],
    });
    for (key, value) in changes.as_object().unwrap() {
        form[key] = value.clone();
    }

    form
}

pub fn text_block(body: &str) -> Value {
    json!([{ "id": null, "type": "rich-text", "content": { "body": { "en": format!("<p>{body}</p>") } } }])
}

pub async fn put(app: &Application, editor: &User, url: &str, form: Value) -> TestResponse {
    app.put(url).json(form).from("/admin/pages").acting_as(editor).await
}

async fn save_draft(app: &Application, editor: &User, page: &Page, changes: Value) {
    let form = form(page, changes).await;
    put(app, editor, &format!("/admin/pages/{}/draft", page.id), form)
        .await
        .assert_redirect_to(format!("/admin/pages/{}/edit", page.id))
        .assert_valid(&[]);
}

fn toast(response: &TestResponse) -> String {
    response.session("toast").unwrap()["text"].as_str().unwrap().to_owned()
}

pub async fn events() -> Vec<String> {
    Activity::query()
        .order_by(Activity::id)
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect()
}

fn path_of(url: &str) -> &str {
    url.strip_prefix("http://localhost").unwrap_or(url)
}

#[laravel::test]
async fn a_draft_waits_beside_the_live_page_until_it_is_published(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let changes = json!({
        "title": { "en": "About us" },
        "slugs": { "en": "about-us" },
        "blocks": text_block("New words"),
        "noindex": true,
    });

    save_draft(&app, &editor, &page, changes.clone()).await;

    app.get("/about").await.assert_ok().assert_dont_see("New words");
    app.get("/about-us").await.assert_not_found();
    let stored = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(stored.updated_at, page.updated_at);
    assert_eq!(stored.metadata, page.metadata);
    assert!(page.revision_rows().await.unwrap().is_empty());
    assert_eq!(events().await, vec!["page.draft_saved"]);

    let response = app
        .get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await;
    response
        .assert_inertia()
        .equals("can_draft", true)
        .equals("draft.author", editor.name.clone())
        .equals("draft.live_changed", false)
        .equals("form.title.en", "About us")
        .equals("form.slugs.en", "about-us")
        .equals("form.noindex", true)
        .equals("form.status", "published")
        .equals("blocks.0.content.body.en", "<p>New words</p>");

    let form = form(&page, changes).await;
    put(&app, &editor, &format!("/admin/pages/{}", page.id), form)
        .await
        .assert_valid(&[]);

    app.get("/about-us").await.assert_ok().assert_see("New words");
    assert!(page.draft_row().await.unwrap().is_none());
    assert_eq!(Redirect::query().count().await.unwrap(), 1);
    assert_eq!(page.revision_rows().await.unwrap().len(), 2);
}

#[laravel::test]
async fn a_draft_stores_what_publishing_the_same_form_would(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let cover = image("cover.jpg").await;
    let news = Category::factory().create().await.unwrap();
    let changes = json!({
        "description": { "en": "Who we are" },
        "blocks": text_block("Safe<script>alert(1)</script>"),
        "categories": [news.id],
        "members_only": true,
        "media": { "og_image": { "en": [{ "id": cover.id, "metadata": { "alt": "Cover" } }] } },
    });
    save_draft(&app, &editor, &page, changes.clone()).await;
    let mut draft = page.draft_row().await.unwrap().unwrap().content;

    let form = form(&page, changes).await;
    put(&app, &editor, &format!("/admin/pages/{}", page.id), form)
        .await
        .assert_valid(&[]);
    let mut published = Page::find(page.id)
        .await
        .unwrap()
        .unwrap()
        .revision_snapshot()
        .await
        .unwrap();

    for key in ["base", "new_categories", "published_locales"] {
        draft.as_object_mut().unwrap().remove(key);
    }
    draft["blocks"][0]["id"] = Value::Null;
    published["blocks"][0]["id"] = Value::Null;
    assert_eq!(draft, published);
}

#[laravel::test]
async fn unfinished_work_can_be_saved_as_a_draft_but_not_published(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    live("Contact").await;
    let empty = json!({ "title": { "en": "" }, "slugs": { "en": "" } });

    save_draft(&app, &editor, &page, empty.clone()).await;

    let publish = form(&page, empty).await;
    put(&app, &editor, &format!("/admin/pages/{}", page.id), publish)
        .await
        .assert_invalid(&["title.en", "slugs.en"]);
    let taken = form(&page, json!({ "slugs": { "en": "contact" } })).await;
    put(&app, &editor, &format!("/admin/pages/{}/draft", page.id), taken)
        .await
        .assert_invalid(&["slugs.en"]);
}

#[laravel::test]
async fn drafts_need_the_edit_ability_and_published_content(app: Application) {
    let products = product_type(true).await;
    let editor = user_with("editor").await;
    let role = Role::factory()
        .state(|role, _| role.abilities(Json(vec!["pages.view".to_owned()])))
        .create()
        .await
        .unwrap();
    let member = create!(User::factory().role(&role) {}).await.unwrap();
    let page = live("About").await;
    let hidden = self::page("Hidden", ContentStatus::Draft).await;
    let admin_only = product(&products, "Lamp").await;

    let form_of_page = form(&page, json!({ "title": { "en": "Taken over" } })).await;
    put(&app, &member, &format!("/admin/pages/{}/draft", page.id), form_of_page)
        .await
        .assert_forbidden();
    assert!(page.draft_row().await.unwrap().is_none());

    let form_of_hidden = form(&hidden, json!({ "title": { "en": "Changed" } })).await;
    put(
        &app,
        &editor,
        &format!("/admin/pages/{}/draft", hidden.id),
        form_of_hidden,
    )
    .await
    .assert_invalid(&["status"]);
    let form_of_record = form(&admin_only, json!({ "data": { "material": "Pine" } })).await;
    put(
        &app,
        &editor,
        &format!("/admin/records/products/{}/draft", admin_only.id),
        form_of_record,
    )
    .await
    .assert_invalid(&["status"]);
    assert!(content_drafts::all().await.unwrap().is_empty());
}

#[laravel::test]
async fn saving_over_someone_elses_newer_draft_is_stopped(app: Application) {
    let editor = user_with("editor").await;
    let other = user_with("editor").await;
    let page = live("About").await;
    let opened_before = form(&page, json!({ "title": { "en": "Mine" } })).await;

    save_draft(&app, &other, &page, json!({ "title": { "en": "Theirs" } })).await;

    let theirs = format!("{} saved it.", other.name);
    for url in [
        format!("/admin/pages/{}/draft", page.id),
        format!("/admin/pages/{}", page.id),
    ] {
        put(&app, &editor, &url, opened_before.clone())
            .await
            .assert_invalid_messages(&[("version", &theirs)]);
    }
    assert_eq!(
        page.draft_row().await.unwrap().unwrap().content["title"]["en"],
        "Theirs"
    );
}

#[laravel::test]
async fn the_editor_warns_when_the_live_page_changed_under_a_draft(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    save_draft(&app, &editor, &page, json!({ "title": { "en": "About us" } })).await;
    let news = Category::factory().create().await.unwrap();
    let mut changed = Page::find(page.id).await.unwrap().unwrap();
    content_actions::add_to_category(&mut changed, news.id).await.unwrap();

    save_draft(&app, &editor, &changed, json!({ "title": { "en": "About us all" } })).await;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("draft.live_changed", true)
        .equals("form.title.en", "About us all");
    assert_eq!(content_drafts::all().await.unwrap().len(), 1);
}

#[laravel::test]
async fn a_draft_without_changes_is_not_kept(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let same = json!({});
    let first = form(&page, same.clone()).await;
    put(&app, &editor, &format!("/admin/pages/{}", page.id), first)
        .await
        .assert_valid(&[]);
    let page = Page::find(page.id).await.unwrap().unwrap();
    save_draft(&app, &editor, &page, json!({ "title": { "en": "About us" } })).await;

    let reverted = form(&page, same).await;
    let response = put(&app, &editor, &format!("/admin/pages/{}/draft", page.id), reverted).await;

    assert_eq!(toast(&response), content_drafts::NO_CHANGES);
    assert!(page.draft_row().await.unwrap().is_none());
}

#[laravel::test]
async fn discarding_a_draft_brings_the_live_version_back(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    save_draft(&app, &editor, &page, json!({ "title": { "en": "About us" } })).await;

    let response = app
        .delete(format!("/admin/pages/{}/draft", page.id))
        .acting_as(&editor)
        .await;

    assert_eq!(toast(&response), content_drafts::DRAFT_DISCARDED);
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("draft", Value::Null)
        .equals("form.title.en", "About");
    assert_eq!(events().await, vec!["page.draft_saved", "page.draft_discarded"]);
}

#[laravel::test]
async fn new_categories_and_languages_in_a_draft_wait_until_it_is_published(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    let editor = user_with("owner").await;
    let page = live("About").await;

    save_draft(
        &app,
        &editor,
        &page,
        json!({ "new_categories": ["News"], "published_locales": ["en", "fr"] }),
    )
    .await;

    assert_eq!(Category::query().count().await.unwrap(), 0);
    assert!(page.category_ids().await.unwrap().is_empty());
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.categories", json!(["News"]))
        .equals("form.published_locales", json!(["en", "fr"]));
}

#[laravel::test]
async fn an_older_version_opens_instead_of_the_draft_when_asked_for(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    page.record_revision().await.unwrap();
    let revision = page.revision_rows().await.unwrap().remove(0);
    save_draft(&app, &editor, &page, json!({ "title": { "en": "About us" } })).await;

    app.get(format!("/admin/pages/{}/edit?restore={}", page.id, revision.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.title.en", "About");

    let draft = page.draft_row().await.unwrap().unwrap();
    app.get(format!("/admin/pages/{}/edit?restore={}", page.id, draft.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("restored_from", Value::Null);
}

#[laravel::test]
async fn drafts_stay_out_of_the_history_and_go_with_their_page(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    save_draft(&app, &editor, &page, json!({ "title": { "en": "About us" } })).await;

    page.record_baseline_revision().await.unwrap();
    for number in 0..=REVISIONS_KEPT {
        page.store_translations(&titles(&format!("Title {number}")))
            .await
            .unwrap();
        page.store_revision(None, RevisionSource::Editor, None).await.unwrap();
    }

    assert_eq!(page.revision_rows().await.unwrap().len() as u64, REVISIONS_KEPT);
    assert!(page.draft_row().await.unwrap().is_some());

    let copy = content_actions::duplicate_page(&page, "Copy").await.unwrap();
    assert!(copy.draft_row().await.unwrap().is_none());
    content_actions::delete(page).await.unwrap();
    assert_eq!(Revision::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn a_shared_link_shows_the_draft_until_it_is_published(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let url = previews::draft_preview_url("page", page.id, "en").await.unwrap();
    app.get(path_of(&url))
        .await
        .assert_redirect_to("http://localhost/about");

    save_draft(
        &app,
        &editor,
        &page,
        json!({ "title": { "en": "About us" }, "blocks": text_block("New words") }),
    )
    .await;

    app.get(path_of(&url))
        .await
        .assert_ok()
        .assert_header("x-robots-tag", "noindex")
        .assert_header("cache-control", "private, no-store")
        .assert_see("<title>About us")
        .assert_see("New words")
        .assert_see("These changes are not published");
    app.get(format!("/draft-preview/page/{}", page.id))
        .await
        .assert_not_found();
    let unknown = previews::draft_preview_url("setting", page.id, "en").await.unwrap();
    app.get(path_of(&unknown)).await.assert_not_found();

    app.travel(8.days());
    app.get(path_of(&url)).await.assert_not_found();
}

#[laravel::test]
async fn a_shared_link_to_an_unpublished_page_without_a_draft_shows_what_is_saved(app: Application) {
    let page = page("Hidden", ContentStatus::Draft).await;
    let url = previews::draft_preview_url("page", page.id, "en").await.unwrap();

    app.get(path_of(&url))
        .await
        .assert_ok()
        .assert_see("This page is not published");
}

#[laravel::test]
async fn a_record_draft_keeps_its_fields_and_photos_apart_from_the_live_record(app: Application) {
    let products = product_type(false).await;
    let editor = user_with("editor").await;
    let lamp = product(&products, "Lamp").await;
    let photo = image("new-lamp.jpg").await;
    let url = format!("/admin/records/products/{}", lamp.id);
    let changes = json!({
        "data": { "material": "Walnut" },
        "media": { "photo": { "en": [{ "id": photo.id }] } },
        "stock": "99",
        "loaded_stock": 5,
    });

    let opened = app
        .post(format!("{url}/preview"))
        .json(form(&lamp, changes.clone()).await)
        .acting_as(&editor)
        .await
        .json();
    app.get(opened["url"].as_str().unwrap())
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_see("Walnut")
        .assert_see("new-lamp.jpg");

    let draft = form(&lamp, changes.clone()).await;
    put(&app, &editor, &format!("{url}/draft"), draft)
        .await
        .assert_redirect_to(format!("{url}/edit"))
        .assert_valid(&[]);

    app.get("/products/lamp")
        .await
        .assert_ok()
        .assert_dont_see("Walnut")
        .assert_dont_see("new-lamp.jpg");
    assert_eq!(Record::find(lamp.id).await.unwrap().unwrap().stock, Some(5));
    app.get(format!("{url}/edit"))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.values.material", "Walnut")
        .equals("form.media.photo.en.0.id", photo.id)
        .equals("form.stock", "5");
    let shared = previews::draft_preview_url("record", lamp.id, "en").await.unwrap();
    app.get(path_of(&shared))
        .await
        .assert_ok()
        .assert_see("Walnut")
        .assert_see("new-lamp.jpg");

    let publish = form(&lamp, changes).await;
    put(&app, &editor, &url, publish).await.assert_valid(&[]);
    app.get("/products/lamp")
        .await
        .assert_see("Walnut")
        .assert_see("new-lamp.jpg");
    assert!(lamp.draft_row().await.unwrap().is_none());
    app.get(path_of(&shared))
        .await
        .assert_redirect_to("http://localhost/products/lamp");
}

#[laravel::test]
async fn a_record_draft_can_miss_required_fields_and_be_discarded(app: Application) {
    let lamp = product(&product_type(false).await, "Lamp").await;
    let editor = user_with("editor").await;
    let url = format!("/admin/records/products/{}", lamp.id);
    let empty = json!({ "data": { "material": "" }, "media": { "photo": { "en": [] } } });

    let draft = form(&lamp, empty.clone()).await;
    put(&app, &editor, &format!("{url}/draft"), draft)
        .await
        .assert_valid(&[]);
    let publish = form(&lamp, empty).await;
    put(&app, &editor, &url, publish)
        .await
        .assert_invalid(&["data.material", "media.photo.en"]);

    app.delete(format!("{url}/draft"))
        .acting_as(&editor)
        .await
        .assert_redirect_to(format!("{url}/edit"));
    assert!(lamp.draft_row().await.unwrap().is_none());
    assert_eq!(events().await, vec!["record.draft_saved", "record.draft_discarded"]);
}

#[laravel::test]
async fn the_lists_mark_and_filter_content_with_a_draft(app: Application) {
    let products = product_type(false).await;
    let editor = user_with("editor").await;
    let page = live("About").await;
    live("Contact").await;
    let lamp = product(&products, "Lamp").await;
    product(&products, "Chair").await;
    save_draft(&app, &editor, &page, json!({ "title": { "en": "About us" } })).await;
    let draft = form(&lamp, json!({ "data": { "material": "Pine" } })).await;
    put(
        &app,
        &editor,
        &format!("/admin/records/products/{}/draft", lamp.id),
        draft,
    )
    .await
    .assert_valid(&[]);

    for (url, rows, title) in [
        ("/admin/pages", "pages", "About"),
        ("/admin/records/products", "records", "Lamp"),
    ] {
        app.get(format!("{url}?status=changes"))
            .acting_as(&editor)
            .await
            .assert_inertia()
            .has_count(&format!("{rows}.data"), 1)
            .equals(&format!("{rows}.data.0.title"), title)
            .equals(&format!("{rows}.data.0.has_draft"), true);
        app.get(format!("{url}?sort=title&direction=desc"))
            .acting_as(&editor)
            .await
            .assert_inertia()
            .has_count(&format!("{rows}.data"), 2);
    }
}

#[laravel::test]
async fn files_used_only_in_a_draft_count_as_in_use(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let cover = image("draft-cover.jpg").await;
    let inside = image("draft-inside.jpg").await;
    let unused = image("unused.jpg").await;
    save_draft(
        &app,
        &editor,
        &page,
        json!({
            "media": { "og_image": { "en": [{ "id": cover.id }] } },
            "blocks": text_block("<img src=\"/storage/media/draft-inside.jpg\">"),
        }),
    )
    .await;

    assert_eq!(media_usage::unused_ids().await.unwrap(), vec![unused.id]);
    for media in [&cover, &inside] {
        assert!(media_usage::is_in_use(media).await.unwrap());
        assert_eq!(
            media_usage::labels(media).await.unwrap(),
            vec!["Page: About — Unpublished changes"]
        );
    }
    assert!(!media_usage::is_in_use(&unused).await.unwrap());
}
