use laravel::context;

use crate::models::Locale;

const LOCALE_KEY: &str = "locale";

pub fn default_locale() -> String {
    std::env::var("APP_LOCALE")
        .ok()
        .filter(|code| !code.is_empty())
        .unwrap_or_else(|| "en".to_owned())
}

pub fn current_locale() -> String {
    context::get_hidden(LOCALE_KEY).unwrap_or_else(default_locale)
}

pub fn set_current_locale(code: &str) {
    context::add_hidden(LOCALE_KEY, code.to_owned());
}

pub async fn with_locale<T>(code: &str, work: impl IntoFuture<Output = T>) -> T {
    let previous = current_locale();
    set_current_locale(code);
    let output = work.await;
    set_current_locale(&previous);

    output
}

pub async fn active_locale_codes() -> laravel::Result<Vec<String>> {
    Locale::query()
        .filter(Locale::active.eq(true))
        .order_by(Locale::id)
        .pluck(Locale::code)
        .await
}

pub async fn is_multilingual() -> laravel::Result<bool> {
    Ok(Locale::query().filter(Locale::active.eq(true)).count().await? > 1)
}
