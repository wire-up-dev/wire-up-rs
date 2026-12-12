use app::models::{Activity, NotFoundPath, Redirect, Role, User};
use app::services::redirects::{self, CsvRow};
use laravel::db::Json;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn user_with_abilities(abilities: &[&str]) -> User {
    let abilities: Vec<String> = abilities.iter().map(|ability| (*ability).to_owned()).collect();
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(abilities.clone())))
        .create()
        .await
        .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn redirect(from: &str, to: &str, origin: &str) -> Redirect {
    let (from, to, origin) = (from.to_owned(), to.to_owned(), origin.to_owned());

    Redirect::factory()
        .state(move |redirect, _| redirect.from(from.clone()).to(to.clone()).origin(origin.clone()))
        .create()
        .await
        .unwrap()
}

async fn not_found(path: &str, hits: u32) -> NotFoundPath {
    let path = path.to_owned();

    NotFoundPath::factory()
        .state(move |row, _| row.path(path.clone()).hits(hits))
        .create()
        .await
        .unwrap()
}

async fn targets() -> Vec<(String, String, u16)> {
    Redirect::query()
        .order_by(Redirect::from.asc())
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|redirect| (redirect.from, redirect.to, redirect.status_code))
        .collect()
}

#[laravel::test]
async fn the_redirects_page_lists_searches_and_shows_missing_addresses(app: Application) {
    let viewer = user_with_abilities(&["settings.view"]).await;
    let outsider = user_with_abilities(&["pages.view"]).await;
    redirect("/old-shop", "/shop", "manual").await;
    redirect("/blog/first", "/news/first", "import").await;
    redirect("/about-us", "/about", "automatic").await;
    not_found("/rarely", 1).await;
    not_found("/often", 7).await;

    app.get("/admin/redirects")
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    let page = app.get("/admin/redirects").acting_as(&viewer).await;
    page.assert_ok()
        .assert_inertia()
        .component("Redirects/Index")
        .has_count("redirects.data", 3)
        .equals("redirects.data.0.from", "/about-us")
        .equals("redirects.data.0.origin", "Automatic")
        .equals("redirects.data.1.origin", "Imported")
        .equals("redirects.data.2.origin", json!(null))
        .equals("redirects.data.2.last_used", "Never")
        .equals("not_found.data.0.path", "/often")
        .equals("not_found.data.1.path", "/rarely")
        .equals("filters.tab", "redirects")
        .equals("can_edit", false);

    app.get("/admin/redirects?q=news&tab=not-found")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .has_count("redirects.data", 1)
        .equals("redirects.data.0.from", "/blog/first")
        .equals("filters.tab", "not-found");
}

#[laravel::test]
async fn editors_add_change_and_delete_redirects(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let viewer = user_with_abilities(&["settings.view"]).await;
    not_found("/old-shop", 3).await;

    app.post("/admin/redirects")
        .acting_as(&viewer)
        .form([("from", "/old-shop"), ("to", "/shop"), ("status_code", "301")])
        .await
        .assert_forbidden();

    app.post("/admin/redirects")
        .acting_as(&editor)
        .from("/admin/redirects")
        .form([("from", ""), ("to", "/shop"), ("status_code", "303")])
        .await
        .assert_invalid_messages(&[
            ("from", "The old address field is required."),
            ("status_code", "The selected type is invalid."),
        ]);

    app.post("/admin/redirects")
        .acting_as(&editor)
        .from("/admin/redirects")
        .form([("from", "/"), ("to", "/shop"), ("status_code", "301")])
        .await
        .assert_invalid_messages(&[("from", "The homepage cannot be redirected.")]);

    let saved = app
        .post("/admin/redirects")
        .acting_as(&editor)
        .from("/admin/redirects")
        .form([("from", "/Old-Shop/"), ("to", "/shop"), ("status_code", "302")])
        .await;
    saved.assert_redirect_to("/admin/redirects");
    assert_eq!(saved.session("toast").unwrap()["text"], "Redirect saved.");
    assert_eq!(targets().await, vec![("/old-shop".to_owned(), "/shop".to_owned(), 302)]);
    assert_eq!(NotFoundPath::query().count().await.unwrap(), 0);

    let id = Redirect::query().first().await.unwrap().unwrap().id;
    app.put(format!("/admin/redirects/{id}"))
        .acting_as(&editor)
        .from("/admin/redirects")
        .form([("from", "/old-shop"), ("to", "/store"), ("status_code", "301")])
        .await
        .assert_redirect_to("/admin/redirects");
    assert_eq!(
        targets().await,
        vec![("/old-shop".to_owned(), "/store".to_owned(), 301)]
    );

    app.delete(format!("/admin/redirects/{id}"))
        .acting_as(&editor)
        .from("/admin/redirects")
        .await
        .assert_redirect_to("/admin/redirects");
    assert!(targets().await.is_empty());

    let events: Vec<String> = Activity::query()
        .order_by(Activity::id.asc())
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect();
    assert_eq!(events, vec!["redirect.saved", "redirect.saved", "redirect.deleted"]);

    let missing = not_found("/gone", 2).await;
    app.delete(format!("/admin/redirects/not-found/{}", missing.id))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.delete(format!("/admin/redirects/not-found/{}", missing.id))
        .acting_as(&editor)
        .from("/admin/redirects?tab=not-found")
        .await
        .assert_redirect_to("/admin/redirects?tab=not-found");
    assert_eq!(NotFoundPath::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn a_csv_import_adds_and_updates_redirects_and_lists_skipped_lines(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    redirect("/team", "/people", "manual").await;
    let csv = "Old address,New address,Type\n/team,/about/team,302\n\n/old-blog/*,/blog/*\n/,/home\n\"/price, list\",/prices,301\n/admin/x,/y\n";

    let imported = app
        .post("/admin/redirects/import")
        .acting_as(&editor)
        .from("/admin/redirects")
        .attach("csv", Attachment::from_data(csv.as_bytes().to_vec(), "redirects.csv"))
        .await;
    imported.assert_redirect_to("/admin/redirects");
    assert_eq!(
        imported.session("redirect_import_summary").unwrap(),
        &json!({
            "added": 2,
            "updated": 1,
            "skipped": [
                { "row": 5, "from": "/", "reason": "The homepage cannot be redirected." },
                { "row": 7, "from": "/admin/x", "reason": "This address belongs to the admin and cannot be redirected." },
            ],
        })
    );
    assert_eq!(
        targets().await,
        vec![
            ("/old-blog/*".to_owned(), "/blog/*".to_owned(), 301),
            ("/price, list".to_owned(), "/prices".to_owned(), 301),
            ("/team".to_owned(), "/about/team".to_owned(), 302),
        ]
    );
    assert_eq!(
        Redirect::query()
            .filter(Redirect::origin.eq("import"))
            .count()
            .await
            .unwrap(),
        3
    );
    assert_eq!(
        Activity::query().first().await.unwrap().unwrap().properties,
        Some(json!({ "added": 2, "updated": 1 }))
    );

    app.post("/admin/redirects/import")
        .acting_as(&editor)
        .from("/admin/redirects")
        .attach("csv", Attachment::from_data(b"/a,/b".to_vec(), "redirects.xlsx"))
        .await
        .assert_invalid_messages(&[("csv", "Choose a CSV file.")]);
}

#[test]
fn csv_rows_read_semicolons_quotes_and_a_byte_order_mark() {
    let rows = redirects::csv_rows("\u{feff}from;to\r\n /a ; \"/b;\"\"c\"\"\" ;302\r\n/d;/e;nope\n");

    assert_eq!(
        rows,
        vec![
            CsvRow {
                line: 2,
                from: "/a".to_owned(),
                to: "/b;\"c\"".to_owned(),
                status: Some(302),
            },
            CsvRow {
                line: 3,
                from: "/d".to_owned(),
                to: "/e".to_owned(),
                status: None,
            },
        ]
    );
}

#[laravel::test]
async fn an_import_needs_a_file_and_logs_nothing_when_nothing_changes(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;

    app.post("/admin/redirects/import")
        .acting_as(&editor)
        .from("/admin/redirects")
        .await
        .assert_invalid_messages(&[("csv", "Choose a CSV file.")]);

    let imported = app
        .post("/admin/redirects/import")
        .acting_as(&editor)
        .from("/admin/redirects")
        .attach("csv", Attachment::from_data(b"/,/home\n".to_vec(), "redirects.txt"))
        .await;
    imported.assert_redirect_to("/admin/redirects");
    assert_eq!(imported.session("redirect_import_summary").unwrap()["added"], json!(0));
    assert_eq!(Redirect::query().count().await.unwrap(), 0);
    assert_eq!(Activity::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn deleting_a_redirect_that_is_already_gone_logs_nothing(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;

    let response = app.delete("/admin/redirects/999999").acting_as(&editor).await;

    assert_eq!(response.session("toast").unwrap()["text"], "Redirect deleted.");
    assert_eq!(Activity::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn an_import_refuses_big_files_odd_text_and_too_many_rows(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let import = |contents: Vec<u8>| {
        app.post("/admin/redirects/import")
            .acting_as(&editor)
            .from("/admin/redirects")
            .attach("csv", Attachment::from_data(contents, "redirects.csv"))
    };

    import(vec![b' '; 2 * 1024 * 1024 + 1])
        .await
        .assert_invalid_messages(&[("csv", "The CSV file can be up to 2 MB.")]);
    import(vec![0xff, 0xfe, b'/', b'a'])
        .await
        .assert_invalid_messages(&[("csv", "Save the CSV file with UTF-8 text and try again.")]);
    let rows: String = (0..5001).map(|index| format!("/old-{index},/new\n")).collect();
    import(rows.into_bytes())
        .await
        .assert_invalid_messages(&[("csv", "Import up to 5,000 redirects at a time.")]);
    assert_eq!(Redirect::query().count().await.unwrap(), 0);
}
