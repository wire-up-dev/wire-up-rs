use laravel::auth::Auth;
use laravel::db::{Builder, Condition};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::{bookings_admin, help, inbox, orders_admin, users};
use crate::localization::{t, t_with};
use crate::models::behaviours::Content;
use crate::models::{Booking, HasPublishing, HasTranslations, Order, Page, Record, RecordType, Submission, User};
use crate::services::admin_shell::{self, Access, settings_sections};
use crate::services::bookings::BookingSettings;
use crate::services::categories;
use crate::services::search_words::{Closeness, closeness, contained_in, every_word};
use crate::services::site_search_query::matching_search;
use crate::services::site_settings::SiteSettings;
use crate::services::viewer_clock;

const PER_GROUP: u64 = 5;
const SUMMARY_LENGTH: usize = 80;
const HELP_ANSWERS: usize = 3;

#[laravel::query]
pub struct SearchQuery {
    #[default]
    q: String,
}

struct Place {
    label: String,
    description: String,
    icon: &'static str,
    keywords: &'static str,
    url: String,
    allowed: bool,
}

fn group(heading: String, items: Vec<Value>) -> Option<Value> {
    (!items.is_empty()).then(|| json!({ "heading": heading, "items": items }))
}

fn result(label: String, description: String, icon: &str, url: String) -> Value {
    json!({ "label": label, "description": description, "icon": icon, "url": url })
}

fn closeness_of(item: &Value, term: &str) -> Closeness {
    closeness(item["label"].as_str().unwrap_or_default(), term)
}

fn has_exact_match(group: &Value, term: &str) -> bool {
    group["items"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| closeness_of(item, term) == Closeness::Exact))
}

async fn closest_titles<T: HasTranslations>(
    query: Builder<T>,
    matching: Condition,
    term: &str,
) -> laravel::Result<Vec<T>> {
    let starting = query.clone().filter(T::translation_starts_with("title", term));
    let mut found = T::order_by_translation(starting, "title", false)
        .limit(PER_GROUP)
        .get()
        .await?;
    let left = PER_GROUP.saturating_sub(found.len() as u64);

    if left > 0 {
        let ids: Vec<i64> = found.iter().map(Content::key).collect();
        found.extend(
            query
                .filter(matching & T::key_column().is_not_in(ids))
                .limit(left)
                .get()
                .await?,
        );
    }

    Ok(found)
}

async fn status_label(live: bool) -> String {
    t(if live { "Published" } else { "Draft" }).await
}

async fn title_or_untitled(title: String) -> String {
    if title.is_empty() { t("Untitled").await } else { title }
}

async fn pages(term: &str) -> laravel::Result<Vec<Value>> {
    let mut items = Vec::new();

    let matching = every_word(term, |word| Page::translation_like("title", word));

    for page in closest_titles(Page::query(), matching, term).await? {
        items.push(result(
            title_or_untitled(page.translation("title").await?).await,
            status_label(page.is_live_in_locale(None).await?).await,
            "document",
            format!("/admin/pages/{}/edit", page.id),
        ));
    }

    Ok(items)
}

async fn records(record_type: &RecordType, term: &str) -> laravel::Result<Vec<Value>> {
    let mut items = Vec::new();

    let of_type = Record::query().filter(Record::record_type_id.eq(record_type.id));

    for record in closest_titles(of_type, matching_search(term, record_type), term).await? {
        items.push(result(
            title_or_untitled(record.translation("title").await?).await,
            status_label(record.is_live_in_locale(None).await?).await,
            "rectangle-stack",
            format!("/admin/records/{}/{}/edit", record_type.key, record.id),
        ));
    }

    Ok(items)
}

async fn people(term: &str) -> laravel::Result<Vec<Value>> {
    Ok(User::query()
        .filter(users::matching(term))
        .order_by(User::name)
        .limit(PER_GROUP)
        .get()
        .await?
        .into_iter()
        .map(|user| {
            let label = if user.name.is_empty() {
                user.email.clone()
            } else {
                user.name.clone()
            };
            result(
                label,
                user.email.clone(),
                "user",
                format!("/admin/users/{}/edit", user.id),
            )
        })
        .collect())
}

async fn categories_matching(term: &str) -> laravel::Result<Vec<Value>> {
    let label = t("Category").await;
    let mut items = Vec::new();

    for (id, name) in categories::matching(term, PER_GROUP).await? {
        items.push(result(
            title_or_untitled(name).await,
            label.clone(),
            "tag",
            format!("/admin/categories/{id}/edit"),
        ));
    }

    Ok(items)
}

async fn bookings_matching(term: &str) -> laravel::Result<Vec<Value>> {
    let settings = SiteSettings::current().await?;
    let zone = BookingSettings(&settings).timezone();
    let mut results = Vec::new();

    for booking in Booking::query()
        .filter(bookings_admin::matching(term))
        .order_by(Booking::starts_at.desc())
        .limit(PER_GROUP)
        .get()
        .await?
    {
        results.push(result(
            booking.label(),
            viewer_clock::booked(booking.starts_at, &zone),
            "calendar-days",
            format!("/admin/bookings/{}", booking.id),
        ));
    }

    Ok(results)
}

async fn orders_matching(term: &str) -> laravel::Result<Vec<Value>> {
    let mut results = Vec::new();

    for order in Order::query()
        .filter(orders_admin::matching(term))
        .order_by(Order::created_at.desc())
        .limit(PER_GROUP)
        .get()
        .await?
    {
        let customer = [&order.name, &order.email]
            .into_iter()
            .flatten()
            .find(|value| !value.is_empty());
        let status = t(order.status.label()).await;

        results.push(result(
            order.reference.clone(),
            customer.map_or_else(|| status.clone(), |customer| format!("{customer} · {status}")),
            "shopping-bag",
            format!("/admin/orders/{}", order.id),
        ));
    }

    Ok(results)
}

async fn messages_matching(term: &str) -> laravel::Result<Vec<Value>> {
    Ok(Submission::query()
        .filter(inbox::matching(term))
        .order_by(Submission::created_at.desc())
        .limit(PER_GROUP)
        .get()
        .await?
        .into_iter()
        .map(|message| {
            result(
                inbox::label(&message),
                [viewer_clock::shown(message.created_at), message.summary(SUMMARY_LENGTH)]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                "inbox",
                format!("/admin/inbox/{}", message.id),
            )
        })
        .collect())
}

async fn places(access: &Access, record_types: &[RecordType]) -> laravel::Result<Vec<Place>> {
    let content = t("Content").await;
    let settings = t("Settings").await;
    let account = t("Account").await;
    let can_settings = access.can("settings.view");
    let place = |label: String, description: &str, icon, keywords, url: &str, allowed| Place {
        label,
        description: description.to_owned(),
        icon,
        keywords,
        url: url.to_owned(),
        allowed,
    };

    let mut places = vec![
        place(
            t("Dashboard").await,
            "",
            "squares-2x2",
            "home overview start",
            "/admin",
            true,
        ),
        place(
            t("Analytics").await,
            "",
            "chart-bar",
            "stats reports visitors traffic",
            "/admin/analytics",
            true,
        ),
        place(
            t("Inbox").await,
            "",
            "inbox",
            "messages contact form submissions enquiries",
            "/admin/inbox",
            access.can("inbox.view") && Submission::inbox_in_use().await?,
        ),
        place(
            t("Pages").await,
            &content,
            "cursor-arrow-ripple",
            "content blocks",
            "/admin/pages",
            access.can("pages.view"),
        ),
    ];
    for record_type in record_types {
        places.push(Place {
            label: record_type.display_name().await?,
            description: content.clone(),
            icon: "rectangle-stack",
            keywords: "records content",
            url: format!("/admin/records/{}", record_type.key),
            allowed: access.can(&format!("records.{}.view", record_type.key)),
        });
    }
    places.extend([
        place(
            t("Categories").await,
            &content,
            "tag",
            "taxonomy grouping tags",
            "/admin/categories",
            access.can("categories.view"),
        ),
        place(
            t("Orders").await,
            "",
            "shopping-bag",
            "shop sales purchases checkout customers",
            "/admin/orders",
            access.can("orders.view") && admin_shell::orders_in_use().await?,
        ),
        place(
            t("Bookings").await,
            "",
            "calendar-days",
            "appointments sessions calendar schedule clients",
            "/admin/bookings",
            access.can("bookings.view") && admin_shell::bookings_in_use().await?,
        ),
        place(
            t("Redirects").await,
            "",
            "arrow-uturn-right",
            "redirect 301 302 old address moved url broken links not found 404",
            "/admin/redirects",
            can_settings,
        ),
        place(
            t("Users").await,
            "",
            "user",
            "accounts members staff people",
            "/admin/users",
            access.can("users.view"),
        ),
        place(
            t("Roles").await,
            &settings,
            "shield-check",
            "permissions abilities access",
            "/admin/settings/roles",
            access.can("roles.view"),
        ),
        place(
            t("Activity log").await,
            &settings,
            "clock",
            "audit history who changed sign-ins logins events",
            "/admin/settings/activity",
            access.can("activity.view"),
        ),
    ]);

    let keywords = [
        (
            "/admin/settings/general",
            "homepage languages currency contact email registration",
        ),
        ("/admin/settings/content-types", "records blueprint fields presets"),
        (
            "/admin/settings/identity",
            "title tagline favicon share image seo noindex",
        ),
        (
            "/admin/settings/design",
            "theme colors colours fonts logo appearance css width",
        ),
        ("/admin/settings/menus", "navigation header footer sidebar links"),
        ("/admin/settings/translations", "languages locales interface strings"),
        ("/admin/settings/social", "facebook instagram youtube linkedin x links"),
        ("/admin/settings/cookie-consent", "cookies consent banner gdpr privacy"),
        (
            "/admin/settings/integrations",
            "stripe payments slack email smtp pexels analytics maps assistant api keys turnstile captcha",
        ),
        (
            "/admin/settings/webhooks",
            "zapier make n8n crm automation integrations hooks",
        ),
        ("/admin/settings/shop", "shipping countries rates tax stripe checkout"),
        (
            "/admin/settings/bookings",
            "bookings hours weekly opening schedule calendar feed time zone timezone notice closed days holidays vacation time off",
        ),
        ("/admin/settings/updates", "version upgrade release changelog"),
        (
            "/admin/settings/backups",
            "backup restore download schedule automatic disk",
        ),
        ("/admin/settings/export-import", "bundle migrate transfer move"),
        (
            "/admin/settings/developer",
            "error reports exceptions bugs crashes logs slack email",
        ),
        (
            "/admin/settings/monitoring",
            "sentry nightwatch monitoring performance traces apm errors",
        ),
        ("/admin/settings/remote-mcp", "mcp remote tokens claude agents"),
        (
            "/admin/settings/errors",
            "errors exceptions bugs crashes resolved unresolved",
        ),
    ];
    for section in settings_sections(access).await? {
        for (label, href) in section.tabs {
            let Some((_, words)) = keywords.iter().find(|(path, _)| *path == href) else {
                continue;
            };
            let developer = section.key == "developer";
            places.push(place(
                label,
                &settings,
                if developer { "code-bracket" } else { "cog-6-tooth" },
                words,
                href,
                if developer { access.developer() } else { can_settings },
            ));
        }
    }

    places.extend([
        place(
            t("Your profile").await,
            &account,
            "user-circle",
            "name email avatar photo",
            "/admin/account",
            true,
        ),
        place(
            t("Your password").await,
            &account,
            "key",
            "change password security",
            "/admin/account/password",
            true,
        ),
        place(
            t("Two-factor authentication").await,
            &account,
            "lock-closed",
            "security 2fa authenticator recovery codes passkeys",
            "/admin/account/security",
            true,
        ),
        place(
            t("Help").await,
            "",
            "question-mark-circle",
            "docs documentation guide support faq",
            "/admin/help",
            true,
        ),
        place(
            t("Appearance").await,
            &account,
            "swatch",
            "dark light theme mode keyboard shortcuts",
            "/admin/account/appearance",
            true,
        ),
    ]);

    Ok(places)
}

async fn actions(access: &Access, record_types: &[RecordType]) -> laravel::Result<Vec<Place>> {
    let description = t("Action").await;
    let action = |label: String, icon, keywords, url: String, allowed| Place {
        label,
        description: description.clone(),
        icon,
        keywords,
        url,
        allowed,
    };
    let mut actions = vec![action(
        t("New page").await,
        "plus",
        "add create page",
        "/admin/pages#add-new".to_owned(),
        access.can("pages.create"),
    )];
    for record_type in record_types {
        let item_name = record_type.item_name().await?;
        actions.push(action(
            t_with("New :name", &[("name", &item_name)]).await,
            "plus",
            "add create record",
            format!("/admin/records/{}#add-new", record_type.key),
            access.can(&format!("records.{}.create", record_type.key)),
        ));
    }
    actions.extend([
        action(
            t("New user").await,
            "user-plus",
            "add invite create user",
            "/admin/users#add-new".to_owned(),
            access.can("users.create"),
        ),
        action(
            t("Upload media").await,
            "arrow-up-tray",
            "add image file photo media library",
            "#media".to_owned(),
            true,
        ),
        action(
            t("Switch light or dark mode").await,
            "moon",
            "appearance theme dark light",
            "#appearance".to_owned(),
            true,
        ),
    ]);

    Ok(actions)
}

pub async fn search(auth: Auth<User>, Query(query): Query<SearchQuery>) -> laravel::Result<Json<Value>> {
    let user = auth.user().await?.ok_or_else(|| laravel::abort(403))?;
    let access = Access::of(&user).await?;
    let term = query.q.trim().to_owned();
    let record_types = RecordType::query().order_by(RecordType::position).get().await?;
    let mut groups = Vec::new();

    if !term.is_empty() {
        if access.can("pages.view") {
            groups.extend(group(t("Pages").await, pages(&term).await?));
        }
        for record_type in &record_types {
            if access.can(&format!("records.{}.view", record_type.key)) {
                groups.extend(group(
                    record_type.display_name().await?,
                    records(record_type, &term).await?,
                ));
            }
        }
        if access.can("categories.view") {
            groups.extend(group(t("Categories").await, categories_matching(&term).await?));
        }
        if access.can("bookings.view") {
            groups.extend(group(t("Bookings").await, bookings_matching(&term).await?));
        }
        if access.can("orders.view") {
            groups.extend(group(t("Orders").await, orders_matching(&term).await?));
        }
        if access.can("inbox.view") {
            groups.extend(group(t("Inbox").await, messages_matching(&term).await?));
        }
        if access.can("users.view") {
            groups.extend(group(t("Users").await, people(&term).await?));
        }
    }

    let matching = |places: Vec<Place>| -> Vec<Value> {
        places
            .into_iter()
            .filter(|place| place.allowed)
            .filter(|place| {
                contained_in(
                    &format!("{} {} {}", place.label, place.description, place.keywords),
                    &term,
                )
            })
            .map(|place| result(place.label, place.description, place.icon, place.url))
            .collect()
    };
    groups.extend(group(
        t("Actions").await,
        matching(actions(&access, &record_types).await?),
    ));
    groups.extend(group(t("Go to").await, matching(places(&access, &record_types).await?)));

    if !term.is_empty() {
        for items in groups.iter_mut().filter_map(|group| group["items"].as_array_mut()) {
            items.sort_by_key(|item| closeness_of(item, &term));
        }
        groups.sort_by_key(|group| !has_exact_match(group, &term));

        let answers = help::matching(&term, HELP_ANSWERS)
            .await
            .into_iter()
            .map(|(question, url)| result(question, String::new(), "question-mark-circle", url))
            .collect();
        groups.extend(group(t("Help").await, answers));
    }

    Ok(Json(json!({ "groups": groups })))
}
