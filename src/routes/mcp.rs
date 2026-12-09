use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::mcp;
use crate::http::middleware::{McpTokens, authenticate_mcp_token};

pub fn routes(route: &mut Router) {
    route
        .any("/mcp", mcp::handle)
        .middleware(authenticate_mcp_token)
        .middleware(Authenticate::via::<McpTokens>());
}
