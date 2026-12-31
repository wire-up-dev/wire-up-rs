use app::models::{Category, ContentStatus, HasRevisions, HasTranslations, Page, Record, Revision, User};
use app::services::autosave::{self, CHANGES_DISCARDED};
use app::services::content_editor;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::drafts::{events, form, image, live, page, product, product_type, put, text_block, titles, user_with};

async fn keep(app: &Application, editor: &User, url: &str, form: Value) -> Value {
    let response = put(app, editor, &format!("{url}/autosave"), form).await;
    response.assert_ok();

    response.json()
}

async fn opened(app: &Application, editor: &User, url: &str) -> TestResponse {
    app.get(format!("{url}/edit")).acting_as(editor).await
}

#[laravel::test]
async fn kept_changes_come_back_only_for_the_person_who_made_them(app: Application) {
    let editor = user_with("editor").await;
    let other = user_with("editor").await;
    let page = live("About").await;
    let url = format!("/admin/pages/{}", page.id);
    let version = content_editor::version(&page).await.unwrap();
    let changes = json!({
        "title": { "en": "About us" },
        "blocks": text_block("Typed words"),
        "noindex": true,
        "status": "draft",
    });

    assert_eq!(
        keep(&app, &editor, &url, form(&page, changes).await).await,
        json!({ "kept": true, "changed": null })
    );

    app.get("/about").await.assert_ok().assert_dont_see("Typed words");
    assert_eq!(content_editor::version(&page).await.unwrap(), version);
    assert_eq!(Revision::query().count().await.unwrap(), 0);
    assert!(events().await.is_empty());
    opened(&app, &editor, &url)
        .await
        .assert_inertia()
        .equals("kept.shown", true)
        .equals("draft", Value::Null)
        .equals("form.title.en", "About us")
        .equals("form.noindex", true)
        .equals("form.status", "published")
        .equals("blocks.0.content.body.en", "<p>Typed words</p>");
    opened(&app, &other, &url)
        .await
        .assert_inertia()
        .equals("kept", Value::Null)
        .equals("form.title.en", "About");
}

#[laravel::test]
async fn values_that_could_not_be_saved_are_still_kept(app: Application) {
    let editor = user_with("editor").await;
    live("Taken").await;
    let page = page("About", ContentStatus::Draft).await;
    let url = format!("/admin/pages/{}", page.id);
    let long = "a".repeat(200);
    let changes = json!({
        "title": { "en": "" },
        "description": { "en": long },
        "slugs": { "en": "taken" },
    });

    put(&app, &editor, &url, form(&page, changes.clone()).await)
        .await
        .assert_invalid(&["description.en", "slugs.en"]);
    keep(&app, &editor, &url, form(&page, changes).await).await;

    opened(&app, &editor, &url)
        .await
        .assert_inertia()
        .equals("kept.shown", true)
        .equals("form.title.en", "")
        .equals("form.description.en", long)
        .equals("form.slugs.en", "taken");
}

#[laravel::test]
async fn saving_publishing_or_discarding_removes_the_kept_changes(app: Application) {
    let editor = user_with("editor").await;
    let other = user_with("editor").await;
    let page = live("About").await;
    let url = format!("/admin/pages/{}", page.id);

    for (method, path, title) in [
        ("PUT", format!("{url}/draft"), "Drafted"),
        ("PUT", url.clone(), "Published"),
        ("DELETE", format!("{url}/autosave"), "Dropped"),
        ("DELETE", format!("{url}/draft"), "Dropped with the draft"),
    ] {
        let changes = json!({ "title": { "en": title } });
        keep(&app, &editor, &url, form(&page, changes.clone()).await).await;
        keep(&app, &other, &url, form(&page, changes.clone()).await).await;
        assert!(autosave::find(&page, editor.id).await.unwrap().is_some(), "{title}");

        if method == "PUT" {
            let form = form(&page, changes).await;
            put(&app, &editor, &path, form).await.assert_valid(&[]);
        } else {
            app.delete(path)
                .acting_as(&editor)
                .await
                .assert_redirect_to(format!("{url}/edit"));
        }

        assert!(autosave::find(&page, editor.id).await.unwrap().is_none(), "{title}");
        assert!(autosave::find(&page, other.id).await.unwrap().is_some(), "{title}");
    }
    let response = app.delete(format!("{url}/autosave")).acting_as(&editor).await;
    assert_eq!(response.session("toast").unwrap()["text"], CHANGES_DISCARDED);
}

#[laravel::test]
async fn a_refused_save_leaves_the_kept_changes(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let url = format!("/admin/pages/{}", page.id);
    let changes = json!({ "title": { "en": "" }, "blocks": text_block("Typed words") });

    keep(&app, &editor, &url, form(&page, changes.clone()).await).await;
    put(&app, &editor, &url, form(&page, changes).await)
        .await
        .assert_invalid(&["title.en"]);

    assert!(autosave::find(&page, editor.id).await.unwrap().is_some());
}

#[laravel::test]
async fn undoing_every_change_leaves_nothing_kept(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let url = format!("/admin/pages/{}", page.id);
    let changes = json!({ "title": { "en": "About us" }, "blocks": text_block("Drafted words") });
    put(&app, &editor, &url, form(&page, json!({})).await)
        .await
        .assert_valid(&[]);
    let page = Page::find(page.id).await.unwrap().unwrap();

    keep(&app, &editor, &url, form(&page, changes.clone()).await).await;
    assert_eq!(
        keep(&app, &editor, &url, form(&page, json!({ "status": "draft" })).await).await,
        json!({ "kept": false, "changed": null })
    );
    assert!(autosave::find(&page, editor.id).await.unwrap().is_none());

    put(
        &app,
        &editor,
        &format!("{url}/draft"),
        form(&page, changes.clone()).await,
    )
    .await
    .assert_valid(&[]);
    assert_eq!(
        keep(&app, &editor, &url, form(&page, changes).await).await["kept"],
        false
    );
    assert_eq!(
        keep(&app, &editor, &url, form(&page, json!({})).await).await["kept"],
        true
    );
}

#[laravel::test]
async fn changes_kept_before_someone_else_saved_wait_to_be_opened(app: Application) {
    let editor = user_with("editor").await;
    let other = user_with("editor").await;
    let page = live("About").await;
    let url = format!("/admin/pages/{}", page.id);
    let mine = form(&page, json!({ "title": { "en": "Mine" } })).await;
    let theirs = form(&page, json!({ "title": { "en": "Theirs" } })).await;

    put(&app, &other, &url, theirs).await.assert_valid(&[]);
    assert_eq!(
        keep(&app, &other, &url, mine.clone()).await["changed"],
        "You saved it somewhere else, such as in another tab."
    );
    assert_eq!(
        keep(&app, &editor, &url, mine).await,
        json!({ "kept": true, "changed": format!("{} saved it.", other.name) })
    );

    opened(&app, &editor, &url)
        .await
        .assert_inertia()
        .equals("kept.shown", false)
        .equals("form.title.en", "Theirs");
    let page = Page::find(page.id).await.unwrap().unwrap();
    app.get(format!("{url}/edit?kept=1"))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("kept.shown", true)
        .equals("form.title.en", "Mine")
        .equals("form.version", content_editor::version(&page).await.unwrap());
    opened(&app, &editor, &url)
        .await
        .assert_inertia()
        .equals("kept.shown", true)
        .equals("form.title.en", "Mine");
}

#[laravel::test]
async fn saving_without_opening_older_kept_changes_does_not_delete_them(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let url = format!("/admin/pages/{}", page.id);
    let mine = form(&page, json!({ "title": { "en": "Mine" } })).await;
    page.store_translations(&titles("Theirs")).await.unwrap();
    keep(&app, &editor, &url, mine).await;

    let current = form(&page, json!({ "title": { "en": "Newer" } })).await;
    put(&app, &editor, &url, current).await.assert_valid(&[]);

    opened(&app, &editor, &url)
        .await
        .assert_inertia()
        .equals("kept.shown", false)
        .equals("form.title.en", "Newer");
    app.get(format!("{url}/edit?kept=1")).acting_as(&editor).await;
    let page = Page::find(page.id).await.unwrap().unwrap();
    let shown = form(&page, json!({ "title": { "en": "Mine" } })).await;
    put(&app, &editor, &url, shown).await.assert_valid(&[]);
    assert!(autosave::find(&page, editor.id).await.unwrap().is_none());
}

#[laravel::test]
async fn an_older_version_opens_instead_of_the_kept_changes_when_asked_for(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let url = format!("/admin/pages/{}", page.id);
    let first = form(&page, json!({ "title": { "en": "First" } })).await;
    put(&app, &editor, &url, first).await.assert_valid(&[]);
    let revision = page.revision_rows().await.unwrap().pop().unwrap();
    keep(
        &app,
        &editor,
        &url,
        form(&page, json!({ "title": { "en": "Typed" } })).await,
    )
    .await;

    app.get(format!("{url}/edit?restore={}", revision.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("kept", Value::Null)
        .equals("form.title.en", "About");
}

#[laravel::test]
async fn new_categories_are_kept_without_being_created(app: Application) {
    let editor = user_with("owner").await;
    let page = live("About").await;
    let url = format!("/admin/pages/{}", page.id);

    let changes = json!({ "new_categories": ["News"] });
    keep(&app, &editor, &url, form(&page, changes).await).await;

    assert_eq!(Category::query().count().await.unwrap(), 0);
    opened(&app, &editor, &url)
        .await
        .assert_inertia()
        .equals("form.categories", json!(["News"]));
}

#[laravel::test]
async fn a_records_fields_and_photos_are_kept_without_its_stock(app: Application) {
    let editor = user_with("owner").await;
    let photo = image("new-lamp.jpg").await;
    let gone = image("gone.jpg").await;
    let products = product_type(true).await;
    let lamp = product(&products, "Lamp").await;
    let url = format!("/admin/records/products/{}", lamp.id);
    let changes = |photo: i64| {
        json!({
            "data": { "material": "Walnut" },
            "media": { "photo": { "en": [{ "id": photo }] } },
            "stock": "99",
            "loaded_stock": 5,
        })
    };

    keep(&app, &editor, &url, form(&lamp, changes(photo.id)).await).await;
    opened(&app, &editor, &url)
        .await
        .assert_inertia()
        .equals("kept.shown", true)
        .equals("form.values.material", "Walnut")
        .equals("form.media.photo.en.0.id", photo.id)
        .equals("form.stock", "5");
    let stored = Record::find(lamp.id).await.unwrap().unwrap();
    assert_eq!(stored.data, lamp.data);

    keep(&app, &editor, &url, form(&lamp, changes(gone.id)).await).await;
    gone.delete().await.unwrap();
    opened(&app, &editor, &url)
        .await
        .assert_inertia()
        .equals("form.values.material", "Walnut")
        .equals("form.media.photo.en", json!([]));

    let publish = form(&lamp, changes(photo.id)).await;
    put(&app, &editor, &url, publish).await.assert_valid(&[]);
    assert!(autosave::find(&lamp, editor.id).await.unwrap().is_none());
}

#[laravel::test]
async fn unsafe_markup_is_removed_before_changes_are_kept(app: Application) {
    let editor = user_with("editor").await;
    let page = live("About").await;
    let url = format!("/admin/pages/{}", page.id);
    let changes = json!({ "blocks": text_block("Hello<script>alert(1)</script>") });

    keep(&app, &editor, &url, form(&page, changes).await).await;

    let kept = autosave::find(&page, editor.id).await.unwrap().unwrap();
    assert!(!kept.content.to_string().contains("<script"));
}

#[laravel::test]
async fn kept_changes_need_the_edit_ability(app: Application) {
    let page = live("About").await;
    let url = format!("/admin/pages/{}/autosave", page.id);
    let subscriber = create!(User::factory() {}).await.unwrap();

    put(
        &app,
        &subscriber,
        &url,
        form(&page, json!({ "title": { "en": "No" } })).await,
    )
    .await
    .assert_redirect_to("/");
    app.put(&url)
        .json(form(&page, json!({ "title": { "en": "No" } })).await)
        .await
        .assert_redirect_to("/login");
    let missing = form(&page, json!({})).await;
    let editor = user_with("editor").await;
    put(&app, &editor, "/admin/pages/9999/autosave", missing)
        .await
        .assert_not_found();
    assert!(autosave::find(&page, subscriber.id).await.unwrap().is_none());
    assert_eq!(Page::query().count().await.unwrap(), 1);
}
