use std::collections::BTreeMap;

use app::models::behaviours::{Content, HasBlocks, HasRevisions};
use app::models::{
    Activity, Category, ContentStatus, HasCategories, HasSlugs, HasTranslations, Locale, Page, Redirect, Revision,
    Role, Translation, User,
};
use app::services::content_editor::{self, CHANGED_ELSEWHERE};
use app::services::settings;
use laravel::db::Json;
use laravel::model::{MorphType, create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn titled(title: &str) -> Page {
    let page = Page::factory().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();

    page
}

async fn category(name: &str) -> Category {
    let category = Category::factory().create().await.unwrap();
    create!(Translation {
        translatable_type: MorphType::of::<Category>(),
        translatable_id: category.id,
        locale: "en",
        key: "name",
        body: name,
    })
    .await
    .unwrap();

    category
}

async fn form(page: &Page) -> Value {
    json!({
        "version": content_editor::version(page).await.unwrap(),
        "title": { "en": page.translation("title").await.unwrap() },
        "description": { "en": "" },
        "slugs": { "en": page.slug().await.unwrap() },
        "status": "draft",
        "published_at": null,
        "published_locales": ["en"],
        "noindex": false,
        "members_only": false,
        "categories": [],
        "new_categories": [],
        "layout": {
            "hideHeader": false,
            "hideFooter": false,
            "backgroundColor": null,
            "backgroundFixed": false,
            "customCss": "",
            "structuredData": "",
            "sidebar": { "menus": [] },
        },
    })
}

fn with(mut form: Value, changes: Value) -> Value {
    for (key, value) in changes.as_object().unwrap() {
        form[key] = value.clone();
    }

    form
}

fn toast(response: &TestResponse) -> (String, String) {
    let toast = response.session("toast").unwrap();

    (
        toast["text"].as_str().unwrap().to_owned(),
        toast["variant"].as_str().unwrap().to_owned(),
    )
}

fn saved(text: &str) -> (String, String) {
    (text.to_owned(), "success".to_owned())
}

async fn events() -> Vec<String> {
    Activity::query()
        .order_by(Activity::id)
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect()
}

#[laravel::test]
async fn the_editor_loads_the_page_in_the_requested_language(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    let editor = user_with("editor").await;
    let mut page = titled("About").await;
    let menu_page = titled("Pricing").await;
    update!(page {
        metadata: Some(json!({
            "published_locales": ["en", "de"],
            "noindex": true,
            "layout": { "customCss": ".a { color: red; }", "sidebar": { "menus": ["gone"] } },
        })),
    })
    .await
    .unwrap();
    let news = category("News").await;
    page.attach_categories(&[news.id]).await.unwrap();

    app.get(format!("/admin/pages/{}/edit?locale=fr", page.id))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Pages/Edit")
        .equals("locale", "fr")
        .has_count("locales", 2)
        .equals("form.title.en", "About")
        .equals("form.title.fr", "")
        .equals("form.slugs.en", "about")
        .equals("form.status", "draft")
        .equals("form.published_locales", json!(["en"]))
        .equals("form.noindex", true)
        .equals("form.categories", json!([news.id]))
        .equals("form.layout.customCss", ".a { color: red; }")
        .equals("form.layout.sidebar.menus", json!([]))
        .equals("can.developer", false)
        .equals("can.create_categories", true);

    app.get(format!("/admin/pages/{}/edit?locale=xx", menu_page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("locale", "en");
}

#[laravel::test]
async fn saving_updates_the_page_and_records_a_revision(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("About").await;
    let news = category("News").await;
    let mut published = form(&page).await;
    published = with(
        published,
        json!({
            "title": { "en": "About us" },
            "description": { "en": "Who we are." },
            "slugs": { "en": "about-us" },
            "status": "published",
            "noindex": true,
            "members_only": true,
            "categories": [news.id],
            "new_categories": ["Team"],
            "layout": {
                "hideHeader": true,
                "backgroundColor": " #fff ",
                "customCss": " .a { color: red; } ",
                "structuredData": "{\"@type\": \"Thing\"}",
                "sidebar": { "menus": ["docs", ""] },
            },
        }),
    );

    let response = app
        .put(format!("/admin/pages/{}", page.id))
        .json(published)
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&response), saved("Published."));

    let page = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(page.status, ContentStatus::Published);
    assert!(page.published_at.is_some());
    assert_eq!(page.translation("title").await.unwrap(), "About us");
    assert_eq!(page.translation("description").await.unwrap(), "Who we are.");
    assert_eq!(page.slug().await.unwrap(), "about-us");
    assert_eq!(
        page.metadata.as_ref().unwrap(),
        &json!({
            "published_locales": ["en"],
            "noindex": true,
            "members_only": true,
            "layout": {
                "hideHeader": true,
                "hideFooter": false,
                "backgroundColor": "#fff",
                "backgroundImage": null,
                "backgroundFixed": false,
                "customCss": ".a { color: red; }",
                "structuredData": "",
                "sidebar": { "menus": ["docs"] },
            },
        })
    );

    let categories = page.category_ids().await.unwrap();
    assert_eq!(categories.len(), 2);
    assert!(categories.contains(&news.id));
    assert_eq!(
        Revision::query().filter(page.revision_owner()).count().await.unwrap(),
        2
    );
    assert_eq!(events().await, vec!["category.created", "page.published"]);
}

#[laravel::test]
async fn publishing_an_unchanged_page_says_there_is_nothing_new(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("About").await;
    let publish = async |changes: Value| {
        let page = Page::find(page.id).await.unwrap().unwrap();
        let mut form = with(form(&page).await, json!({ "status": "published" }));
        form = with(form, changes);
        let response = app
            .put(format!("/admin/pages/{}", page.id))
            .json(form)
            .acting_as(&editor)
            .await;

        toast(&response)
    };
    let nothing_new = ("There are no changes to publish.".to_owned(), "warning".to_owned());
    let ends = (laravel::now().timestamp() + 48.hours()).to_string();

    assert_eq!(publish(json!({})).await, saved("Published."));
    assert_eq!(publish(json!({})).await, nothing_new);
    assert_eq!(
        publish(json!({ "unpublish_at": ends })).await,
        saved("Changes published.")
    );
    assert_eq!(publish(json!({ "unpublish_at": ends })).await, nothing_new);
    assert_eq!(events().await, vec!["page.published"]);
}

#[laravel::test]
async fn publishing_an_unchanged_page_keeps_its_modified_date(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("About").await;
    let publish = async |changes: Value| {
        app.travel(1.hour());
        let current = Page::find(page.id).await.unwrap().unwrap();
        let form = with(form(&current).await, json!({ "status": "published" }));
        app.put(format!("/admin/pages/{}", page.id))
            .json(with(form, changes))
            .acting_as(&editor)
            .await;

        Page::find(page.id).await.unwrap().unwrap().updated_at
    };

    let published = publish(json!({})).await;
    assert_eq!(publish(json!({})).await, published);

    let described = publish(json!({ "description": { "en": "Who we are" } })).await;
    assert!(described > published);

    let ends = (laravel::now().timestamp() + 48.hours()).to_string();
    let limited = publish(json!({ "description": { "en": "Who we are" }, "unpublish_at": ends })).await;
    assert!(limited > described);
}

#[laravel::test]
async fn renaming_a_live_page_redirects_its_old_address(app: Application) {
    let editor = user_with("editor").await;
    let mut page = titled("About").await;
    update!(page {
        status: ContentStatus::Published,
        published_at: Some(laravel::now().timestamp() - 1.hour()),
        metadata: Some(json!({ "published_locales": ["en"] })),
    })
    .await
    .unwrap();
    let page = Page::find(page.id).await.unwrap().unwrap();
    let renamed = with(
        form(&page).await,
        json!({ "status": "published", "slugs": { "en": "who-we-are" } }),
    );

    let response = app
        .put(format!("/admin/pages/{}", page.id))
        .json(renamed)
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&response), saved("Changes published."));

    let redirect = Redirect::query().first().await.unwrap().unwrap();
    assert_eq!(
        (redirect.from.as_str(), redirect.to.as_str()),
        ("/about", "/who-we-are")
    );
}

#[laravel::test]
async fn only_developers_change_structured_data(app: Application) {
    let developer = user_with("developer").await;
    let page = titled("About").await;
    let layout =
        |structured_data: &str| json!({ "layout": { "structuredData": structured_data, "sidebar": { "menus": [] } } });

    app.put(format!("/admin/pages/{}", page.id))
        .json(with(form(&page).await, layout("[1, 2]")))
        .acting_as(&developer)
        .await
        .assert_invalid_messages(&[(
            "layout.structuredData",
            "Enter JSON-LD: an object with an \"@type\", or a list of them.",
        )]);

    let response = app
        .put(format!("/admin/pages/{}", page.id))
        .json(with(form(&page).await, layout("{\"@type\": \"Thing\"}")))
        .acting_as(&developer)
        .await;
    assert_eq!(toast(&response), saved("Draft saved. Visitors can’t see it yet."));

    let page = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(page.resolved_layout().structured_data, "{\"@type\": \"Thing\"}");

    let editor = user_with("editor").await;
    let response = app
        .put(format!("/admin/pages/{}", page.id))
        .json(with(form(&page).await, layout("")))
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&response), saved("Draft saved. Visitors can’t see it yet."));

    let page = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(page.resolved_layout().structured_data, "{\"@type\": \"Thing\"}");
}

#[laravel::test]
async fn saving_reports_each_invalid_field(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("About").await;
    titled("Contact").await;
    let invalid = with(
        form(&page).await,
        json!({
            "title": { "en": "" },
            "description": { "en": "x".repeat(161) },
            "slugs": { "en": "contact" },
            "status": "scheduled",
            "published_at": "2001-01-01",
            "published_locales": ["en", "xx"],
            "categories": [999],
        }),
    );

    app.put(format!("/admin/pages/{}", page.id))
        .json(invalid)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[
            ("title.en", "Enter a title."),
            ("description.en", "Use 160 characters or fewer."),
            ("slugs.en", "This web address is already in use."),
            ("published_at", "The scheduled date must be in the future."),
            (
                "published_locales",
                "Choose a language that is enabled in your site settings.",
            ),
            ("categories", "Choose a category from the list."),
        ]);

    for (slug, message) in [
        (
            "login",
            "The site already uses this web address. Choose a different one.",
        ),
        (
            "Not A Slug",
            "Web addresses can only use lowercase letters, numbers and hyphens.",
        ),
    ] {
        app.put(format!("/admin/pages/{}", page.id))
            .json(with(form(&page).await, json!({ "slugs": { "en": slug } })))
            .acting_as(&editor)
            .await
            .assert_invalid_messages(&[("slugs.en", message)]);
    }

    app.put(format!("/admin/pages/{}", page.id))
        .json(with(form(&page).await, json!({ "status": "scheduled" })))
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("published_at", "Choose a date to schedule this page.")]);

    let role = create!(Role::factory() {
        key: "page-editor",
        name: "Page editor",
        abilities: Json(vec!["pages.edit".to_owned()]),
    })
    .await
    .unwrap();
    let author = create!(User::factory().role(&role) {}).await.unwrap();
    app.put(format!("/admin/pages/{}", page.id))
        .json(with(form(&page).await, json!({ "new_categories": ["Team"] })))
        .acting_as(&author)
        .await
        .assert_invalid_messages(&[("categories", "You don’t have permission to create categories.")]);

    assert_eq!(
        Page::find(page.id)
            .await
            .unwrap()
            .unwrap()
            .translation("title")
            .await
            .unwrap(),
        "About"
    );
    assert_eq!(Category::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn saving_stops_when_the_page_changed_since_it_was_opened(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("About").await;
    let stale = with(form(&page).await, json!({ "title": { "en": "Mine" } }));

    update!(Translation::query().filter(page.translation_owner()) { body: Some("Theirs".to_owned()) })
        .await
        .unwrap();

    app.put(format!("/admin/pages/{}", page.id))
        .json(stale)
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("version", CHANGED_ELSEWHERE)]);

    assert_eq!(page.translation("title").await.unwrap(), "Theirs");
}

async fn open_preview(app: &Application, editor: &User, page: &Page, changes: Value) -> String {
    let response = app
        .post(format!("/admin/pages/{}/preview", page.id))
        .json(with(form(page).await, changes))
        .acting_as(editor)
        .await;
    response.assert_ok();

    response.json()["url"].as_str().unwrap().to_owned()
}

#[laravel::test]
async fn previews_render_unsaved_changes_in_the_site_layout(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    settings::set([
        ("google_analytics_id".to_owned(), json!("G-TEST123")),
        ("body_scripts".to_owned(), json!("<script>chatWidget()</script>")),
    ])
    .await
    .unwrap();
    let editor = user_with("editor").await;
    let page = titled("About").await;
    let url = open_preview(
        &app,
        &editor,
        &page,
        json!({
            "locale": "fr",
            "title": { "en": "About", "fr": "À propos" },
            "layout": { "hideHeader": true },
            "blocks": [{
                "id": null,
                "type": "rich-text",
                "content": { "heading": { "fr": "Bonjour tout le monde" }, "body": { "fr": "<p>Brouillon</p>" } },
            }],
        }),
    )
    .await;

    assert!(url.starts_with(&format!("/admin/pages/{}/preview/", page.id)));
    app.get(&url)
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_see_html("<html lang=\"fr\"")
        .assert_see("<title>À propos")
        .assert_see("Bonjour tout le monde")
        .assert_see("Brouillon")
        .assert_dont_see("G-TEST123")
        .assert_dont_see("chatWidget")
        .assert_dont_see_html("<header");

    assert_eq!(page.translation("title").await.unwrap(), "About");
    assert!(page.block_entries().await.unwrap().is_empty());
}

#[laravel::test]
async fn previews_belong_to_the_editor_who_opened_them(app: Application) {
    let editor = user_with("editor").await;
    let other = user_with("editor").await;
    let page = titled("About").await;
    let url = open_preview(&app, &editor, &page, json!({})).await;

    app.get(&url).acting_as(&other).await.assert_status(404);
    app.get(format!("/admin/pages/{}/preview/missing", page.id))
        .acting_as(&editor)
        .await
        .assert_status(404);
}

#[laravel::test]
async fn the_editor_links_to_the_page_until_it_is_live_and_to_its_draft_after(app: Application) {
    let editor = user_with("editor").await;
    let mut page = titled("About").await;

    let draft = app
        .get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await;
    let inertia = draft.assert_inertia();
    inertia.equals("draft_days", 7);
    let link = inertia
        .prop("draft_links.en")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    assert!(link.contains("/about?expires="), "{link}");
    assert!(link.contains("signature="), "{link}");

    update!(page {
        status: ContentStatus::Published,
        published_at: Some(laravel::time::Timestamp::from(laravel::now())),
        metadata: Some(json!({ "published_locales": ["en"] })),
    })
    .await
    .unwrap();

    let live = app
        .get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await;
    let inertia = live.assert_inertia();
    let link = inertia
        .prop("draft_links.en")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    assert!(
        link.contains(&format!("/draft-preview/page/{}?expires=", page.id)),
        "{link}"
    );
}

#[laravel::test]
async fn saving_reports_lengths_formats_and_unknown_statuses(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("About").await;

    app.put(format!("/admin/pages/{}", page.id))
        .json(with(
            form(&page).await,
            json!({
                "title": { "en": "Ab" },
                "slugs": { "en": "ab" },
                "status": "archived",
                "published_at": "not a date",
                "new_categories": ["x".repeat(256)],
                "layout": { "backgroundColor": "x".repeat(31), "customCss": "x".repeat(50_001) },
            }),
        ))
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[
            ("status", "Choose a status."),
            ("published_at", "Choose a valid date."),
            ("title.en", "Use at least 3 characters."),
            ("slugs.en", "Use at least 3 characters."),
            ("categories", "Category names must be 255 characters or fewer."),
            ("layout.backgroundColor", "Use 30 characters or fewer."),
            ("layout.customCss", "Use 50000 characters or fewer."),
        ]);

    app.put(format!("/admin/pages/{}", page.id))
        .json(with(
            form(&page).await,
            json!({ "title": { "en": "x".repeat(256) }, "slugs": { "en": "a".repeat(256) }, "published_locales": [] }),
        ))
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[
            ("title.en", "Use 255 characters or fewer."),
            ("slugs.en", "Use 255 characters or fewer."),
        ]);

    app.put(format!("/admin/pages/{}", page.id))
        .json(with(
            form(&page).await,
            json!({ "layout": { "structuredData": "x".repeat(20_001), "sidebar": { "menus": [] } } }),
        ))
        .acting_as(&user_with("developer").await)
        .await
        .assert_invalid_messages(&[("layout.structuredData", "Use 20000 characters or fewer.")]);
}

#[laravel::test]
async fn scheduling_and_hiding_a_page_logs_each_status_change(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("About").await;
    let save = async |changes: Value| {
        let page = Page::find(page.id).await.unwrap().unwrap();
        app.put(format!("/admin/pages/{}", page.id))
            .json(with(form(&page).await, changes))
            .acting_as(&editor)
            .await
    };

    let scheduled =
        save(json!({ "status": "scheduled", "published_at": "2099-01-01", "published_locales": ["en", "en"] })).await;
    assert_eq!(toast(&scheduled), saved("Scheduled."));
    let stored = Page::find(page.id).await.unwrap().unwrap();
    assert_eq!(stored.metadata.as_ref().unwrap()["published_locales"], json!(["en"]));

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.status", "scheduled")
        .equals("form.published_at", "2099-01-01T00:00:00Z");

    save(json!({ "status": "private" })).await;
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.status", "private");
    let published = save(json!({ "status": "published" })).await;
    let toast_link = published.session("toast").unwrap()["link"].clone();
    assert_eq!(toast_link["label"], "View page");
    assert_eq!(toast_link["href"], "/about");
    let hidden = save(json!({ "status": "draft" })).await;
    assert_eq!(toast(&hidden), saved("Unpublished. Visitors can’t see it."));
    assert!(hidden.session("toast").unwrap().get("link").is_none_or(Value::is_null));

    assert_eq!(
        events().await,
        vec![
            "page.scheduled",
            "page.unpublished",
            "page.published",
            "page.unpublished"
        ]
    );
}

#[laravel::test]
async fn the_editor_offers_custom_menus_and_keeps_the_background_color(app: Application) {
    let editor = user_with("editor").await;
    let mut page = titled("About").await;
    update!(page {
        metadata: Some(json!({ "layout": { "backgroundColor": "#123456", "sidebar": { "menus": ["docs"] } } }))
    })
    .await
    .unwrap();
    settings::set(vec![(
        "menus".to_owned(),
        json!([{ "key": "header" }, { "key": "docs", "name": "Docs" }]),
    )])
    .await
    .unwrap();

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("menus", json!([{ "key": "docs", "label": "Docs" }]))
        .equals("form.layout.backgroundColor", "#123456")
        .equals("form.layout.sidebar.menus", json!(["docs"]));
}

#[laravel::test]
async fn saving_a_page_keeps_metadata_the_form_does_not_send(app: Application) {
    let editor = user_with("editor").await;
    let mut page = titled("About").await;
    update!(page {
        metadata: Some(json!({ "published_locales": ["en"], "custom": "keep" })),
    })
    .await
    .unwrap();
    let page = Page::find(page.id).await.unwrap().unwrap();

    app.put(format!("/admin/pages/{}", page.id))
        .json(with(form(&page).await, json!({ "noindex": true })))
        .acting_as(&editor)
        .await
        .assert_redirect();

    let metadata = Page::find(page.id).await.unwrap().unwrap().metadata.unwrap();
    assert_eq!(metadata["custom"], "keep");
    assert_eq!(metadata["noindex"], true);
}

#[laravel::test]
async fn a_members_only_flag_stored_as_text_loads_ticked(app: Application) {
    let editor = user_with("editor").await;
    let mut page = titled("Lounge").await;
    update!(page {
        metadata: Some(json!({ "members_only": "1", "noindex": 1 }))
    })
    .await
    .unwrap();

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("form.members_only", true)
        .equals("form.noindex", true);
}

#[laravel::test]
async fn titles_and_addresses_are_required_only_for_live_languages(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    let editor = user_with("editor").await;
    let page = titled("About").await;
    let path = format!("/admin/pages/{}", page.id);

    app.put(&path)
        .json(with(
            form(&page).await,
            json!({ "title": { "en": "About", "fr": "" }, "slugs": { "en": "about", "fr": "" } }),
        ))
        .from(&format!("{path}/edit"))
        .acting_as(&editor)
        .await
        .assert_redirect_back_without_errors();

    let page = Page::find(page.id).await.unwrap().unwrap();
    app.put(&path)
        .json(with(
            form(&page).await,
            json!({
                "title": { "en": "About", "fr": "" },
                "slugs": { "en": "", "fr": "a-propos" },
                "published_locales": ["en", "fr"],
            }),
        ))
        .acting_as(&editor)
        .await
        .assert_invalid_messages(&[("slugs.en", "Enter a web address."), ("title.fr", "Enter a title.")]);
}

#[laravel::test]
async fn a_preview_opened_for_one_page_does_not_open_another(app: Application) {
    let editor = user_with("editor").await;
    let about = titled("About").await;
    let contact = titled("Contact").await;
    let url = open_preview(&app, &editor, &about, json!({})).await;
    let token = url.rsplit('/').next().unwrap();

    app.get(&url).acting_as(&editor).await.assert_ok();
    app.get(format!("/admin/pages/{}/preview/{token}", contact.id))
        .acting_as(&editor)
        .await
        .assert_status(404);
}

#[laravel::test]
async fn the_page_editor_offers_members_only_while_sign_ups_are_on(app: Application) {
    let editor = user_with("editor").await;
    let page = titled("About").await;
    let edit = format!("/admin/pages/{}/edit", page.id);

    app.get(&edit)
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("members", false);
    settings::set([("allow_registration".to_owned(), json!(true))])
        .await
        .unwrap();
    app.get(&edit)
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("members", true);
}

#[laravel::test]
async fn renaming_a_page_redirects_each_live_language_at_its_own_address(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
    let editor = user_with("editor").await;
    let mut page = Page::factory().create().await.unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([
            ("en".to_owned(), "Team".to_owned()),
            ("fr".to_owned(), "Equipe".to_owned()),
        ]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();
    update!(page {
        status: ContentStatus::Published,
        published_at: Some(laravel::now().timestamp() - 1.hour()),
        metadata: Some(json!({ "published_locales": ["en", "fr"] })),
    })
    .await
    .unwrap();
    let page = Page::find(page.id).await.unwrap().unwrap();
    let renamed = with(
        form(&page).await,
        json!({
            "status": "published",
            "title": { "en": "Team", "fr": "Equipe" },
            "description": { "en": "", "fr": "" },
            "slugs": { "en": "people", "fr": "personnes" },
            "published_locales": ["en", "fr"],
        }),
    );

    let response = app
        .put(format!("/admin/pages/{}", page.id))
        .json(renamed)
        .acting_as(&editor)
        .await;
    assert_eq!(toast(&response), saved("Changes published."));

    let mut redirects: Vec<(String, String)> = Redirect::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|redirect| (redirect.from, redirect.to))
        .collect();
    redirects.sort();
    assert_eq!(
        redirects,
        [
            ("/fr/equipe".to_owned(), "/fr/personnes".to_owned()),
            ("/team".to_owned(), "/people".to_owned()),
        ]
    );
}
