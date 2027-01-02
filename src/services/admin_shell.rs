use serde_json::{Value, json};

use crate::localization::t;
use crate::models::{Booking, ErrorLog, Order, RecordType, Role, Submission, User};
use crate::services::bookings;
use crate::services::shop;
use crate::services::site_settings::SiteSettings;
use crate::services::stripe;

pub struct Access {
    role: Option<Role>,
}

impl Access {
    pub async fn of(user: &User) -> laravel::Result<Self> {
        Ok(Self {
            role: user.assigned_role().await?,
        })
    }

    pub fn can(&self, ability: &str) -> bool {
        self.role
            .as_ref()
            .is_some_and(|role| role.bypass || (ability.contains('.') && role.has_ability(ability)))
    }

    pub fn developer(&self) -> bool {
        self.role.as_ref().is_some_and(Role::is_developer)
    }
}

pub struct Section {
    pub key: &'static str,
    pub label: String,
    pub tabs: Vec<(String, &'static str)>,
}

pub async fn bookings_in_use() -> laravel::Result<bool> {
    Ok(bookings::is_open().await? || Booking::has_any().await?)
}

pub async fn orders_in_use() -> laravel::Result<bool> {
    Ok(stripe::configured(&SiteSettings::current().await?) || Order::has_any().await?)
}

pub async fn settings_sections(access: &Access) -> laravel::Result<Vec<Section>> {
    let mut team = Vec::new();
    if access.can("roles.view") {
        team.push((t("Roles").await, "/admin/settings/roles"));
    }
    if access.can("activity.view") {
        team.push((t("Activity log").await, "/admin/settings/activity"));
    }

    let developer = if access.developer() {
        vec![
            (t("Error reports").await, "/admin/settings/developer"),
            (t("Monitoring").await, "/admin/settings/monitoring"),
            (t("Remote MCP").await, "/admin/settings/remote-mcp"),
            (t("Error log").await, "/admin/settings/errors"),
        ]
    } else {
        Vec::new()
    };

    let availability = if bookings::is_open().await? {
        vec![(t("Availability").await, "/admin/settings/bookings")]
    } else {
        Vec::new()
    };

    let mut integrations = vec![
        (t("Integrations").await, "/admin/settings/integrations"),
        (t("Webhooks").await, "/admin/settings/webhooks"),
    ];
    if stripe::configured(&SiteSettings::current().await?) || shop::has_products().await? {
        integrations.push((t("Shop").await, "/admin/settings/shop"));
    }

    let sections = vec![
        Section {
            key: "site",
            label: t("Site").await,
            tabs: vec![
                (t("General").await, "/admin/settings/general"),
                (t("Identity").await, "/admin/settings/identity"),
                (t("Social").await, "/admin/settings/social"),
                (t("Cookie consent").await, "/admin/settings/cookie-consent"),
            ],
        },
        Section {
            key: "design",
            label: t("Design").await,
            tabs: vec![
                (t("Design").await, "/admin/settings/design"),
                (t("Menus").await, "/admin/settings/menus"),
            ],
        },
        Section {
            key: "content",
            label: t("Content").await,
            tabs: vec![
                (t("Content types").await, "/admin/settings/content-types"),
                (t("Translations").await, "/admin/settings/translations"),
            ],
        },
        Section {
            key: "bookings",
            label: t("Availability").await,
            tabs: availability,
        },
        Section {
            key: "integrations",
            label: t("Integrations").await,
            tabs: integrations,
        },
        Section {
            key: "team",
            label: match team.as_slice() {
                [(only, _)] => only.clone(),
                _ => t("Team").await,
            },
            tabs: team,
        },
        Section {
            key: "system",
            label: t("System").await,
            tabs: vec![
                (t("Updates").await, "/admin/settings/updates"),
                (t("Backups").await, "/admin/settings/backups"),
                (t("Export / Import").await, "/admin/settings/export-import"),
            ],
        },
        Section {
            key: "developer",
            label: t("Developer").await,
            tabs: developer,
        },
    ];

    Ok(sections
        .into_iter()
        .filter(|section| !section.tabs.is_empty())
        .collect())
}

async fn item(group: Option<&str>, label: &str, icon: &str, href: &str) -> Value {
    json!({ "group": group, "label": t(label).await, "icon": icon, "href": href, "badge": null })
}

pub async fn navigation(user: &User, photo_url: Option<String>) -> laravel::Result<Value> {
    let access = Access::of(user).await?;
    let mut items = vec![item(None, "Dashboard", "squares-2x2", "/admin").await];

    items.push(item(None, "Analytics", "chart-bar", "/admin/analytics").await);

    if access.can("pages.view") {
        items.push(item(Some("content"), "Pages", "cursor-arrow-ripple", "/admin/pages").await);
    }
    for record_type in RecordType::query().order_by(RecordType::position).get().await? {
        if access.can(&format!("records.{}.view", record_type.key)) {
            items.push(json!({
                "group": "content",
                "label": record_type.display_name().await?,
                "icon": record_type.shown_icon(),
                "href": format!("/admin/records/{}", record_type.key),
                "badge": null,
            }));
        }
    }
    if access.can("categories.view") {
        items.push(item(Some("content"), "Categories", "tag", "/admin/categories").await);
    }
    items.push(json!({ "group": "content", "label": t("Media").await, "icon": "photo", "href": null, "action": "media", "badge": null }));

    if access.can("inbox.view") && Submission::inbox_in_use().await? {
        let unread = Submission::unread_count().await?;
        let mut inbox_item = item(Some("customers"), "Inbox", "inbox", "/admin/inbox").await;
        inbox_item["badge"] = if unread > 0 { json!(unread) } else { Value::Null };
        items.push(inbox_item);
    }

    if access.can("orders.view") && orders_in_use().await? {
        let awaiting = Order::awaiting_fulfilment_count().await?;
        let mut orders_item = item(Some("customers"), "Orders", "shopping-bag", "/admin/orders").await;
        orders_item["badge"] = if awaiting > 0 { json!(awaiting) } else { Value::Null };
        items.push(orders_item);
    }

    if access.can("bookings.view") && bookings_in_use().await? {
        items.push(item(Some("customers"), "Bookings", "calendar-days", "/admin/bookings").await);
    }

    if access.can("users.view") {
        items.push(item(Some("manage"), "Users", "users", "/admin/users").await);
    }

    let mut settings = Vec::new();
    let mut update_available = false;
    if access.can("settings.view") {
        items.push(item(Some("manage"), "Redirects", "arrow-uturn-right", "/admin/redirects").await);

        let update = if access.can("settings.edit") {
            crate::services::updates::available().await
        } else {
            None
        };
        update_available = update.is_some();
        let sections = settings_sections(&access).await?;
        let shows_errors = sections
            .iter()
            .any(|section| section.tabs.iter().any(|(_, href)| *href == "/admin/settings/errors"));
        let unresolved = if shows_errors {
            ErrorLog::query()
                .filter(ErrorLog::resolved_at.is_null())
                .count()
                .await?
        } else {
            0
        };
        let badge = |href: &str| match href {
            "/admin/settings/updates" if update.is_some() => json!(1),
            "/admin/settings/errors" if unresolved > 0 => json!(unresolved),
            _ => Value::Null,
        };

        for section in sections {
            settings.push(json!({
                "key": section.key,
                "label": section.label,
                "href": section.tabs[0].1,
                "badge": section.tabs.iter().find_map(|(_, href)| badge(href).as_i64()),
                "tabs": section
                    .tabs
                    .iter()
                    .map(|(label, href)| json!({ "label": label, "href": href, "badge": badge(href) }))
                    .collect::<Vec<_>>(),
            }));
        }
    }

    let favicon = SiteSettings::current()
        .await?
        .favicon_url("default")
        .map(|favicon| favicon.url());

    Ok(json!({
        "user": { "name": user.name, "email": user.email, "photo_url": photo_url, "appearance": user.appearance(), "single_key_shortcuts": user.single_key_shortcuts() },
        "favicon": favicon,
        "items": items,
        "settings": settings,
        "update_available": update_available,
        "site_name": SiteSettings::current().await?.brand_name(),
        "version": env!("CARGO_PKG_VERSION"),
    }))
}
