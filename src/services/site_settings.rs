use std::sync::Arc;

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::integrations::MAIL_REQUIRED_SETTINGS;
use crate::localization;
use crate::models::behaviours::{ImageRequest, crop_string, truthy};
use crate::models::{HasPublishing, Locale, Page, Slug};
use crate::services::prices;
use crate::services::settings::{self, SettingsMap};
use crate::services::theme_css;
use crate::theme::{self, Palette};

pub const BUILTIN_MENUS: [&str; 2] = ["header", "footer"];

pub const SOCIAL_PLATFORMS: [&str; 7] = ["facebook", "linkedin", "github", "x", "youtube", "instagram", "tiktok"];

const SAMPLE_DOMAIN: &str = "@example.com";
pub const AUTH_LINK_PREFIX: &str = "auth:";

pub const SOCIAL_ICON_VARIANTS: [&str; 2] = ["solid", "outline"];

pub struct Currency {
    pub code: &'static str,
    pub name: &'static str,
    pub symbol: &'static str,
    pub decimals: usize,
}

const fn currency(code: &'static str, name: &'static str, symbol: &'static str, decimals: usize) -> Currency {
    Currency {
        code,
        name,
        symbol,
        decimals,
    }
}

pub const CURRENCIES: [Currency; 35] = [
    currency("USD", "US Dollar", "$", 2),
    currency("EUR", "Euro", "€", 2),
    currency("GBP", "British Pound", "£", 2),
    currency("JPY", "Japanese Yen", "¥", 0),
    currency("CNY", "Chinese Yuan", "¥", 2),
    currency("CHF", "Swiss Franc", "CHF ", 2),
    currency("CAD", "Canadian Dollar", "CA$", 2),
    currency("AUD", "Australian Dollar", "A$", 2),
    currency("NZD", "New Zealand Dollar", "NZ$", 2),
    currency("SEK", "Swedish Krona", "kr ", 2),
    currency("NOK", "Norwegian Krone", "kr ", 2),
    currency("DKK", "Danish Krone", "kr ", 2),
    currency("PLN", "Polish Złoty", "zł ", 2),
    currency("CZK", "Czech Koruna", "Kč ", 2),
    currency("HUF", "Hungarian Forint", "Ft ", 2),
    currency("RON", "Romanian Leu", "lei ", 2),
    currency("BGN", "Bulgarian Lev", "лв ", 2),
    currency("TRY", "Turkish Lira", "₺", 2),
    currency("RUB", "Russian Ruble", "₽", 2),
    currency("INR", "Indian Rupee", "₹", 2),
    currency("BRL", "Brazilian Real", "R$", 2),
    currency("MXN", "Mexican Peso", "MX$", 2),
    currency("ZAR", "South African Rand", "R ", 2),
    currency("KRW", "South Korean Won", "₩", 0),
    currency("SGD", "Singapore Dollar", "S$", 2),
    currency("HKD", "Hong Kong Dollar", "HK$", 2),
    currency("AED", "UAE Dirham", "د.إ ", 2),
    currency("SAR", "Saudi Riyal", "﷼ ", 2),
    currency("ILS", "Israeli Shekel", "₪", 2),
    currency("THB", "Thai Baht", "฿", 2),
    currency("PHP", "Philippine Peso", "₱", 2),
    currency("IDR", "Indonesian Rupiah", "Rp ", 2),
    currency("MYR", "Malaysian Ringgit", "RM ", 2),
    currency("VND", "Vietnamese Đồng", "₫ ", 0),
    currency("NGN", "Nigerian Naira", "₦", 2),
];

const REGION_CURRENCY: [(&str, &str); 52] = [
    ("US", "USD"),
    ("GB", "GBP"),
    ("CA", "CAD"),
    ("AU", "AUD"),
    ("NZ", "NZD"),
    ("CH", "CHF"),
    ("JP", "JPY"),
    ("CN", "CNY"),
    ("HK", "HKD"),
    ("SG", "SGD"),
    ("IN", "INR"),
    ("ID", "IDR"),
    ("MY", "MYR"),
    ("TH", "THB"),
    ("VN", "VND"),
    ("KR", "KRW"),
    ("PH", "PHP"),
    ("TR", "TRY"),
    ("RU", "RUB"),
    ("UA", "UAH"),
    ("PL", "PLN"),
    ("CZ", "CZK"),
    ("HU", "HUF"),
    ("RO", "RON"),
    ("BG", "BGN"),
    ("DK", "DKK"),
    ("NO", "NOK"),
    ("SE", "SEK"),
    ("IL", "ILS"),
    ("SA", "SAR"),
    ("AE", "AED"),
    ("ZA", "ZAR"),
    ("MX", "MXN"),
    ("BR", "BRL"),
    ("NG", "NGN"),
    ("DE", "EUR"),
    ("FR", "EUR"),
    ("ES", "EUR"),
    ("IT", "EUR"),
    ("NL", "EUR"),
    ("PT", "EUR"),
    ("GR", "EUR"),
    ("FI", "EUR"),
    ("IE", "EUR"),
    ("AT", "EUR"),
    ("BE", "EUR"),
    ("EE", "EUR"),
    ("LV", "EUR"),
    ("LT", "EUR"),
    ("SK", "EUR"),
    ("SI", "EUR"),
    ("HR", "EUR"),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MenuDisplay {
    pub background: bool,
    pub position: String,
    pub sticky: bool,
    pub mobile: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Menu {
    pub key: String,
    pub name: String,
    pub builtin: bool,
    pub display: MenuDisplay,
    pub items: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MenuGroup {
    pub heading: String,
    pub items: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AssistantGuide {
    pub name: String,
    pub title: String,
    pub description: String,
    pub instructions: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontChoice {
    pub stack: String,
    pub google: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceLogos {
    pub light: Option<ImageRequest>,
    pub dark: Option<ImageRequest>,
}

#[derive(Clone)]
pub struct SiteSettings {
    values: Arc<SettingsMap>,
}

fn text(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str)
}

fn non_empty(value: Option<&Value>) -> Option<&str> {
    text(value).filter(|text| !text.is_empty())
}

fn numeric(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok().filter(|number| number.is_finite()),
        _ => None,
    }
}

fn upper_first(text: &str) -> String {
    let mut characters = text.chars();

    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}

pub fn normalize_menu_display(display: Option<&Value>) -> MenuDisplay {
    let display = display.and_then(Value::as_object);
    let field = |key: &str| display.and_then(|display| display.get(key));
    let mobile = text(field("mobile")).filter(|mobile| ["collapse", "hide", "toggle"].contains(mobile));

    MenuDisplay {
        background: field("background").is_none_or(truthy),
        position: if text(field("position")) == Some("right") {
            "right"
        } else {
            "left"
        }
        .to_owned(),
        sticky: field("sticky").is_some_and(truthy),
        mobile: mobile.unwrap_or("collapse").to_owned(),
    }
}

pub fn normalize_menus(stored: Option<&Value>) -> Vec<Menu> {
    let mut by_key: Vec<Menu> = Vec::new();

    let entries: Vec<&Value> = match stored {
        Some(Value::Array(items)) => items.iter().collect(),
        Some(Value::Object(map)) => map.values().collect(),
        _ => Vec::new(),
    };

    for menu in entries {
        let Some(key) = non_empty(menu.get("key")) else {
            continue;
        };

        let normalized = Menu {
            key: key.to_owned(),
            name: non_empty(menu.get("name")).map_or_else(|| upper_first(key), str::to_owned),
            builtin: BUILTIN_MENUS.contains(&key),
            display: normalize_menu_display(menu.get("display")),
            items: match menu.get("items") {
                Some(items @ (Value::Array(_) | Value::Object(_))) => items.clone(),
                _ => json!([]),
            },
        };

        match by_key.iter_mut().find(|existing| existing.key == key) {
            Some(existing) => *existing = normalized,
            None => by_key.push(normalized),
        }
    }

    let mut ordered = BUILTIN_MENUS
        .iter()
        .map(|builtin| {
            by_key
                .iter()
                .position(|menu| menu.key == *builtin)
                .map(|index| by_key.remove(index))
                .unwrap_or_else(|| Menu {
                    key: (*builtin).to_owned(),
                    name: upper_first(builtin),
                    builtin: true,
                    display: normalize_menu_display(None),
                    items: json!([]),
                })
        })
        .collect::<Vec<_>>();

    ordered.extend(by_key);

    ordered
}

pub fn group_menu_items(items: &[Value]) -> Vec<MenuGroup> {
    let mut groups = Vec::new();
    let mut current = MenuGroup {
        heading: String::new(),
        items: Vec::new(),
    };

    for item in items {
        if text(item.get("type")).unwrap_or("link") == "heading" {
            if !current.heading.is_empty() || !current.items.is_empty() {
                groups.push(current);
            }

            current = MenuGroup {
                heading: text(item.get("label")).unwrap_or_default().to_owned(),
                items: Vec::new(),
            };

            continue;
        }

        current.items.push(item.clone());
    }

    if !current.heading.is_empty() || !current.items.is_empty() {
        groups.push(current);
    }

    groups
}

pub fn currency_for(code: &str) -> Option<&'static Currency> {
    CURRENCIES.iter().find(|currency| currency.code == code)
}

pub async fn deduce_currency() -> laravel::Result<String> {
    let regional = Locale::query()
        .filter(Locale::code.eq(localization::default_locale()) & Locale::active.eq(true))
        .first()
        .await?
        .and_then(|locale| locale.regional);
    let region = regional
        .as_deref()
        .and_then(|regional| regional.split_once('-'))
        .map(|(_, region)| region.to_uppercase())
        .unwrap_or_default();

    Ok(REGION_CURRENCY
        .iter()
        .find(|(code, _)| *code == region)
        .map_or("USD", |(_, currency)| currency)
        .to_owned())
}

pub fn group_thousands(amount: f64, decimals: usize) -> String {
    let formatted = format!("{:.*}", decimals, amount.abs());
    let (whole, fraction) = formatted
        .split_once('.')
        .map_or((formatted.as_str(), None), |(whole, fraction)| (whole, Some(fraction)));
    let mut grouped = String::new();

    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(',');
        }

        grouped.push(digit);
    }

    let sign = if amount < 0.0 && formatted.chars().any(|digit| digit.is_ascii_digit() && digit != '0') {
        "-"
    } else {
        ""
    };

    match fraction {
        Some(fraction) => format!("{sign}{grouped}.{fraction}"),
        None => format!("{sign}{grouped}"),
    }
}

fn scale_string(params: &Map<String, Value>) -> String {
    let value = |key: &str, default: Value| params.get(key).cloned().unwrap_or(default);
    let show = |value: Value| match value {
        Value::String(text) => text,
        other => other.to_string(),
    };

    format!(
        "w={},h={},q={},fm={}",
        show(value("w", json!(1200))),
        show(value("h", json!(800))),
        show(value("q", json!(80))),
        show(value("fm", json!("jpg"))),
    )
}

impl SiteSettings {
    pub async fn current() -> laravel::Result<Self> {
        Ok(Self {
            values: settings::cached().await?,
        })
    }

    pub async fn current_or_empty() -> Self {
        Self {
            values: settings::cached().await.unwrap_or_default(),
        }
    }

    pub fn from_map(values: SettingsMap) -> Self {
        Self {
            values: Arc::new(values),
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        settings::path(&self.values, key)
    }

    pub fn flag(&self, key: &str, default: bool) -> bool {
        self.get(key).map_or(default, truthy)
    }

    pub fn string(&self, key: &str) -> String {
        text(self.get(key)).unwrap_or_default().to_owned()
    }

    fn trimmed(&self, key: &str) -> String {
        match self.get(key) {
            Some(Value::String(text)) => text.trim().to_owned(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Bool(true)) => "1".to_owned(),
            _ => String::new(),
        }
    }

    pub fn locale_value(&self, key: &str) -> String {
        let Some(Value::Object(values)) = self.get(key) else {
            return String::new();
        };

        [localization::current_locale(), localization::default_locale()]
            .iter()
            .find_map(|locale| non_empty(values.get(locale)))
            .or_else(|| values.values().find_map(|text| non_empty(Some(text))))
            .unwrap_or_default()
            .to_owned()
    }

    pub fn title(&self) -> String {
        self.locale_value("title")
    }

    pub fn description(&self) -> String {
        self.locale_value("description")
    }

    pub fn brand_name(&self) -> String {
        let title = self.title();

        if title.is_empty() {
            laravel::config().app.name.clone()
        } else {
            title
        }
    }

    pub fn contact_email(&self) -> String {
        self.string("contact_email")
    }

    pub fn notification_email(&self) -> Option<String> {
        let contact = self.contact_email();
        if !contact.trim().is_empty() {
            return Some(contact);
        }

        let sender = laravel::config().mail.from.email().to_owned();

        (!sender.is_empty() && !sender.to_ascii_lowercase().ends_with(SAMPLE_DOMAIN)).then_some(sender)
    }

    pub fn noindex(&self) -> bool {
        self.flag("noindex", false)
    }

    pub fn allows_registration(&self) -> bool {
        self.flag("allow_registration", false)
    }

    pub async fn resolve_auth_link(&self, value: &str) -> Option<String> {
        match value {
            "auth:login" => Some(localization::url("/login").await),
            "auth:register" if self.allows_registration() => Some(localization::url("/register").await),
            _ => None,
        }
    }

    pub fn caches_pages(&self) -> bool {
        self.flag("page_cache", true)
    }

    pub fn backups_enabled(&self) -> bool {
        self.flag("backups_enabled", false)
    }

    pub fn remote_mcp_enabled(&self) -> bool {
        self.flag("remote_mcp_enabled", false)
    }

    pub fn backup_frequency(&self) -> &'static str {
        if text(self.get("backup_frequency")) == Some("weekly") {
            "weekly"
        } else {
            "daily"
        }
    }

    pub fn backups_to_keep(&self) -> i64 {
        numeric(self.get("backups_to_keep")).map_or(5, |keep| (keep as i64).clamp(1, 30))
    }

    pub fn offsite_backups_to_keep(&self) -> i64 {
        numeric(self.get("offsite_backups_to_keep")).map_or(14, |keep| (keep as i64).clamp(1, 100))
    }

    pub fn backup_includes_files(&self) -> bool {
        self.flag("backup_include_files", true)
    }

    pub fn requires_two_factor(&self) -> bool {
        self.flag("require_two_factor", false)
    }

    pub fn mail_configured(&self) -> bool {
        self.smtp_settings_complete() || crate::services::mailer::has_fallback_transport()
    }

    pub fn smtp_settings_complete(&self) -> bool {
        MAIL_REQUIRED_SETTINGS
            .iter()
            .all(|key| non_empty(self.get(key)).is_some())
    }

    pub fn assistant_guides(&self) -> Vec<AssistantGuide> {
        let Some(Value::Array(saved)) = self.get("assistant_guides") else {
            return Vec::new();
        };

        saved
            .iter()
            .filter_map(|guide| {
                let name = non_empty(guide.get("name"))?;
                let description = non_empty(guide.get("description"))?;
                let instructions = text(guide.get("instructions"))?;

                Some(AssistantGuide {
                    name: name.to_owned(),
                    title: non_empty(guide.get("title")).unwrap_or(name).to_owned(),
                    description: description.to_owned(),
                    instructions: instructions.to_owned(),
                })
            })
            .collect()
    }

    pub fn google_analytics_id(&self) -> String {
        self.string("google_analytics_id")
    }

    pub fn google_maps_api_key(&self) -> String {
        self.string("google_maps_api_key")
    }

    pub fn custom_css(&self) -> String {
        theme_css::for_style_tag(&self.trimmed("custom_css"))
    }

    pub fn setting_or(&self, key: &str, default: &str) -> String {
        let value = match self.get(key) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Bool(true)) => "1".to_owned(),
            _ => String::new(),
        };

        if value.is_empty() || value == "0" {
            default.to_owned()
        } else {
            value
        }
    }

    pub fn custom_font(&self, slot: &str) -> String {
        self.trimmed(&format!("{slot}_font_custom"))
    }

    pub fn font_for(&self, slot: &str) -> FontChoice {
        let key = self.setting_or(&format!("{slot}_font"), theme::DEFAULT_FONT);

        if key == "custom" {
            let custom = self.custom_font(slot);

            return if custom.is_empty() {
                FontChoice::default()
            } else {
                FontChoice {
                    stack: format!("\"{custom}\", sans-serif"),
                    google: custom,
                }
            };
        }

        theme::font(&key).map_or_else(FontChoice::default, |font| FontChoice {
            stack: font.stack.to_owned(),
            google: font.google.to_owned(),
        })
    }

    pub fn pixel_setting(&self, key: &str, min: i64, max: i64) -> Option<i64> {
        let pixels = numeric(self.get(key))? as i64;

        (min..=max).contains(&pixels).then_some(pixels)
    }

    pub fn header_height(&self) -> Option<i64> {
        self.pixel_setting("header_height", theme::HEADER_HEIGHT_MIN, theme::HEADER_HEIGHT_MAX)
    }

    pub fn header_logo_height(&self) -> Option<i64> {
        self.pixel_setting(
            "header_logo_height",
            theme::HEADER_LOGO_HEIGHT_MIN,
            theme::HEADER_LOGO_HEIGHT_MAX,
        )
    }

    pub fn block_space_top(&self) -> bool {
        self.flag("block_space_top", theme::DEFAULT_BLOCK_SPACE_TOP)
    }

    pub fn block_spacing(&self) -> String {
        let value = self.string("block_spacing");

        if theme::has(&theme::BLOCK_SPACINGS, &value) {
            value
        } else {
            theme::DEFAULT_BLOCK_SPACING.to_owned()
        }
    }

    pub fn auth_layout(&self) -> String {
        let layout = self.string("auth_layout");

        if theme::has_choice(&theme::AUTH_LAYOUTS, &layout) {
            layout
        } else {
            theme::DEFAULT_AUTH_LAYOUT.to_owned()
        }
    }

    pub fn stored_palette(&self, key: &str) -> Palette {
        match self.get(key) {
            Some(Value::Object(colors)) => colors
                .iter()
                .filter_map(|(slot, hex)| hex.as_str().map(|hex| (slot.clone(), hex.to_owned())))
                .collect(),
            _ => Palette::new(),
        }
    }

    pub fn theme_colors(&self) -> Palette {
        match self.string("theme").as_str() {
            "" | "none" => Palette::new(),
            "custom" => self.stored_palette("colors"),
            key => theme::preset(key).map_or_else(Palette::new, |preset| theme::palette(preset.colors)),
        }
    }

    pub fn dark_theme_colors(&self) -> Palette {
        let mode = self.setting_or("theme_dark", theme::DEFAULT_DARK);
        if mode == "none" {
            return Palette::new();
        }

        let mut key = self.string("theme");
        if key == "custom" || mode == "custom" {
            let custom = self.stored_palette("colors_dark");
            if !custom.is_empty() {
                return custom;
            }
            key = theme::DEFAULT_PRESET.to_owned();
        }
        if key.is_empty() {
            key = theme::DEFAULT_PRESET.to_owned();
        }

        theme::preset(&key).map_or_else(Palette::new, |preset| theme::palette(preset.colors_dark))
    }

    pub fn color(&self, slot: &str) -> Option<String> {
        let palette = Some(self.theme_colors())
            .filter(|palette| !palette.is_empty())
            .unwrap_or_else(theme::default_palette);

        theme::slot(&palette, slot).map(str::to_owned)
    }

    pub fn theme_toggle_enabled(&self) -> bool {
        !self.dark_theme_colors().is_empty() && self.flag("header_theme_toggle", false)
    }

    pub fn logos_for_surface(&self, role: &str, slot: &str) -> SurfaceLogos {
        let on_light = self.logo_url(role, "default", 320);
        let on_dark = self.logo_url(&format!("{role}_dark"), "default", 320);

        let light_palette = self.theme_colors();
        let dark_palette = Some(self.dark_theme_colors())
            .filter(|palette| !palette.is_empty())
            .unwrap_or_else(|| light_palette.clone());

        SurfaceLogos {
            light: if theme::is_dark_surface(&light_palette, slot) {
                on_dark.clone().or_else(|| on_light.clone())
            } else {
                on_light.clone()
            },
            dark: if theme::is_dark_surface(&dark_palette, slot) {
                on_dark.or(on_light)
            } else {
                on_light.or(on_dark)
            },
        }
    }

    pub fn head_scripts(&self) -> String {
        self.trimmed("head_scripts")
    }

    pub fn body_scripts(&self) -> String {
        self.trimmed("body_scripts")
    }

    pub fn cookie_consent_enabled(&self) -> bool {
        self.flag("cookie_consent_enabled", false)
    }

    pub fn cookie_consent_text(&self, field: &str) -> String {
        self.locale_value(&format!("cookie_consent_{field}"))
    }

    pub fn auth_image_side(&self) -> &'static str {
        if text(self.get("auth_image_side")) == Some("right") {
            "right"
        } else {
            "left"
        }
    }

    pub fn social_links(&self) -> Vec<(&'static str, String)> {
        let Some(Value::Object(social)) = self.get("social") else {
            return Vec::new();
        };

        SOCIAL_PLATFORMS
            .iter()
            .filter_map(|platform| non_empty(social.get(*platform)).map(|url| (*platform, url.to_owned())))
            .collect()
    }

    pub fn social_icon_variant(&self) -> &'static str {
        let saved = self.string("social_icon_variant");

        SOCIAL_ICON_VARIANTS
            .iter()
            .find(|variant| **variant == saved)
            .copied()
            .unwrap_or("solid")
    }

    pub fn all_menus(&self) -> Vec<Menu> {
        normalize_menus(self.get("menus"))
    }

    pub async fn currency(&self) -> laravel::Result<String> {
        match non_empty(self.get("currency")).filter(|code| currency_for(code).is_some()) {
            Some(code) => Ok(code.to_owned()),
            None => deduce_currency().await,
        }
    }

    pub async fn currency_symbol(&self) -> laravel::Result<String> {
        let code = self.currency().await?;

        Ok(currency_for(&code).map_or(code.clone(), |currency| currency.symbol.to_owned()))
    }

    pub async fn currency_decimals(&self) -> laravel::Result<usize> {
        Ok(currency_for(&self.currency().await?).map_or(2, |currency| currency.decimals))
    }

    pub async fn format_money(&self, amount: &Value) -> laravel::Result<String> {
        self.money_in(amount, "en").await
    }

    pub async fn local_money(&self, amount: &Value) -> laravel::Result<String> {
        self.money_in(amount, &localization::current_locale()).await
    }

    async fn money_in(&self, amount: &Value, locale: &str) -> laravel::Result<String> {
        Ok(match numeric(Some(amount)) {
            Some(amount) => prices::written(amount, &self.currency().await?, locale),
            None => String::new(),
        })
    }

    pub async fn interface_translation_locales(&self) -> laravel::Result<Vec<String>> {
        let default = localization::default_locale();
        let mut codes = localization::active_locale_codes().await?;
        codes.sort_by_key(|code| *code == default);

        Ok(codes)
    }

    pub async fn home_page(&self, published_only: bool) -> laravel::Result<Option<Page>> {
        let published = |query: laravel::db::Builder<Page>| {
            if published_only {
                query.filter(Page::published())
            } else {
                query
            }
        };

        if let Some(id) = numeric(self.get("home_page_id")) {
            let configured = published(Page::query()).filter(Page::id.eq(id as i64)).first().await?;

            if configured.is_some() {
                return Ok(configured);
            }
        }

        let home = Slug::query()
            .filter(Slug::sluggable_type.eq(<Page as crate::models::Content>::sluggable()) & Slug::slug.eq("home"))
            .select_column(Slug::sluggable_id);

        published(Page::query())
            .filter(Page::id.is_in(home))
            .order_by(Page::id)
            .first()
            .await
    }

    pub fn configured_home_page_id(&self) -> Option<i64> {
        numeric(self.get("home_page_id")).map(|id| id as i64)
    }

    pub async fn home_page_id(&self) -> laravel::Result<Option<i64>> {
        Ok(self.home_page(true).await?.map(|page| page.id))
    }

    pub async fn home_url(&self) -> laravel::Result<String> {
        let url = localization::url("/").await;
        if url == "/" {
            return Ok(url);
        }
        let reachable = self.has_home_page_in(&localization::current_locale()).await?;

        Ok(if reachable { url } else { "/".to_owned() })
    }

    pub async fn has_home_page_in(&self, locale: &str) -> laravel::Result<bool> {
        match self.home_page(true).await? {
            Some(home) => home.is_live_in_locale(Some(locale)).await,
            None => Ok(true),
        }
    }

    fn stored_image(&self, key: &str) -> Option<(&str, Option<&Value>)> {
        let item = self.get(key)?;
        let source = non_empty(item.get("source"))?;

        Some((source, item.get("crop")))
    }

    fn image_request(&self, key: &str, crop: &str, params: Map<String, Value>) -> Option<ImageRequest> {
        let (source, crops) = self.stored_image(key)?;
        let variant = crops
            .and_then(|crops| crops.get(crop))
            .filter(|variant| variant.is_object());

        Some(ImageRequest {
            source: source.to_owned(),
            options: match variant {
                Some(variant) => crop_string(Some(variant), &params),
                None => scale_string(&params),
            },
        })
    }

    pub fn logo_url(&self, role: &str, crop: &str, max_height: u32) -> Option<ImageRequest> {
        let (source, crops) = self.stored_image(role)?;
        let variant = crops
            .and_then(|crops| crops.get(crop))
            .filter(|variant| variant.is_object());
        let dimension = |key: &str| {
            variant
                .and_then(|variant| numeric(variant.get(key)))
                .unwrap_or_default() as i64
        };
        let mut options = vec![format!("h={max_height}"), "q=80".to_owned(), "fm=png".to_owned()];

        if dimension("crop_w") > 0 && dimension("crop_h") > 0 {
            options.push(format!(
                "crop={}-{}-{}-{}",
                dimension("crop_w"),
                dimension("crop_h"),
                dimension("crop_x"),
                dimension("crop_y")
            ));
        }

        Some(ImageRequest {
            source: source.to_owned(),
            options: options.join(","),
        })
    }

    pub fn favicon_url(&self, crop: &str) -> Option<ImageRequest> {
        self.image_request(
            "favicon",
            crop,
            json!({ "w": 192, "h": 192, "fm": "png" })
                .as_object()
                .cloned()
                .unwrap_or_default(),
        )
    }

    pub fn default_og_image_url(&self, crop: &str) -> Option<ImageRequest> {
        self.image_request(
            "default_og_image",
            crop,
            json!({ "w": 1200, "h": 630, "fm": "jpg" })
                .as_object()
                .cloned()
                .unwrap_or_default(),
        )
    }

    pub fn auth_image_url(&self, crop: &str) -> Option<ImageRequest> {
        self.image_request(
            "auth_image",
            crop,
            json!({ "w": 1200, "q": 80, "fm": "webp" })
                .as_object()
                .cloned()
                .unwrap_or_default(),
        )
    }
}
