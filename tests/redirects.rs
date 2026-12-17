use std::collections::BTreeMap;

use app::localization;
use app::models::{HasSlugs, HasTranslations, Locale, NotFoundPath, Page, RecordType, Redirect, Role, User};
use app::services::redirects::{self, CsvRow, RedirectOrigin, SkippedRow};
use app::services::settings;
use laravel::http::Method;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

async fn redirect(from: &str, to: &str) -> Redirect {
    redirect_with(from, to, 301).await
}

async fn redirect_with(from: &str, to: &str, status: u16) -> Redirect {
    let (from, to) = (from.to_owned(), to.to_owned());

    Redirect::factory()
        .state(move |redirect, _| redirect.from(from.clone()).to(to.clone()).status_code(status))
        .create()
        .await
        .unwrap()
}

async fn page(title: &str) -> Page {
    let page = Page::factory().published().create().await.unwrap();
    let texts = BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )]);

    page.store_translations(&texts).await.unwrap();
    page.set_slugs().await.unwrap();

    page
}

fn slugs(locale: &str, slug: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(locale.to_owned(), slug.to_owned())])
}

async fn froms() -> Vec<(String, String)> {
    Redirect::query()
        .order_by(Redirect::from)
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|redirect| (redirect.from, redirect.to))
        .collect()
}

#[test]
fn addresses_normalize_like_the_php_service() {
    assert_eq!(redirects::normalize_path("/Old-Page/"), "/old-page");
    assert_eq!(redirects::normalize_path("old//page///x"), "/old/page/x");
    assert_eq!(redirects::normalize_path("/caf%C3%A9"), "/café");
    assert_eq!(redirects::normalize_path(""), "/");
    assert_eq!(redirects::normalize_from(" /Shop?b=2&a=1 "), "/shop?a=1&b=2");
    assert_eq!(redirects::normalize_from("/blog/*?a=1"), "/blog/*");
    assert_eq!(
        redirects::normalize_from("https://old.example.com/About?x=a+b#top"),
        "/about?x=a%20b"
    );
    assert_eq!(
        redirects::normalize_to("https://Example.com/Path"),
        "https://Example.com/Path"
    );
    assert_eq!(redirects::normalize_to("/New-Page"), "/new-page");
    assert_eq!(redirects::normalize_from("//old.example.com/About"), "/about");
    assert!(redirects::is_external("HTTPS://example.com"));
    assert!(!redirects::is_external("/https://"));
}

#[laravel::test]
async fn old_addresses_redirect_with_their_status_and_count_visits(app: Application) {
    app.freeze_second();
    let permanent = redirect("/old-page", "/new-page").await;
    redirect_with("/summer-sale", "/offers", 302).await;

    app.get("/Old-Page/")
        .await
        .assert_status(301)
        .assert_redirect_to("http://localhost/new-page");
    app.get("/summer-sale")
        .await
        .assert_status(302)
        .assert_redirect_to("http://localhost/offers");
    redirect_with("/odd-status", "/somewhere", 200).await;
    app.get("/odd-status")
        .await
        .assert_status(301)
        .assert_redirect_to("http://localhost/somewhere");

    let fresh = Redirect::query().find_or_fail(permanent.id).await.unwrap();
    assert_eq!(fresh.hits, 1);
    assert_eq!(fresh.last_hit_at, Some(laravel::now().timestamp()));
}

#[laravel::test]
async fn query_strings_match_exactly_or_carry_over(app: Application) {
    redirect("/product?id=7", "/shop/blue-mug").await;
    redirect("/promo", "/sale").await;
    redirect("/partners", "/about?tab=partners").await;

    app.get("/product?id=7").await.assert_redirect_to("/shop/blue-mug");
    app.get("/product?id=8").await.assert_not_found();
    app.get("/promo?utm_source=mail")
        .await
        .assert_redirect_to("/sale?utm_source=mail");
    app.get("/partners?ref=x")
        .await
        .assert_redirect_to("/about?tab=partners");
}

#[laravel::test]
async fn wildcards_move_folders_and_the_most_specific_wins(app: Application) {
    redirect("/blog/*", "/news/*").await;
    redirect("/docs/*", "/help/*").await;
    redirect("/docs/api/*", "/developers/*").await;
    redirect("/old-shop/*", "/shop").await;
    redirect("/forum/*", "https://community.example.com/*").await;

    app.get("/blog/2019/hello-world")
        .await
        .assert_redirect_to("/news/2019/hello-world");
    app.get("/docs/api/auth").await.assert_redirect_to("/developers/auth");
    app.get("/docs/start").await.assert_redirect_to("/help/start");
    app.get("/old-shop/blue-mug").await.assert_redirect_to("/shop");
    app.get("/forum/t/caf%C3%A9")
        .await
        .assert_header("location", "https://community.example.com/t/caf%C3%A9");
    app.get("/blog").await.assert_not_found();
}

#[laravel::test]
async fn only_page_requests_redirect(app: Application) {
    redirect("/old-page", "/new-page").await;

    app.request(Method::HEAD, "/old-page")
        .await
        .assert_redirect_to("/new-page");
    app.post("/old-page").await.assert_status(405);
}

#[laravel::test]
async fn admin_addresses_never_redirect(app: Application) {
    redirect("/admin", "/elsewhere").await;
    let role = Role::preset("editor").await.unwrap();
    let editor = User::factory().role(&role).create().await.unwrap();

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_header_missing("location");
}

#[laravel::test]
async fn a_renamed_page_sends_its_old_address_to_the_new_one(app: Application) {
    let page = page("Our Story").await;
    let previous = redirects::live_paths(&page).await.unwrap();

    page.update_slugs(&slugs("en", "story-of-us")).await.unwrap();
    redirects::redirect_moved_content(&page, &previous).await.unwrap();

    app.get("/our-story")
        .await
        .assert_status(301)
        .assert_redirect_to("/story-of-us");
    app.get("/story-of-us").await.assert_ok().assert_see("Our Story");

    let previous = redirects::live_paths(&page).await.unwrap();
    page.update_slugs(&slugs("en", "our-story")).await.unwrap();
    redirects::redirect_moved_content(&page, &previous).await.unwrap();

    assert_eq!(froms().await, [("/story-of-us".to_owned(), "/our-story".to_owned())]);
    app.get("/our-story").await.assert_ok();
}

#[laravel::test]
async fn a_new_slug_takes_its_address_back_from_a_redirect(app: Application) {
    redirect("/team", "/about").await;
    redirect("/team/*", "/about").await;

    app.get("/team").await.assert_redirect_to("/about");

    page("Team").await;

    assert_eq!(froms().await, [("/team/*".to_owned(), "/about".to_owned())]);
    app.get("/team").await.assert_ok().assert_see("Team");
}

#[laravel::test]
async fn hidden_pages_and_the_home_page_leave_no_redirects(_app: Application) {
    let draft = Page::factory().create().await.unwrap();
    draft.update_slugs(&slugs("en", "draft")).await.unwrap();

    assert!(redirects::live_paths(&draft).await.unwrap().is_empty());

    let home = page("Home").await;
    settings::set(vec![("home_page_id".to_owned(), json!(home.id))])
        .await
        .unwrap();

    assert!(redirects::live_paths(&home).await.unwrap().is_empty());
}

#[laravel::test]
async fn the_home_page_slug_redirects_to_the_site_root(app: Application) {
    page("Home").await;

    app.get("/home").await.assert_status(301).assert_redirect_to("/");
}

#[laravel::test]
async fn a_renamed_record_prefix_moves_its_index_and_detail_pages(_app: Application) {
    let record_type = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("project")
                .slug_prefix("work")
                .has_detail_page(true)
                .has_index_page(true)
        })
        .create()
        .await
        .unwrap();
    redirect("/work", "/somewhere").await;

    redirects::redirect_moved_prefix(&record_type, "projects")
        .await
        .unwrap();

    assert_eq!(
        froms().await,
        [
            ("/projects".to_owned(), "/work".to_owned()),
            ("/projects/*".to_owned(), "/work/*".to_owned()),
        ]
    );
}

#[laravel::test]
async fn localized_redirects_follow_the_language_prefix(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    redirect("/fr/ancienne", "/fr/nouvelle").await;

    app.get("/fr/ancienne").await.assert_redirect_to("/fr/nouvelle");
    assert_eq!(redirects::localized_path("fr", &["work", "x"]), "/fr/work/x");
    assert_eq!(redirects::localized_path("en", &["", "about"]), "/about");
    assert!(!redirects::is_public_path("/fr/admin/x").await);
}

#[laravel::test]
async fn saving_a_redirect_explains_what_is_wrong(_app: Application) {
    let problem = async |from: &str, to: &str| {
        redirects::problems(from, to, None)
            .await
            .unwrap()
            .map(|(field, message)| format!("{field}: {message}"))
    };

    assert_eq!(
        problem("/", "/x").await.unwrap(),
        "from: The homepage cannot be redirected."
    );
    assert_eq!(
        problem("/*", "/x/*").await.unwrap(),
        "from: The homepage cannot be redirected."
    );
    assert_eq!(
        problem("/admin/pages", "/x").await.unwrap(),
        "from: This address belongs to the admin and cannot be redirected."
    );
    assert_eq!(
        problem(&format!("/{}", "a".repeat(500)), "/x").await.unwrap(),
        "from: The old address is too long."
    );

    for target in [
        "ftp://example.com",
        "//evil.example",
        "https://",
        "https://exa mple.com",
    ] {
        assert_eq!(
            problem("/old", target).await.unwrap(),
            "to: Enter a path starting with / or a full web address starting with https://."
        );
    }

    assert_eq!(
        problem("/old", "/new/*").await.unwrap(),
        "to: Only an old address ending in /* can send visitors to one."
    );
    assert_eq!(
        problem("/Old/", "/old").await.unwrap(),
        "to: The new address is the same as the old one."
    );

    redirect("/b", "/c").await;
    redirect("/c", "/a").await;
    assert_eq!(
        problem("/a", "/b").await.unwrap(),
        "to: This would send visitors around in a loop."
    );

    let existing = redirect("/d", "/e").await;
    assert_eq!(
        redirects::problems("/b", "/z", Some(existing.id)).await.unwrap(),
        Some(("from", "Another redirect already starts from this address."))
    );

    assert_eq!(problem("/old/*", "https://example.com:8080/docs/*?x=1").await, None);
    assert_eq!(problem("/old?b=1", "/old").await, None);

    let error = redirects::save("/", "/x", 301, RedirectOrigin::Manual, None)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("homepage"));
}

#[laravel::test]
async fn saving_a_redirect_repoints_chains_and_clears_the_not_found_log(app: Application) {
    redirect("/first", "/second").await;
    app.get("/second").await.assert_not_found();

    let saved = redirects::save("/Second", "/third", 302, RedirectOrigin::Manual, None)
        .await
        .unwrap();

    assert_eq!(saved.origin, "manual");
    assert_eq!(
        froms().await,
        [
            ("/first".to_owned(), "/third".to_owned()),
            ("/second".to_owned(), "/third".to_owned()),
        ]
    );
    assert!(!NotFoundPath::query().exists().await.unwrap());
    app.get("/first").await.assert_redirect_to("/third");

    let edited = redirects::save("/second", "/fourth", 301, RedirectOrigin::Import, Some(saved))
        .await
        .unwrap();
    assert_eq!(
        (edited.to.as_str(), edited.status_code, edited.origin.as_str()),
        ("/fourth", 301, "import")
    );
    app.get("/second").await.assert_redirect_to("/fourth");
}

#[laravel::test]
async fn missing_addresses_are_logged_with_hits_and_the_first_referrer(app: Application) {
    app.freeze_second();

    app.get("/missing-page")
        .header("referer", "https://partner.example.com/links")
        .await
        .assert_not_found();
    app.get("/Missing-Page/")
        .header("referer", "https://other.example.com")
        .await
        .assert_not_found();
    app.request(Method::HEAD, "/missing-page").await.assert_not_found();

    let logged = NotFoundPath::query().get().await.unwrap();
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].path, "/missing-page");
    assert_eq!(logged[0].hits, 2);
    assert_eq!(logged[0].referrer.as_deref(), Some("https://partner.example.com/links"));
    assert_eq!(logged[0].last_seen_at, laravel::now().timestamp());
}

#[laravel::test]
async fn missing_system_addresses_are_not_logged(app: Application) {
    app.get("/admin/does-not-exist").await;
    app.get(format!("/img/w=10/{}.jpg", "a".repeat(10))).await;
    app.get(format!("/{}", "a".repeat(501))).await.assert_not_found();

    assert!(!NotFoundPath::query().exists().await.unwrap());
}

#[laravel::test]
async fn not_found_addresses_nobody_asked_for_in_a_month_are_pruned(_app: Application) {
    let stale = NotFoundPath::factory()
        .state(|path, _| path.last_seen_at(laravel::now() - 31.days()))
        .create()
        .await
        .unwrap();
    let recent = NotFoundPath::factory()
        .state(|path, _| path.last_seen_at(laravel::now() - 29.days()))
        .create()
        .await
        .unwrap();

    assert_eq!(redirects::prune_not_found().await.unwrap(), 1);

    let ids: Vec<i64> = NotFoundPath::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|path| path.id)
        .collect();
    assert_eq!(ids, [recent.id]);
    assert_ne!(ids, [stale.id]);
}

#[laravel::test]
async fn renamed_prefixes_skip_admin_addresses_and_missing_detail_pages(_app: Application) {
    let record_type = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("project")
                .slug_prefix("work")
                .has_detail_page(false)
                .has_index_page(true)
        })
        .create()
        .await
        .unwrap();
    redirects::redirect_moved_prefix(&record_type, "admin").await.unwrap();
    assert!(froms().await.is_empty());

    redirects::redirect_moved_prefix(&record_type, "projects")
        .await
        .unwrap();
    assert_eq!(froms().await, [("/projects".to_owned(), "/work".to_owned())]);
}

#[laravel::test]
async fn releasing_a_folder_drops_its_wildcard_redirect(_app: Application) {
    redirect("/old/*", "/new/*").await;
    redirect("/keep", "/kept").await;

    redirects::release(&["/old/*".to_owned(), "/other/*".to_owned()])
        .await
        .unwrap();

    assert_eq!(froms().await, [("/keep".to_owned(), "/kept".to_owned())]);
}

#[laravel::test]
async fn long_chains_are_not_mistaken_for_loops(_app: Application) {
    for hop in 0..11 {
        redirect(&format!("/a{hop}"), &format!("/a{}", hop + 1)).await;
    }

    assert_eq!(redirects::problems("/start", "/a0", None).await.unwrap(), None);
}

#[laravel::test]
async fn imported_rows_need_both_addresses(_app: Application) {
    let summary = redirects::import(
        vec![CsvRow {
            line: 2,
            from: "/old".to_owned(),
            to: String::new(),
            status: None,
        }],
        RedirectOrigin::Manual,
    )
    .await
    .unwrap();

    assert_eq!(
        summary.skipped,
        vec![SkippedRow {
            row: 2,
            from: "/old".to_owned(),
            reason: "Both the old and the new address are needed.".to_owned(),
        }]
    );
    assert_eq!(summary.added, 0);
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn a_slug_still_saves_while_the_redirects_cannot_be_read(app: Application) {
    laravel::db::query!("DROP TABLE redirects").statement().await.unwrap();

    redirects::release(&["/team".to_owned()]).await.unwrap();
    page("Team").await;

    app.get("/team").await.assert_ok().assert_see("Team");
}

#[laravel::test]
async fn the_chosen_homepage_address_redirects_home_and_a_page_called_home_still_opens(app: Application) {
    let about = page("About").await;
    page("Home").await;
    settings::set(vec![("home_page_id".to_owned(), json!(about.id))])
        .await
        .unwrap();

    app.get("/about").await.assert_status(301).assert_redirect_to("/");
    app.get("/home").await.assert_ok().assert_see("Home");
}

#[laravel::test]
async fn the_redirect_being_edited_is_not_counted_as_a_loop(_app: Application) {
    let editing = redirect("/b", "/a").await;

    assert_eq!(
        redirects::problems("/a", "/b", None).await.unwrap(),
        Some(("to", "This would send visitors around in a loop."))
    );
    assert_eq!(redirects::problems("/b", "/a2", Some(editing.id)).await.unwrap(), None);
    assert_eq!(redirects::problems("/a", "/b", Some(editing.id)).await.unwrap(), None);
}

#[laravel::test]
async fn only_public_addresses_can_be_redirected(_app: Application) {
    for path in ["/old-page", "/fr/admin", "/about/team"] {
        assert!(redirects::is_public_path(path).await, "{path}");
    }
    for path in [
        "/admin/pages",
        "/livewire/update",
        "/livewire-3f2a/update",
        "/img/w=200/media/a.jpg",
        "/storage/media/a.jpg",
        "/login",
        "/account",
        "/cart",
        "/checkout/success",
        "/mcp",
        "/booking/manage/abc",
    ] {
        assert!(!redirects::is_public_path(path).await, "{path}");
    }
}

#[laravel::test]
async fn releasing_a_prefix_clears_it_in_every_active_language(_app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    for (from, to) in [
        ("/guides/*", "/docs/*"),
        ("/guides", "/docs"),
        ("/fr/guides/*", "/fr/docs/*"),
        ("/fr/guides", "/fr/docs"),
        ("/guides/kept-page", "/docs/kept-page"),
    ] {
        redirect(from, to).await;
    }

    redirects::release_prefix("guides").await.unwrap();

    let left: Vec<String> = Redirect::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|redirect| redirect.from)
        .collect();
    assert_eq!(left, ["/guides/kept-page"]);
}
