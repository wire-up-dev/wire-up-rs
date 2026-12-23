use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct MediaUploads {
    #[env("MEDIA_MAX_UPLOAD_KILOBYTES")]
    pub max_upload_kilobytes: Option<u64>,
    #[env("MEDIA_TRANSFORM_CACHE_MAX_MEGABYTES")]
    pub transform_cache_max_megabytes: Option<u64>,
    #[env("WIREUP_IMAGE_CACHE_PATH")]
    pub transform_cache_path: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct ShareImages {
    #[env("WIREUP_OG_IMAGES")]
    pub enabled: Option<bool>,
    #[env("WIREUP_OG_PATH")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct SiteFonts {
    #[env("WIREUP_LOCAL_FONTS")]
    pub enabled: Option<bool>,
    #[env("WIREUP_FONTS_PATH")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Pexels {
    #[env("PEXELS_API_KEY")]
    pub key: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct GoogleAnalytics {
    #[env("GOOGLE_ANALYTICS_PROPERTY_ID")]
    pub property_id: Option<String>,
    #[env("GOOGLE_ANALYTICS_CREDENTIALS")]
    pub credentials: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Slack {
    #[env("SLACK_WEBHOOK_URL")]
    pub webhook_url: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct BotBlock {
    #[env("LARAVEL_BOT_BLOCK_ENABLE")]
    pub enabled: Option<bool>,
    #[env("LARAVEL_BOT_BLOCK_RESPONSE_CODE", default = 403)]
    pub response_code: u16,
    #[env("LARAVEL_BOT_BLOCK_MONITOR_KEY")]
    pub monitor_key: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Backups {
    #[env("WIREUP_BACKUP_PATH")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Updates {
    #[env("WIREUP_RELEASES_REPO")]
    pub repository: Option<String>,
    #[env("WIREUP_BINARY_PATH")]
    pub binary: Option<String>,
    #[env("WIREUP_BUILD_PATH")]
    pub build: Option<String>,
    #[env("WIREUP_VIEWS_PATH")]
    pub views: Option<String>,
    #[env("WIREUP_UPDATES_PATH")]
    pub work: Option<String>,
    #[env("WIREUP_SERVER_UPDATE_LOCK")]
    pub lock: Option<String>,
    #[env("WIREUP_RELEASE_SIGNERS")]
    pub signers: Option<String>,
    #[env("WIREUP_UPDATE_STEP_SECONDS", default = 1200)]
    pub step_seconds: u64,
    #[env("WIREUP_UPDATE_LOCK_POLL_SECONDS", default = 15)]
    pub lock_poll_seconds: u64,
}

#[derive(Debug, Clone, Section)]
pub struct Transfers {
    #[env("WIREUP_TRANSFER_PATH")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Proxies {
    #[env("TRUSTED_PROXIES")]
    pub trusted: Option<String>,
}

impl Proxies {
    pub fn addresses(&self) -> Vec<String> {
        let mut addresses = vec!["127.0.0.1".to_owned(), "::1".to_owned()];
        addresses.extend(
            self.trusted
                .as_deref()
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|address| !address.is_empty())
                .map(str::to_owned),
        );

        addresses
    }
}
