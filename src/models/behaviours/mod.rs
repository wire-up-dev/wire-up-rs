mod blocks;
mod categories;
mod layout;
mod media;
mod publishing;
mod revisions;
mod seo;
mod slugs;
mod translations;
pub mod userstamps;

use laravel::model::{Column, Model, MorphType};
use laravel::time::Timestamp;
use serde_json::Value;

pub use blocks::{BlockEntry, BlockInput, HasBlocks};
pub use categories::HasCategories;
pub use layout::{PageLayout, normalize_layout, sanitize_custom_css};
pub use media::{HasMedia, ImageRequest, MediaItemInput, crop_string, image_format_for, media_in};
pub use publishing::{HasPublishing, PublishingStatus, UNPUBLISH_AT, unpublish_text, with_unpublish_at};
pub use revisions::{
    DELETED_SOURCE, DRAFT_SOURCE, HasRevisions, REVISIONS_KEPT, RevisionSource, normalize_snapshot, snapshot_hash,
};
pub use seo::{HasSeo, block_plain_text, excerpt, html_to_text, strip_tags};
pub use slugs::{HasSlugs, RESERVED_PAGE_SLUGS};
pub use translations::{HasTranslations, TranslatedTexts, pick_translation};

use crate::models::{Blockable, Categorizable, ContentStatus, MediaOwner, Revisionable, Sluggable, Translatable};

pub trait Content: Model<Key = i64> + Send + Sync + 'static {
    fn key(&self) -> i64;

    fn key_column() -> Column<Self, i64>;

    fn status_column() -> Column<Self, ContentStatus>;

    fn published_at_column() -> Column<Self, Option<Timestamp>>;

    fn metadata_column() -> Column<Self, Option<Value>>;

    fn metadata(&self) -> Option<&Value>;

    fn status(&self) -> ContentStatus;

    fn published_at(&self) -> Option<Timestamp>;

    fn created_by(&self) -> Option<i64>;

    fn updated_by(&self) -> Option<i64>;

    fn updated_at(&self) -> Timestamp;

    fn translatable() -> MorphType<Translatable>;

    fn sluggable() -> MorphType<Sluggable>;

    fn blockable() -> MorphType<Blockable>;

    fn revisionable() -> MorphType<Revisionable>;

    fn media_owner() -> MorphType<MediaOwner>;

    fn categorizable() -> MorphType<Categorizable>;

    fn resolved_layout(&self) -> PageLayout {
        self.metadata()
            .and_then(|metadata| metadata.get("layout"))
            .map_or_else(PageLayout::default, normalize_layout)
    }

    fn revision_data(&self) -> Option<Value> {
        None
    }
}

pub async fn delete_owned<C>(content: &C) -> laravel::Result<()>
where
    C: HasTranslations + HasSlugs + HasBlocks + HasRevisions + HasMedia + HasCategories,
{
    delete_current(content).await?;
    content.delete_revisions().await?;

    Ok(())
}

pub async fn delete_current<C>(content: &C) -> laravel::Result<()>
where
    C: HasTranslations + HasSlugs + HasBlocks + HasRevisions + HasMedia + HasCategories,
{
    content.delete_translations().await?;
    content.delete_slugs().await?;
    content.delete_blocks().await?;
    content.detach_media().await?;
    content.detach_categories().await?;

    Ok(())
}

pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}
