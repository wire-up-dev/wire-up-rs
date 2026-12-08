mod handle_inertia_requests;
mod localization;
mod redirects;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use localization::{set_locale, share_locale};
pub use redirects::serve_redirects;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
