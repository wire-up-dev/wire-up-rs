pub mod color;
pub mod heading;
pub mod template;
mod types;
mod view;

pub use types::{BlockType, block_breaks_to_spaces};
pub use view::{BlockView, PageContent, page_content, scalar_string};
