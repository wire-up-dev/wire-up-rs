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
}

#[derive(Debug, Clone, Section)]
pub struct ShareImages {
    #[env("WIREUP_OG_IMAGES")]
    pub enabled: Option<bool>,
    #[env("WIREUP_OG_PATH")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Pexels {
    #[env("PEXELS_API_KEY")]
    pub key: Option<String>,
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
}

#[derive(Debug, Clone, Section)]
pub struct Transfers {
    #[env("WIREUP_TRANSFER_PATH")]
    pub path: Option<String>,
}
