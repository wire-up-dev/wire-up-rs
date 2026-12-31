use laravel::str::Str;

use crate::localization::t;

const SCREENS: [(&str, &str); 26] = [
    ("home_page_id", "Homepage"),
    ("contact_email", "Communication email"),
    ("currency", "Currency"),
    ("allow_registration", "Sign-ups"),
    ("require_two_factor", "Two-factor authentication for staff"),
    ("page_cache", "Page speed"),
    ("auto_update", "Automatic updates"),
    ("ui_translations", "Translations"),
    ("title", "Site title"),
    ("description", "Tagline"),
    ("favicon", "Favicon"),
    ("default_og_image", "Default share image"),
    ("noindex", "Search engine indexing"),
    ("social", "Social links"),
    ("social_icon_variant", "Social links"),
    ("menus", "Menus"),
    ("colors", "Colors"),
    ("colors_dark", "Colors"),
    ("theme", "Theme colors"),
    ("theme_dark", "Dark mode"),
    ("custom_css", "Custom CSS"),
    ("head_scripts", "Custom code"),
    ("body_scripts", "Custom code"),
    ("pexels_api_key", "Pexels"),
    ("google_maps_api_key", "Google Maps"),
    ("slack_webhook_url", "Slack"),
];

const GROUPS: [(&str, &str); 24] = [
    ("backup", "Backups"),
    ("offsite_", "Off-site backups"),
    ("booking_", "Availability"),
    ("shop_", "Shop"),
    ("mail_", "Email"),
    ("stripe_", "Stripe"),
    ("turnstile_", "Cloudflare Turnstile"),
    ("newsletter_", "Newsletter"),
    ("google_analytics_", "Google Analytics"),
    ("cookie_consent_", "Cookie consent"),
    ("error_report_", "Error reports"),
    ("sentry_", "Monitoring"),
    ("header_", "Header"),
    ("logo_header", "Header"),
    ("footer_", "Footer"),
    ("logo_footer", "Footer"),
    ("auth_", "Auth pages"),
    ("heading_", "Fonts"),
    ("body_", "Fonts"),
    ("block_", "Layout"),
    ("container", "Layout"),
    ("gutter", "Layout"),
    ("list_indent", "Layout"),
    ("page_transitions", "Page transitions"),
];

fn screen_name(key: &str) -> Option<&'static str> {
    SCREENS
        .iter()
        .find(|(name, _)| *name == key)
        .or_else(|| GROUPS.iter().find(|(prefix, _)| key.starts_with(prefix)))
        .map(|(_, label)| *label)
}

pub async fn changed<'a>(keys: impl Iterator<Item = &'a str>) -> String {
    let mut names: Vec<String> = Vec::new();

    for key in keys {
        let name = match screen_name(key) {
            Some(label) => t(label).await,
            None => key.headline(),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }

    names.join(", ")
}
