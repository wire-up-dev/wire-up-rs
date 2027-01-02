use std::collections::{BTreeMap, BTreeSet};

use app::models::{Booking, Category, ErrorLog, Order, Page, Record, RecordType, Role, Submission, User, Webhook};
use laravel::db::Json;
use laravel::http::Method;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const STAFF: Option<&str> = None;

struct AdminRoute {
    method: &'static str,
    uri: &'static str,
    ability: Option<&'static str>,
}

const fn get(uri: &'static str, ability: Option<&'static str>) -> AdminRoute {
    AdminRoute {
        method: "GET",
        uri,
        ability,
    }
}

const fn write(method: &'static str, uri: &'static str, ability: Option<&'static str>) -> AdminRoute {
    AdminRoute { method, uri, ability }
}

const SETTINGS: Option<&str> = Some("settings.view");
const SETTINGS_EDIT: Option<&str> = Some("settings.edit");
const DEVELOPER: Option<&str> = Some("developer");

const ROUTES: &[AdminRoute] = &[
    get("/admin", STAFF),
    write("POST", "/admin/dashboard/dismiss-failed-jobs", DEVELOPER),
    get("/admin/search", STAFF),
    write("POST", "/admin/presence", STAFF),
    get("/admin/help", STAFF),
    get("/admin/analytics", STAFF),
    get("/admin/block-sources", STAFF),
    get("/admin/block-sources/{type}/{id}", STAFF),
    get("/admin/blocks/{block}", STAFF),
    write("POST", "/admin/media", STAFF),
    get("/admin/media", STAFF),
    get("/admin/media/lookup", STAFF),
    get("/admin/media/pexels", STAFF),
    write("POST", "/admin/media/pexels", STAFF),
    get("/admin/media/download", STAFF),
    write("POST", "/admin/media/usages", STAFF),
    write("POST", "/admin/media/delete", STAFF),
    write("PUT", "/admin/media/{media}", STAFF),
    get("/admin/media/{media}/file", STAFF),
    get("/admin/img/{options}/{*path}", STAFF),
    get("/admin/record-library", STAFF),
    get("/admin/account", STAFF),
    write("POST", "/admin/account", STAFF),
    get("/admin/account/password", STAFF),
    get("/admin/account/security", STAFF),
    get("/admin/account/appearance", STAFF),
    write("PUT", "/admin/account/appearance", STAFF),
    write("PUT", "/admin/account/shortcuts", STAFF),
    write("POST", "/admin/account/tokens", Some("mcp.use")),
    write("DELETE", "/admin/account/tokens/{token}", STAFF),
    get("/admin/users", Some("users.view")),
    write("POST", "/admin/users", Some("users.create")),
    get("/admin/users/{user}/edit", Some("users.edit")),
    write("PUT", "/admin/users/{user}", Some("users.edit")),
    write("POST", "/admin/users/{user}/toggle", Some("users.edit")),
    write("POST", "/admin/users/{user}/invitation", Some("users.edit")),
    write("POST", "/admin/users/{user}/two-factor/disable", Some("users.edit")),
    write("POST", "/admin/users/{user}/impersonate", Some("users.edit")),
    get("/admin/pages", Some("pages.view")),
    write("POST", "/admin/pages", Some("pages.create")),
    write("POST", "/admin/pages/bulk", Some("pages.edit")),
    get("/admin/pages/{page}/edit", Some("pages.edit")),
    get("/admin/pages/{page}/revisions", Some("pages.edit")),
    write("POST", "/admin/pages/{page}/preview", Some("pages.edit")),
    get("/admin/pages/{page}/preview/{token}", Some("pages.edit")),
    write("PUT", "/admin/pages/{page}", Some("pages.edit")),
    write("POST", "/admin/pages/{page}/duplicate", Some("pages.create")),
    write("DELETE", "/admin/pages/{page}", Some("pages.delete")),
    write("PUT", "/admin/pages/{page}/draft", Some("pages.edit")),
    write("DELETE", "/admin/pages/{page}/draft", Some("pages.edit")),
    write("PUT", "/admin/pages/{page}/autosave", Some("pages.edit")),
    write("DELETE", "/admin/pages/{page}/autosave", Some("pages.edit")),
    get("/admin/records/{record_type}", Some("records.news.view")),
    write("POST", "/admin/records/{record_type}", Some("records.news.create")),
    write("POST", "/admin/records/{record_type}/bulk", Some("records.news.edit")),
    get("/admin/records/{record_type}/export", Some("records.news.view")),
    get("/admin/records/{record_type}/{record}/edit", Some("records.news.edit")),
    get(
        "/admin/records/{record_type}/{record}/revisions",
        Some("records.news.edit"),
    ),
    write(
        "PUT",
        "/admin/records/{record_type}/{record}",
        Some("records.news.edit"),
    ),
    write(
        "POST",
        "/admin/records/{record_type}/{record}/preview",
        Some("records.news.edit"),
    ),
    get(
        "/admin/records/{record_type}/{record}/preview/{token}",
        Some("records.news.edit"),
    ),
    write(
        "POST",
        "/admin/records/{record_type}/{record}/duplicate",
        Some("records.news.create"),
    ),
    write(
        "DELETE",
        "/admin/records/{record_type}/{record}",
        Some("records.news.delete"),
    ),
    write(
        "POST",
        "/admin/records/{record_type}/{record}/restore",
        Some("records.news.delete"),
    ),
    write(
        "DELETE",
        "/admin/records/{record_type}/{record}/deleted",
        Some("records.news.delete"),
    ),
    write(
        "PUT",
        "/admin/records/{record_type}/{record}/draft",
        Some("records.news.edit"),
    ),
    write(
        "DELETE",
        "/admin/records/{record_type}/{record}/draft",
        Some("records.news.edit"),
    ),
    write(
        "PUT",
        "/admin/records/{record_type}/{record}/autosave",
        Some("records.news.edit"),
    ),
    write(
        "DELETE",
        "/admin/records/{record_type}/{record}/autosave",
        Some("records.news.edit"),
    ),
    get("/admin/categories", Some("categories.view")),
    write("POST", "/admin/categories", Some("categories.create")),
    get("/admin/categories/{category}/edit", Some("categories.edit")),
    write("PUT", "/admin/categories/{category}", Some("categories.edit")),
    write("DELETE", "/admin/categories/{category}", Some("categories.delete")),
    get("/admin/bookings", Some("bookings.view")),
    write("POST", "/admin/bookings", Some("bookings.edit")),
    get("/admin/bookings/taken", Some("bookings.edit")),
    get("/admin/bookings/{booking}", Some("bookings.view")),
    write("DELETE", "/admin/bookings/{booking}", Some("bookings.delete")),
    write("POST", "/admin/bookings/{booking}/cancel", Some("bookings.edit")),
    write("POST", "/admin/bookings/{booking}/move", Some("bookings.edit")),
    get("/admin/orders", Some("orders.view")),
    get("/admin/orders/export", Some("orders.view")),
    write("POST", "/admin/orders/bulk", Some("orders.edit")),
    get("/admin/orders/{order}", Some("orders.view")),
    write("POST", "/admin/orders/{order}/fulfil", Some("orders.edit")),
    write("POST", "/admin/orders/{order}/unfulfil", Some("orders.edit")),
    write("POST", "/admin/orders/{order}/cancel", Some("orders.edit")),
    write("POST", "/admin/orders/{order}/refund", Some("orders.edit")),
    get("/admin/inbox", Some("inbox.view")),
    get("/admin/inbox/export", Some("inbox.view")),
    write("POST", "/admin/inbox/bulk", Some("inbox.view")),
    get("/admin/inbox/{submission}", Some("inbox.view")),
    write("DELETE", "/admin/inbox/{submission}", Some("inbox.delete")),
    write("POST", "/admin/inbox/{submission}/read", Some("inbox.view")),
    write("POST", "/admin/inbox/{submission}/replied", Some("inbox.view")),
    write("POST", "/admin/inbox/{submission}/newsletter", Some("inbox.view")),
    get("/admin/redirects", SETTINGS),
    write("POST", "/admin/redirects", SETTINGS_EDIT),
    write("POST", "/admin/redirects/import", SETTINGS_EDIT),
    write("PUT", "/admin/redirects/{redirect}", SETTINGS_EDIT),
    write("DELETE", "/admin/redirects/{redirect}", SETTINGS_EDIT),
    write("DELETE", "/admin/redirects/not-found/{path}", SETTINGS_EDIT),
    get("/admin/settings", SETTINGS),
    get("/admin/settings/general", SETTINGS),
    write("PUT", "/admin/settings/general", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/page-cache", SETTINGS_EDIT),
    get("/admin/settings/bookings", SETTINGS),
    write("PUT", "/admin/settings/bookings", SETTINGS_EDIT),
    write("POST", "/admin/settings/bookings/feed", SETTINGS_EDIT),
    get("/admin/settings/shop", SETTINGS),
    write("PUT", "/admin/settings/shop", SETTINGS_EDIT),
    get("/admin/settings/identity", SETTINGS),
    write("PUT", "/admin/settings/identity", SETTINGS_EDIT),
    get("/admin/settings/social", SETTINGS),
    write("PUT", "/admin/settings/social", SETTINGS_EDIT),
    get("/admin/settings/cookie-consent", SETTINGS),
    write("PUT", "/admin/settings/cookie-consent", SETTINGS_EDIT),
    get("/admin/settings/design", SETTINGS),
    write("PUT", "/admin/settings/design", SETTINGS_EDIT),
    write("POST", "/admin/settings/design/preview", SETTINGS),
    get("/admin/settings/design/preview/{shown}", SETTINGS),
    get("/admin/settings/menus", SETTINGS),
    write("PUT", "/admin/settings/menus", SETTINGS_EDIT),
    get("/admin/settings/content-types", SETTINGS),
    write("PUT", "/admin/settings/content-types", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/content-types/{content_type}", SETTINGS_EDIT),
    get("/admin/settings/translations", SETTINGS),
    write("PUT", "/admin/settings/translations", SETTINGS_EDIT),
    get("/admin/settings/integrations", SETTINGS),
    write("PUT", "/admin/settings/integrations/mail", SETTINGS_EDIT),
    write("POST", "/admin/settings/integrations/mail/test", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/integrations/mail", SETTINGS_EDIT),
    write("PUT", "/admin/settings/integrations/stripe", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/integrations/stripe", SETTINGS_EDIT),
    write("PUT", "/admin/settings/integrations/pexels", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/integrations/pexels", SETTINGS_EDIT),
    write("PUT", "/admin/settings/integrations/google-analytics", SETTINGS_EDIT),
    write(
        "POST",
        "/admin/settings/integrations/google-analytics/test",
        SETTINGS_EDIT,
    ),
    write("DELETE", "/admin/settings/integrations/google-analytics", SETTINGS_EDIT),
    write("PUT", "/admin/settings/integrations/google-maps", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/integrations/google-maps", SETTINGS_EDIT),
    write("PUT", "/admin/settings/integrations/slack", SETTINGS_EDIT),
    write("POST", "/admin/settings/integrations/slack/test", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/integrations/slack", SETTINGS_EDIT),
    write("PUT", "/admin/settings/integrations/turnstile", SETTINGS_EDIT),
    write("POST", "/admin/settings/integrations/turnstile/test", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/integrations/turnstile", SETTINGS_EDIT),
    write("PUT", "/admin/settings/integrations/newsletter", SETTINGS_EDIT),
    write("POST", "/admin/settings/integrations/newsletter/test", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/integrations/newsletter", SETTINGS_EDIT),
    write("PUT", "/admin/settings/custom-code", SETTINGS_EDIT),
    get("/admin/settings/webhooks", SETTINGS),
    write("POST", "/admin/settings/webhooks", SETTINGS_EDIT),
    write("PUT", "/admin/settings/webhooks/{webhook}", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/webhooks/{webhook}", SETTINGS_EDIT),
    write("POST", "/admin/settings/webhooks/{webhook}/toggle", SETTINGS_EDIT),
    write("POST", "/admin/settings/webhooks/{webhook}/secret", SETTINGS_EDIT),
    write("POST", "/admin/settings/webhooks/{webhook}/test", SETTINGS_EDIT),
    get("/admin/settings/webhooks/{webhook}/deliveries", SETTINGS),
    write(
        "POST",
        "/admin/settings/webhook-deliveries/{delivery}/redeliver",
        SETTINGS_EDIT,
    ),
    get("/admin/settings/updates", SETTINGS),
    write("POST", "/admin/settings/updates/check", SETTINGS_EDIT),
    write("POST", "/admin/settings/updates/run", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/updates/state", SETTINGS_EDIT),
    write("PUT", "/admin/settings/updates/auto", SETTINGS_EDIT),
    get("/admin/settings/backups", SETTINGS),
    write("PUT", "/admin/settings/backups", SETTINGS_EDIT),
    write("POST", "/admin/settings/backups/run", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/backups/state", SETTINGS_EDIT),
    write("PUT", "/admin/settings/backups/offsite", SETTINGS_EDIT),
    write("POST", "/admin/settings/backups/offsite/test", SETTINGS_EDIT),
    write("POST", "/admin/settings/backups/offsite/retry", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/backups/offsite/state", SETTINGS_EDIT),
    get("/admin/settings/backups/offsite/{file}/download", SETTINGS_EDIT),
    get("/admin/settings/backups/{file}/download", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/backups/{file}", SETTINGS_EDIT),
    get("/admin/settings/export-import", SETTINGS),
    get("/admin/settings/export-import/download", SETTINGS_EDIT),
    write("POST", "/admin/settings/export-import/inspect", SETTINGS_EDIT),
    write("POST", "/admin/settings/export-import/import", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/export-import/inspection", SETTINGS_EDIT),
    write("DELETE", "/admin/settings/export-import/state", SETTINGS_EDIT),
    get("/admin/settings/roles", Some("roles.view")),
    write("PUT", "/admin/settings/roles", Some("roles.edit")),
    get("/admin/settings/activity", Some("activity.view")),
    get("/admin/settings/developer", DEVELOPER),
    write("PUT", "/admin/settings/developer", DEVELOPER),
    write("DELETE", "/admin/settings/developer/slack", DEVELOPER),
    write("POST", "/admin/settings/developer/test", DEVELOPER),
    get("/admin/settings/monitoring", DEVELOPER),
    write("PUT", "/admin/settings/monitoring/sentry", DEVELOPER),
    write("DELETE", "/admin/settings/monitoring/sentry", DEVELOPER),
    write("POST", "/admin/settings/monitoring/sentry/test", DEVELOPER),
    get("/admin/settings/remote-mcp", DEVELOPER),
    get("/admin/settings/errors", DEVELOPER),
    write("POST", "/admin/settings/errors/bulk", DEVELOPER),
    write("POST", "/admin/settings/errors/{error}/resolve", DEVELOPER),
    write("POST", "/admin/settings/errors/{error}/reopen", DEVELOPER),
    write("DELETE", "/admin/settings/errors/{error}", DEVELOPER),
];

async fn role(key: &str, abilities: &[&str]) -> Role {
    create!(Role::factory() {
        key: key,
        name: key,
        abilities: Json(abilities.iter().map(|ability| (*ability).to_owned()).collect::<Vec<_>>()),
    })
    .await
    .unwrap()
}

async fn user_with(role: &Role) -> User {
    create!(User::factory().role(role) { password: "password", active: true })
        .await
        .unwrap()
}

async fn holder_of(ability: &str) -> User {
    if ability == "developer" {
        return user_with(&Role::preset("developer").await.unwrap()).await;
    }

    user_with(&role(&ability.replace('.', "-"), &[ability]).await).await
}

fn method(name: &str) -> Method {
    name.parse().unwrap()
}

fn body(route: &AdminRoute, role_id: i64) -> Value {
    match route.uri {
        "/admin/users" | "/admin/users/{user}" => {
            json!({ "name": "Nia", "email": "nia@example.com", "role_id": role_id })
        }
        "/admin/account/tokens" => json!({ "name": "Laptop", "access": "read", "days": 30, "password": "password" }),
        "/admin/account" => json!({ "name": "Nia", "email": "nia@example.com" }),
        "/admin/account/appearance" => json!({ "appearance": "dark" }),
        "/admin/account/shortcuts" => json!({ "single_key_shortcuts": false }),
        "/admin/categories" => json!({ "name": "News" }),
        "/admin/redirects" | "/admin/redirects/{redirect}" => {
            json!({ "from": "/old", "to": "/new", "status_code": 301 })
        }
        "/admin/pages" | "/admin/pages/{page}/duplicate" => json!({ "title": "Copy" }),
        "/admin/pages/bulk" | "/admin/records/{record_type}/bulk" => json!({ "action": "publish", "ids": [] }),
        "/admin/orders/bulk" => json!({ "action": "fulfil", "ids": [] }),
        "/admin/inbox/bulk" => json!({ "action": "read", "ids": [] }),
        "/admin/settings/errors/bulk" => json!({ "action": "resolve", "ids": [] }),
        "/admin/records/{record_type}" | "/admin/records/{record_type}/{record}/duplicate" => {
            json!({ "title": "Copy" })
        }
        _ => json!({}),
    }
}

struct Fixtures {
    member: User,
    member_role: Role,
    page: Page,
    record: Record,
    category: Category,
    submission: Submission,
    webhook: Webhook,
    error: ErrorLog,
    booking: Booking,
    order: Order,
}

impl Fixtures {
    async fn new() -> Self {
        let news = RecordType::factory()
            .state(|record_type, _| record_type.key("news".to_owned()).slug_prefix("news".to_owned()))
            .create()
            .await
            .unwrap();
        let record = create!(Record::factory() { record_type_id: news.id }).await.unwrap();
        let member_role = Role::preset("member").await.unwrap();
        let member = user_with(&member_role).await;
        let page = Page::factory().create().await.unwrap();
        let category = Category::factory().create().await.unwrap();
        let submission = Submission::factory().create().await.unwrap();
        let webhook = Webhook::factory().create().await.unwrap();
        let error = ErrorLog::factory().create().await.unwrap();
        let booking = Booking::factory().create().await.unwrap();
        let order = Order::factory().create().await.unwrap();

        Self {
            member,
            member_role,
            page,
            record,
            category,
            submission,
            webhook,
            error,
            booking,
            order,
        }
    }

    fn path(&self, uri: &str) -> String {
        uri.replace("{user}", &self.member.id.to_string())
            .replace("{token}", "1")
            .replace("{page}", &self.page.id.to_string())
            .replace("{type}", "page")
            .replace("{id}", &self.page.id.to_string())
            .replace("{block}", "1")
            .replace("{media}", "1")
            .replace("{redirect}", "1")
            .replace("{category}", &self.category.id.to_string())
            .replace("{content_type}", &self.record.record_type_id.to_string())
            .replace("{path}", "1")
            .replace("{options}", "w=50")
            .replace("{*path}", "media/missing.jpg")
            .replace("{record_type}", "news")
            .replace("{record}", &self.record.id.to_string())
            .replace("{submission}", &self.submission.id.to_string())
            .replace("{webhook}", &self.webhook.id.to_string())
            .replace("{delivery}", "1")
            .replace("{error}", &self.error.id.to_string())
            .replace("{booking}", &self.booking.id.to_string())
            .replace("{order}", &self.order.id.to_string())
            .replace("{file}", "backup-2026-01-01-000000-manual.zip")
    }
}

#[laravel::test]
async fn every_admin_route_is_listed_here(app: Application) {
    let registered: BTreeSet<(String, String)> = app
        .routes()
        .iter()
        .filter(|route| route.uri == "/admin" || route.uri.starts_with("/admin/"))
        .flat_map(|route| {
            route
                .methods
                .iter()
                .filter(|method| *method != "HEAD")
                .map(|method| (method.clone(), route.uri.clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    let listed: BTreeSet<(String, String)> = ROUTES
        .iter()
        .map(|route| (route.method.to_owned(), route.uri.to_owned()))
        .collect();

    assert_eq!(registered, listed);
}

#[laravel::test]
async fn guests_and_members_never_reach_the_admin(app: Application) {
    let fixtures = Fixtures::new().await;

    for route in ROUTES {
        let path = fixtures.path(route.uri);
        let body = body(route, fixtures.member_role.id);

        app.request(method(route.method), &path)
            .json(body.clone())
            .await
            .assert_redirect_to("/login");
        if route.method != "GET" {
            app.request(method(route.method), &path)
                .header("x-inertia", "true")
                .json(body.clone())
                .await
                .assert_status(401)
                .assert_header_missing("x-inertia");
        }
        app.request(method(route.method), &path)
            .json(body)
            .acting_as(&fixtures.member)
            .await
            .assert_redirect_to("/");
    }
}

#[laravel::test]
async fn staff_without_the_ability_are_forbidden(app: Application) {
    let fixtures = Fixtures::new().await;
    let limited = user_with(&role("limited", &["media.view"]).await).await;

    for route in ROUTES.iter().filter(|route| route.ability.is_some()) {
        let response = app
            .request(method(route.method), fixtures.path(route.uri))
            .json(body(route, fixtures.member_role.id))
            .acting_as(&limited)
            .await;

        assert_eq!(response.status(), 403, "{} {}", route.method, route.uri);
    }
}

#[laravel::test]
async fn staff_with_the_ability_open_each_page(app: Application) {
    let fixtures = Fixtures::new().await;
    let mut holders = BTreeMap::new();

    for route in ROUTES.iter().filter(|route| route.method == "GET") {
        let Some(ability) = route.ability else {
            continue;
        };
        if !holders.contains_key(ability) {
            holders.insert(ability, holder_of(ability).await);
        }
        let response = app.get(fixtures.path(route.uri)).acting_as(&holders[ability]).await;
        let expected = match route.uri {
            "/admin/settings" => 302,
            "/admin/pages/{page}/preview/{token}"
            | "/admin/records/{record_type}/{record}/preview/{token}"
            | "/admin/settings/design/preview/{shown}"
            | "/admin/media/{media}/file"
            | "/admin/img/{options}/{*path}"
            | "/admin/media/download"
            | "/admin/settings/backups/{file}/download"
            | "/admin/settings/backups/offsite/{file}/download" => 404,
            _ => 200,
        };

        assert_eq!(response.status(), expected, "GET {} as {ability}", route.uri);
    }
}

#[laravel::test]
async fn placeholder_pages_show_their_title_and_settings_tabs(app: Application) {
    let owner = user_with(&Role::preset("owner").await.unwrap()).await;

    app.get("/admin/settings")
        .acting_as(&owner)
        .await
        .assert_redirect_to("/admin/settings/general");
    let developer = user_with(&Role::preset("developer").await.unwrap()).await;
    app.get("/admin/settings/remote-mcp")
        .acting_as(&developer)
        .await
        .assert_inertia()
        .component("Placeholder")
        .equals("title", "Remote MCP")
        .equals("settings", true);
    app.get("/admin/records/missing")
        .acting_as(&owner)
        .await
        .assert_not_found();
}
