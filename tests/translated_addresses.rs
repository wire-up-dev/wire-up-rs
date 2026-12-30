use std::collections::BTreeMap;

use app::models::{HasSlugs, HasTranslations, Locale, Page, Role, User};
use app::services::content_editor;
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn editor() -> User {
    let role = Role::preset("editor").await.unwrap();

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

async fn add_language(code: &str) {
    update!(Locale::query().filter(Locale::code.eq(code)) { active: true })
        .await
        .unwrap();
    app::localization::flush_locales().await;
}

async fn save(app: &Application, editor: &User, page: &Page, title: &str, address: &str, live: bool) -> TestResponse {
    let page = Page::find(page.id).await.unwrap().unwrap();
    let form: Value = json!({
        "version": content_editor::version(&page).await.unwrap(),
        "title": { "en": page.translation("title").await.unwrap(), "el": title },
        "description": {},
        "slugs": { "en": page.slug_in("en").await.unwrap(), "el": address },
        "status": "published",
        "published_locales": if live { vec!["en", "el"] } else { vec!["en"] },
        "categories": [],
        "new_categories": [],
    });

    app.put(format!("/admin/pages/{}", page.id))
        .json(form)
        .acting_as(editor)
        .await
}

async fn greek(page: &Page) -> Option<String> {
    page.slugs_array().await.unwrap().remove("el")
}

#[laravel::test]
async fn publishing_a_language_creates_its_address_from_the_title(app: Application) {
    let editor = editor().await;
    let (news, archive) = (titled("News").await, titled("Archive").await);
    add_language("el").await;

    for (page, address) in [(&news, "nea-kai-anakoinoseis"), (&archive, "nea-kai-anakoinoseis-1")] {
        save(&app, &editor, page, "Νέα και ανακοινώσεις", "", true)
            .await
            .assert_redirect();
        assert_eq!(greek(page).await.as_deref(), Some(address));
    }

    save(&app, &editor, &news, "Τα νέα μας", "", true)
        .await
        .assert_invalid_messages(&[("slugs.el", "Enter a web address.")]);
}

#[laravel::test]
async fn a_title_without_letters_still_needs_an_address(app: Application) {
    let editor = editor().await;
    let page = titled("Party").await;
    add_language("el").await;

    save(&app, &editor, &page, "🎉", "", true)
        .await
        .assert_invalid_messages(&[("slugs.el", "Enter a web address.")]);
}

#[laravel::test]
async fn an_address_left_empty_stays_empty(app: Application) {
    let editor = editor().await;
    let pages = [titled("One").await, titled("Two").await, titled("Three").await];
    add_language("el").await;

    let mut addresses = Vec::new();
    for page in &pages {
        save(&app, &editor, page, "", "", false).await.assert_redirect();
        addresses.push(greek(page).await);
    }
    assert_eq!(addresses, [None, None, None]);

    save(&app, &editor, &pages[0], "Ένα", "ena", false)
        .await
        .assert_redirect();
    assert_eq!(greek(&pages[0]).await.as_deref(), Some("ena"));
    save(&app, &editor, &pages[0], "Ένα", "", false).await.assert_redirect();
    assert_eq!(greek(&pages[0]).await, None);
}

#[laravel::test]
async fn short_titles_in_other_alphabets_are_accepted(app: Application) {
    let editor = editor().await;
    let page = titled("Home").await;
    add_language("el").await;

    save(&app, &editor, &page, "Hi", "", true)
        .await
        .assert_invalid_messages(&[
            ("title.el", "Use at least 3 characters."),
            ("slugs.el", "Enter a web address."),
        ]);

    save(&app, &editor, &page, "首页", "", true).await.assert_redirect();
    assert_eq!(greek(&page).await.as_deref(), Some("shou-ye"));
}
