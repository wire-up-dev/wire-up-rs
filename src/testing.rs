use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn create_on_sqlite() -> Application {
    configure_on_sqlite().create()
}

pub fn configure_on_sqlite() -> ApplicationBuilder {
    configure().with_env("DATABASE_URL", "sqlite::memory:")
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_KEY", "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WIREUP_BACKUP_PATH", "storage/framework/testing/backups/shared"),
            ("WIREUP_LOCAL_FONTS", "false"),
            ("WIREUP_TRANSFER_PATH", "storage/framework/testing/transfers"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_env(
            "WIREUP_OG_PATH",
            format!("storage/framework/testing/og/{}", laravel::str::random(16)),
        )
        .with_env(
            "WIREUP_IMAGE_CACHE_PATH",
            format!("storage/framework/testing/images/{}", laravel::str::random(16)),
        )
        .with_env(
            "WIREUP_FONTS_PATH",
            format!("storage/framework/testing/fonts/{}", laravel::str::random(16)),
        )
        .refresh_database()
}
