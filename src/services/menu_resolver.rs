use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use crate::localization;
use crate::models::{HasPublishing, HasSlugs, Page};
use crate::services::site_settings::{AUTH_LINK_PREFIX, MenuDisplay, SiteSettings, fallback_locale};

pub const MENU_ICONS: [&str; 68] = [
    "home",
    "document-text",
    "book-open",
    "academic-cap",
    "cog-6-tooth",
    "wrench-screwdriver",
    "puzzle-piece",
    "currency-dollar",
    "user",
    "user-group",
    "envelope",
    "phone",
    "map-pin",
    "globe-alt",
    "star",
    "heart",
    "bolt",
    "sparkles",
    "light-bulb",
    "rocket-launch",
    "chart-bar",
    "folder",
    "tag",
    "calendar-days",
    "clock",
    "bell",
    "shield-check",
    "lock-closed",
    "question-mark-circle",
    "information-circle",
    "arrow-right",
    "link",
    "photo",
    "play",
    "squares-2x2",
    "list-bullet",
    "newspaper",
    "briefcase",
    "building-office-2",
    "shopping-cart",
    "gift",
    "flag",
    "hashtag",
    "beaker",
    "code-bracket",
    "command-line",
    "cpu-chip",
    "cloud",
    "magnifying-glass",
    "eye",
    "swatch",
    "paint-brush",
    "arrow-path",
    "arrow-down-tray",
    "inbox",
    "speaker-wave",
    "film",
    "key",
    "table-cells",
    "squares-plus",
    "chat-bubble-left-right",
    "server-stack",
    "document-duplicate",
    "credit-card",
    "check-circle",
    "cube",
    "adjustments-horizontal",
    "language",
];

pub const BADGE_COLORS: [&str; 7] = ["zinc", "primary", "green", "red", "amber", "blue", "purple"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MenuItem {
    pub r#type: String,
    pub label: String,
    pub url: String,
    pub target: String,
    pub appearance: String,
    pub icon: Option<String>,
    pub icon_svg: String,
    pub badge: String,
    pub badge_color: String,
    pub active: bool,
    pub fragment: String,
}

impl MenuItem {
    pub fn mark_current(&mut self, current_url: &str, current_path: &str) {
        self.fragment = self
            .url
            .split_once('#')
            .map(|(_, fragment)| fragment.to_owned())
            .unwrap_or_default();
        let url = self.url.trim_end_matches('/');
        self.active = self.fragment.is_empty()
            && !self.url.is_empty()
            && (url == current_url.trim_end_matches('/') || url == current_path.trim_end_matches('/'));
    }

    fn plain(kind: &str, label: String, url: String, appearance: &str) -> Self {
        Self {
            r#type: kind.to_owned(),
            label,
            url,
            target: "_self".to_owned(),
            appearance: appearance.to_owned(),
            icon: None,
            icon_svg: String::new(),
            badge: String::new(),
            badge_color: "zinc".to_owned(),
            active: false,
            fragment: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MenuForDisplay {
    pub display: MenuDisplay,
    pub items: Vec<MenuItem>,
}

pub struct MenuResolver<'a> {
    settings: &'a SiteSettings,
    signed_in: bool,
}

fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}

fn scalar(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(true)) => "1".to_owned(),
        _ => String::new(),
    }
}

fn page_id(value: Option<&Value>) -> Option<i64> {
    let raw = scalar(value);
    let digits: String = raw.trim_start().chars().take_while(char::is_ascii_digit).collect();

    if raw.starts_with(AUTH_LINK_PREFIX) || digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}

impl<'a> MenuResolver<'a> {
    pub fn new(settings: &'a SiteSettings, signed_in: bool) -> Self {
        Self { settings, signed_in }
    }

    pub async fn menu_for_display(&self, key: &str) -> laravel::Result<Option<MenuForDisplay>> {
        let Some(menu) = self.settings.all_menus().into_iter().find(|menu| menu.key == key) else {
            return Ok(None);
        };

        let items = self.menu(key).await?;

        Ok((!items.is_empty()).then_some(MenuForDisplay {
            display: menu.display,
            items,
        }))
    }

    pub async fn menu(&self, key: &str) -> laravel::Result<Vec<MenuItem>> {
        let Some(menu) = self.settings.all_menus().into_iter().find(|menu| menu.key == key) else {
            return Ok(Vec::new());
        };

        let items = locale_menu_items(&menu.items);
        let pages = menu_page_urls(&items).await?;

        let mut resolved = Vec::new();
        for item in items.iter().filter(|item| item.is_object()) {
            if text(item.get("type")) == "account" {
                resolved.extend(self.account_items(item).await);
                continue;
            }

            if let Some(entry) = self.resolve_item(item, &pages).await {
                resolved.push(entry);
            }
        }

        Ok(resolved)
    }

    async fn resolve_item(&self, item: &Value, pages: &BTreeMap<i64, String>) -> Option<MenuItem> {
        let label = text(item.get("label")).to_owned();
        if label.is_empty() {
            return None;
        }

        let kind = text(item.get("type"));
        if kind == "heading" {
            return Some(MenuItem::plain("heading", label, String::new(), "link"));
        }

        let url = match kind {
            "link" => Some(text(item.get("url")).to_owned()).filter(|url| !url.is_empty()),
            "page" => {
                let raw = scalar(item.get("page_id"));
                if raw.starts_with(AUTH_LINK_PREFIX) {
                    self.settings.resolve_auth_link(&raw).await
                } else {
                    page_id(item.get("page_id")).and_then(|id| pages.get(&id).cloned())
                }
            }
            _ => None,
        }?;

        let icon = text(item.get("icon"));
        let badge_color = item.get("badgeColor").and_then(Value::as_str).unwrap_or("zinc");
        let icon_svg = text(item.get("icon_svg"));
        let mut appearance = match text(item.get("appearance")) {
            appearance @ ("button" | "icon") => appearance,
            _ => "link",
        };
        if appearance == "icon" && icon_svg.is_empty() {
            appearance = "link";
        }

        Some(MenuItem {
            r#type: "link".to_owned(),
            label,
            url,
            target: if text(item.get("target")) == "_blank" {
                "_blank"
            } else {
                "_self"
            }
            .to_owned(),
            appearance: appearance.to_owned(),
            icon: MENU_ICONS.contains(&icon).then(|| icon.to_owned()),
            icon_svg: if appearance == "icon" {
                icon_svg.to_owned()
            } else {
                String::new()
            },
            badge: text(item.get("badge")).to_owned(),
            badge_color: if BADGE_COLORS.contains(&badge_color) {
                badge_color
            } else {
                "zinc"
            }
            .to_owned(),
            active: false,
            fragment: String::new(),
        })
    }

    async fn account_items(&self, item: &Value) -> Vec<MenuItem> {
        let appearance = if text(item.get("appearance")) == "button" {
            "button"
        } else {
            "link"
        };

        if self.signed_in {
            return vec![
                MenuItem::plain(
                    "link",
                    localization::t("Account").await,
                    localization::url("/account").await,
                    appearance,
                ),
                MenuItem::plain(
                    "logout",
                    localization::t("Log out").await,
                    localization::url("/logout").await,
                    appearance,
                ),
            ];
        }

        let mut links = vec![MenuItem::plain(
            "link",
            localization::t("Log in").await,
            localization::url("/login").await,
            appearance,
        )];
        if self.settings.allows_registration() {
            links.push(MenuItem::plain(
                "link",
                localization::t("Sign up").await,
                localization::url("/register").await,
                appearance,
            ));
        }

        links
    }
}

fn locale_menu_items(menus: &Value) -> Vec<Value> {
    let locale = localization::current_locale();
    let items_for = |code: &str| match menus.get(code) {
        Some(Value::Array(items)) => Some(items.clone()),
        Some(Value::Object(items)) => Some(items.values().cloned().collect()),
        _ => None,
    };

    if let Some(items) = items_for(&locale).filter(|items| !items.is_empty()) {
        return items;
    }

    let fallback = fallback_locale();
    if locale != fallback {
        return items_for(&fallback).unwrap_or_default();
    }

    Vec::new()
}

async fn menu_page_urls(items: &[Value]) -> laravel::Result<BTreeMap<i64, String>> {
    let ids: Vec<i64> = items
        .iter()
        .filter(|item| text(item.get("type")) == "page")
        .filter_map(|item| page_id(item.get("page_id")))
        .collect();

    let mut urls = BTreeMap::new();
    if ids.is_empty() {
        return Ok(urls);
    }

    let pages = Page::query()
        .filter(Page::id.is_in(ids) & Page::published_in_locale(None).await?)
        .get()
        .await?;

    for page in pages {
        let slug = page.slug().await?;
        if !slug.is_empty() {
            urls.insert(page.id, localization::url(&format!("/{slug}")).await);
        }
    }

    Ok(urls)
}
