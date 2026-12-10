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
