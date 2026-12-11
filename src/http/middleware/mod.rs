mod admin_access;
pub mod bot_block;
mod error_pages;
mod handle_inertia_requests;
mod localization;
pub mod mcp_token;
mod page_cache;
mod public_files;
mod redirects;
mod sentry_traces;
mod user_access;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use admin_access::{SECURITY_PATH, only_admins, redirect_signed_in, require_two_factor, two_factor_satisfied};
pub use bot_block::block_bots;
pub use error_pages::themed_errors;
pub use handle_inertia_requests::HandleInertiaRequests;
pub use localization::{set_locale, share_locale};
pub use mcp_token::{McpCaller, McpTokens, authenticate_mcp_token};
pub use page_cache::cache_public_pages;
pub use public_files::serve_public_files;
pub use redirects::serve_redirects;
pub use sentry_traces::trace_requests;
pub use user_access::{log_out_inactive_users, remember_activity_context, remember_error_address, track_user_access};

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
