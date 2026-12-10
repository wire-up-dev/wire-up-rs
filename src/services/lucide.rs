use laravel::cache;
use laravel::http::client;
use laravel::time::ToSpan;

use crate::services::svg_sanitizer;

pub const VERSION: &str = "1.24.0";

pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub async fn svg(name: &str) -> Option<String> {
    let name = name.trim().to_lowercase();

    if !is_valid_name(&name) {
        return None;
    }

    let cache_key = format!("lucide:svg:{VERSION}:{name}");

    if let Ok(Some(cached)) = cache::get::<String>(&cache_key).await {
        return Some(cached);
    }

    let response = client::get(format!("https://unpkg.com/lucide-static@{VERSION}/icons/{name}.svg"))
        .timeout(10.seconds())
        .await
        .ok()?;

    if !response.successful() {
        return None;
    }

    let clean = svg_sanitizer::sanitize(&response.text()).ok()?.trim().to_owned();

    if !clean.contains("<svg") {
        return None;
    }

    cache::put(&cache_key, &clean, 3650.days()).await.ok();

    Some(clean)
}
