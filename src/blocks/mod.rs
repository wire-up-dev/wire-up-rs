pub mod color;
mod data;
pub mod heading;
pub mod markdown;
pub mod schema;
pub mod template;
mod types;
mod view;

pub use types::{BlockType, block_breaks_to_spaces};
pub use view::{BlockOwner, BlockView, PageContent, SiteRequest, page_content, scalar_string};
