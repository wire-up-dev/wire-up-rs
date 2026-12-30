use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use crate::localization;
use crate::models::behaviours::PageLayout;
use crate::models::{ImageRequest, Media};
use crate::services::image_service::parse_crop;
use crate::services::media_urls::ImageSize;
use crate::services::menu_resolver::{MenuForDisplay, MenuItem, MenuResolver};
use crate::services::shop;
use crate::services::site_settings::{MenuGroup, SiteSettings, SurfaceLogos, group_menu_items};
use crate::services::theme_css::{self, ThemeHead};
use crate::theme;

#[derive(Clone, Debug, Serialize)]
pub struct Language {
    pub code: String,
    pub label: String,
    pub url: String,
    pub current: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct HeaderView {
    pub layout: String,
    pub transparent: bool,
    pub sticky: bool,
    pub logo_size: String,
    pub height: Option<i64>,
    pub logo_height: Option<i64>,
    pub nav_size: String,
    pub nav_hover: String,
    pub items: Vec<MenuItem>,
    pub links: Vec<MenuItem>,
    pub buttons: Vec<MenuItem>,
    pub brand: String,
    pub logo: Option<String>,
    pub logo_dark: Option<String>,
    pub logo_box: Option<ImageSize>,
    pub logo_dark_box: Option<ImageSize>,
    pub show_mobile_menu: bool,
    pub languages: Vec<Language>,
    pub theme_toggle: bool,
    pub cart: Option<CartLink>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SocialLink {
    pub platform: String,
    pub label: String,
    pub url: String,
    pub icon_url: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConsentBanner {
    pub message: String,
    pub fallback: String,
    pub accept: String,
    pub decline: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct FooterView {
    pub layout: String,
    pub transparent: bool,
    pub items: Vec<MenuItem>,
    pub groups: Vec<MenuGroup>,
    pub grouped: bool,
    pub social: Vec<SocialLink>,
    pub brand: String,
    pub tagline: String,
    pub logo: Option<String>,
    pub logo_dark: Option<String>,
    pub logo_box: Option<ImageSize>,
    pub logo_dark_box: Option<ImageSize>,
    pub year: i16,
    pub consent_link: String,
    pub credit: String,
    pub credit_url: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SidebarView {
    pub display: crate::services::site_settings::MenuDisplay,
    pub items: Vec<MenuItem>,
    pub groups: Vec<MenuGroup>,
    pub links: Vec<MenuItem>,
    pub active_item: String,
    pub active_group: String,
    pub fallback_label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SiteView {
    pub site_name: String,
    pub home_url: String,
    pub favicon: Option<String>,
    pub theme: ThemeHead,
    pub google_analytics_id: String,
    pub head_scripts: String,
    pub body_scripts: String,
    pub consent: bool,
    pub consent_banner: Option<ConsentBanner>,
    pub layout: PageLayout,
    pub body_style: String,
    pub header: Option<HeaderView>,
    pub footer: Option<FooterView>,
    pub left_sidebars: Vec<SidebarView>,
    pub right_sidebars: Vec<SidebarView>,
    pub impersonating: Option<String>,
    pub page_transitions: bool,
}

pub struct CurrentRequest {
    pub url: String,
    pub path: String,
    pub full_url: String,
    pub signed_in: bool,
    pub impersonating: Option<String>,
    pub member: Option<(String, String)>,
    pub cart_count: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct CartLink {
    pub url: String,
    pub count: u32,
}

fn setting_string(settings: &SiteSettings, key: &str, default: &str) -> String {
    settings
        .get(key)
        .and_then(Value::as_str)
        .map_or_else(|| default.to_owned(), str::to_owned)
}

fn flag(settings: &SiteSettings, key: &str) -> bool {
    settings.get(key).is_some_and(crate::models::behaviours::truthy)
}

fn mark(items: &mut [MenuItem], request: &CurrentRequest) {
    for item in items {
        item.mark_current(&request.url, &request.path);
    }
}

fn groups(items: &[MenuItem]) -> Vec<MenuGroup> {
    let values: Vec<Value> = items
        .iter()
        .filter_map(|item| serde_json::to_value(item).ok())
        .collect();

    group_menu_items(&values)
}

pub async fn languages(
    settings: &SiteSettings,
    language_urls: &BTreeMap<String, String>,
    request: &CurrentRequest,
) -> laravel::Result<Vec<Language>> {
    let current = localization::current_locale();
    let mut languages = Vec::new();

    for locale in localization::active_locales().await.iter() {
        let url = match language_urls.get(&locale.code) {
            Some(url) => url.clone(),
            None if language_urls.is_empty() || locale.code == current => {
                localization::localized_url(&request.full_url, &locale.code).await
            }
            None if settings.has_home_page_in(&locale.code).await? => {
                localization::localized_url("/", &locale.code).await
            }
            None => continue,
        };

        languages.push(Language {
            code: locale.code.clone(),
            label: locale
                .endonym
                .clone()
                .filter(|endonym| !endonym.is_empty())
                .or_else(|| Some(locale.name.clone()).filter(|name| !name.is_empty()))
                .unwrap_or_else(|| locale.code.clone()),
            url,
            current: locale.code == current,
        });
    }

    Ok(languages)
}

pub async fn header(
    settings: &SiteSettings,
    language_urls: &BTreeMap<String, String>,
    request: &CurrentRequest,
) -> laravel::Result<HeaderView> {
    let mut items = MenuResolver::new(settings, request.signed_in).menu("header").await?;
    mark(&mut items, request);

    let links = items.iter().filter(|item| item.appearance == "link").cloned().collect();
    let buttons = items
        .iter()
        .filter(|item| item.appearance == "button" || item.appearance == "icon")
        .cloned()
        .collect();
    let logos = settings.logos_for_surface("logo_header", "header_bg");
    let (logo_box, logo_dark_box) = logo_sizes(&logos).await?;
    let languages = languages(settings, language_urls, request).await?;
    let cart = if shop::is_open(settings).await? {
        Some(CartLink {
            url: localization::url("/cart").await,
            count: request.cart_count,
        })
    } else {
        None
    };

    Ok(HeaderView {
        layout: setting_string(settings, "header_layout", theme::DEFAULT_HEADER_LAYOUT),
        transparent: flag(settings, "header_transparent"),
        sticky: flag(settings, "header_sticky"),
        logo_size: setting_string(settings, "header_logo_size", theme::DEFAULT_HEADER_LOGO_SIZE),
        height: settings.header_height(),
        logo_height: settings.header_logo_height(),
        nav_size: setting_string(settings, "header_nav_size", theme::DEFAULT_HEADER_NAV_SIZE),
        nav_hover: setting_string(settings, "header_nav_hover", theme::DEFAULT_HEADER_NAV_HOVER),
        show_mobile_menu: !items.is_empty() || languages.len() > 1 || cart.is_some(),
        items,
        links,
        buttons,
        brand: settings.brand_name(),
        logo_box,
        logo_dark_box,
        logo: logos.light.map(|logo| logo.url()),
        logo_dark: logos.dark.map(|logo| logo.url()),
        languages,
        theme_toggle: settings.theme_toggle_enabled(),
        cart,
    })
}

async fn logo_sizes(logos: &SurfaceLogos) -> laravel::Result<(Option<ImageSize>, Option<ImageSize>)> {
    let sources: Vec<String> = [&logos.light, &logos.dark]
        .into_iter()
        .flatten()
        .map(|logo| logo.source.clone())
        .collect();
    if sources.is_empty() {
        return Ok((None, None));
    }

    let media = Media::query().filter(Media::source.is_in(sources)).get().await?;
    let size = |logo: &Option<ImageRequest>| {
        let logo = logo.as_ref()?;
        let option = |name: &str| logo.options.split(',').find_map(|option| option.strip_prefix(name));
        let crop = option("crop=")
            .and_then(parse_crop)
            .map(|crop| (crop.width, crop.height));
        let height = option("h=").and_then(|height| height.parse().ok());

        media
            .iter()
            .find(|media| media.source == logo.source)
            .and_then(ImageSize::of)
            .map(|size| size.shown(crop, None, height))
    };

    Ok((size(&logos.light), size(&logos.dark)))
}

pub async fn footer(settings: &SiteSettings, request: &CurrentRequest) -> laravel::Result<FooterView> {
    let mut items = MenuResolver::new(settings, request.signed_in).menu("footer").await?;
    mark(&mut items, request);
    let groups = groups(&items);
    let variant = settings.social_icon_variant();
    let logos = settings.logos_for_surface("logo_footer", "footer_bg");
    let (logo_box, logo_dark_box) = logo_sizes(&logos).await?;
    let credit_url = setting_string(settings, "footer_credit_url", "").trim().to_owned();
    let lower_credit_url = credit_url.to_lowercase();

    Ok(FooterView {
        layout: setting_string(settings, "footer_layout", theme::DEFAULT_FOOTER_LAYOUT),
        transparent: flag(settings, "footer_transparent"),
        grouped: groups.iter().any(|group| !group.heading.is_empty()),
        groups,
        items,
        social: settings
            .social_links()
            .into_iter()
            .map(|(platform, url)| {
                let icon = if platform == "x" { "x-twitter" } else { platform };
                let mut label = platform.to_owned();
                label[..1].make_ascii_uppercase();

                SocialLink {
                    platform: platform.to_owned(),
                    label,
                    url,
                    icon_url: format!("/images/socials/{icon}-{variant}.svg"),
                }
            })
            .collect(),
        brand: settings.brand_name(),
        tagline: settings.description(),
        logo_box,
        logo_dark_box,
        logo: logos.light.map(|logo| logo.url()),
        logo_dark: logos.dark.map(|logo| logo.url()),
        year: laravel::now().year(),
        consent_link: if settings.cookie_consent_enabled() {
            Some(settings.cookie_consent_text("link"))
                .filter(|link| !link.is_empty())
                .unwrap_or(localization::t("Cookie settings").await)
        } else {
            String::new()
        },
        credit: setting_string(settings, "footer_credit", "").trim().to_owned(),
        credit_url: if lower_credit_url.starts_with("http://") || lower_credit_url.starts_with("https://") {
            credit_url
        } else {
            String::new()
        },
    })
}

pub async fn sidebar(menu: MenuForDisplay, request: &CurrentRequest) -> laravel::Result<SidebarView> {
    let mut items = menu.items;
    mark(&mut items, request);

    let mut active_item = String::new();
    let mut active_group = String::new();
    let mut group = String::new();
    for item in &items {
        if item.r#type == "heading" {
            group = item.label.clone();
            continue;
        }
        if !item.url.is_empty()
            && (item.url.trim_end_matches('/') == request.url.trim_end_matches('/')
                || item.url.trim_end_matches('/') == request.path.trim_end_matches('/'))
        {
            active_item = item.label.clone();
            active_group = group.clone();
            break;
        }
    }

    let fallback_label = match items.iter().find(|item| item.r#type == "heading") {
        Some(heading) if !heading.label.is_empty() => heading.label.clone(),
        _ => localization::t("Menu").await,
    };

    Ok(SidebarView {
        display: menu.display,
        groups: groups(&items),
        links: items.iter().filter(|item| item.r#type != "heading").cloned().collect(),
        items,
        active_item,
        active_group,
        fallback_label,
    })
}

pub async fn build(
    layout: PageLayout,
    language_urls: &BTreeMap<String, String>,
    request: &CurrentRequest,
) -> laravel::Result<SiteView> {
    let settings = SiteSettings::current().await?;
    let resolver = MenuResolver::new(&settings, request.signed_in);

    let mut left_sidebars = Vec::new();
    let mut right_sidebars = Vec::new();
    for key in &layout.sidebar_menus {
        if let Some(menu) = resolver.menu_for_display(key).await? {
            let right = menu.display.position == "right";
            let view = sidebar(menu, request).await?;
            if right {
                right_sidebars.push(view);
            } else {
                left_sidebars.push(view);
            }
        }
    }

    let body_style = [
        layout
            .background_color
            .as_ref()
            .map(|color| format!("background-color:{color}")),
        layout
            .background_image
            .as_ref()
            .map(|image| format!("background-image:url({image})")),
        (layout.background_image.is_some() && layout.background_fixed)
            .then(|| "background-attachment:fixed".to_owned()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(";");

    let header = if layout.hide_header {
        None
    } else {
        Some(header(&settings, language_urls, request).await?)
    };
    let footer = if layout.hide_footer {
        None
    } else {
        Some(footer(&settings, request).await?)
    };

    Ok(SiteView {
        site_name: settings.brand_name(),
        home_url: settings.home_url().await?,
        favicon: settings.favicon_url("default").map(|favicon| favicon.url()),
        theme: theme_css::head(&settings),
        google_analytics_id: settings.google_analytics_id(),
        head_scripts: settings.head_scripts(),
        body_scripts: settings.body_scripts(),
        consent: settings.cookie_consent_enabled(),
        consent_banner: consent_banner(&settings).await,
        layout: PageLayout {
            custom_css: theme_css::for_style_tag(&layout.custom_css),
            ..layout
        },
        body_style,
        header,
        footer,
        left_sidebars,
        right_sidebars,
        impersonating: request.impersonating.clone(),
        page_transitions: flag(&settings, "page_transitions"),
    })
}

async fn consent_banner(settings: &SiteSettings) -> Option<ConsentBanner> {
    if !settings.cookie_consent_enabled() {
        return None;
    }
    let message = settings.cookie_consent_text("message");
    let label = |field: &str, fallback: String| {
        let text = settings.cookie_consent_text(field);
        if text.is_empty() { fallback } else { text }
    };

    Some(ConsentBanner {
        message,
        fallback: localization::t("We use cookies to understand how visitors use this site.").await,
        accept: label("accept", localization::t("Accept").await),
        decline: label("decline", localization::t("Decline").await),
    })
}
