#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingKind {
    Secret,
    Private,
    Exported,
}

pub struct Integration {
    pub key: &'static str,
    pub settings: &'static [(&'static str, SettingKind)],
}

use SettingKind::{Exported, Private, Secret};

pub const INTEGRATIONS: [Integration; 15] = [
    Integration {
        key: "stripe",
        settings: &[
            ("stripe_publishable_key", Private),
            ("stripe_secret_key", Secret),
            ("stripe_webhook_secret", Secret),
            ("stripe_webhook_endpoint_id", Private),
        ],
    },
    Integration {
        key: "pexels",
        settings: &[("pexels_api_key", Secret)],
    },
    Integration {
        key: "google-analytics",
        settings: &[
            ("google_analytics_id", Exported),
            ("google_analytics_property_id", Private),
            ("google_analytics_credentials", Secret),
        ],
    },
    Integration {
        key: "google-maps",
        settings: &[("google_maps_api_key", Secret)],
    },
    Integration {
        key: "slack",
        settings: &[("slack_webhook_url", Secret)],
    },
    Integration {
        key: "turnstile",
        settings: &[("turnstile_site_key", Private), ("turnstile_secret_key", Secret)],
    },
    Integration {
        key: "newsletter",
        settings: &[
            ("newsletter_provider", Private),
            ("newsletter_api_key", Secret),
            ("newsletter_list_id", Private),
            ("newsletter_double_opt_in", Private),
        ],
    },
    Integration {
        key: "assistant",
        settings: &[("ai_provider", Private), ("ai_api_key", Secret), ("ai_model", Exported)],
    },
    Integration {
        key: "mail",
        settings: &[
            ("mail_provider", Exported),
            ("mail_host", Private),
            ("mail_port", Exported),
            ("mail_username", Private),
            ("mail_password", Secret),
            ("mail_encryption", Private),
            ("mail_from_address", Private),
            ("mail_from_name", Private),
        ],
    },
    Integration {
        key: "offsite-backups",
        settings: &[
            ("offsite_endpoint", Private),
            ("offsite_region", Private),
            ("offsite_bucket", Private),
            ("offsite_folder", Private),
            ("offsite_access_key", Private),
            ("offsite_secret_key", Secret),
        ],
    },
    Integration {
        key: "error-reports",
        settings: &[
            ("error_report_email", Private),
            ("error_report_slack_webhook_url", Secret),
        ],
    },
    Integration {
        key: "remote-mcp",
        settings: &[("remote_mcp_enabled", Private)],
    },
    Integration {
        key: "booking-feed",
        settings: &[("booking_feed_token", Private)],
    },
    Integration {
        key: "sentry",
        settings: &[("sentry_dsn", Secret), ("sentry_traces_sample_rate", Private)],
    },
    Integration {
        key: "nightwatch",
        settings: &[
            ("nightwatch_token", Secret),
            ("nightwatch_ingest_uri", Private),
            ("nightwatch_request_sample_rate", Private),
        ],
    },
];

pub const MAIL_DISCONNECTS: [&str; 5] = [
    "mail_host",
    "mail_username",
    "mail_password",
    "mail_from_address",
    "mail_from_name",
];

pub const MAIL_REQUIRED_SETTINGS: [&str; 4] = ["mail_host", "mail_username", "mail_password", "mail_from_address"];

fn keys_where(matches: impl Fn(SettingKind) -> bool) -> Vec<&'static str> {
    INTEGRATIONS
        .iter()
        .flat_map(|integration| integration.settings.iter())
        .filter(|(_, kind)| matches(*kind))
        .map(|(key, _)| *key)
        .collect()
}

pub fn kind_of(key: &str) -> Option<SettingKind> {
    INTEGRATIONS
        .iter()
        .flat_map(|integration| integration.settings.iter())
        .find(|(setting, _)| *setting == key)
        .map(|(_, kind)| *kind)
}

pub fn is_secret(key: &str) -> bool {
    kind_of(key) == Some(Secret)
}

pub fn secret_keys() -> Vec<&'static str> {
    keys_where(|kind| kind == Secret)
}

pub fn owner_of(setting: &str) -> Option<&'static str> {
    INTEGRATIONS
        .iter()
        .find(|integration| integration.settings.iter().any(|(key, _)| *key == setting))
        .map(|integration| integration.key)
}

pub fn unexported_keys() -> Vec<&'static str> {
    keys_where(|kind| kind != Exported)
}

pub fn setting_keys() -> Vec<&'static str> {
    keys_where(|_| true)
}
