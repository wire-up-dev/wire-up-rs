use laravel::cache;
use laravel::time::ToSpan;

pub const VERSION_KEY: &str = "page-cache:version";

pub async fn version() -> laravel::Result<i64> {
    cache::increment_or_add(VERSION_KEY, 0, 3650.days()).await
}

pub async fn flush() -> laravel::Result<()> {
    cache::increment_or_add(VERSION_KEY, 1, 3650.days()).await?;

    Ok(())
}
