use laravel::inertia::{self, Page, props};

pub async fn show() -> Page {
    inertia::render("Admin", props! {})
}

pub async fn account_security() -> Page {
    inertia::render("Admin", props! {})
}
