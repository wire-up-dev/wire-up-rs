use std::collections::{BTreeMap, BTreeSet};

use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::BlockType;
use crate::localization;
use crate::models::behaviours::{HasBlocks, HasPublishing};
use crate::models::{Block, HasSlugs, Media, Page, Record};
use crate::services::media_urls::ImageSize;
use crate::services::site_settings::{AUTH_LINK_PREFIX, SiteSettings};
use crate::services::{linked_blocks, previews};

#[derive(Clone, Debug, Default, Serialize)]
pub struct BlockView {
    pub id: i64,
    pub r#type: String,
    pub view: String,
    pub content: Value,
    pub anchor: String,
    pub wrapper_class: String,
    pub pad: String,
    pub owner: &'static str,
    pub locale: String,
    pub fallback_locale: String,
    pub links: BTreeMap<String, String>,
    pub alts: BTreeMap<String, String>,
    pub sizes: BTreeMap<String, ImageSize>,
    pub private_sources: Vec<String>,
    pub maps_key: String,
    pub data: Value,
    pub created_at: String,
}

#[derive(Clone, Copy)]
pub enum BlockOwner<'a> {
    Page(&'a Page),
    Record(&'a Record),
    Sample,
}

impl BlockOwner<'_> {
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Page(_) | Self::Sample => "page",
            Self::Record(_) => "record",
        }
    }

    async fn rows(&self) -> laravel::Result<Vec<BlockRow>> {
        let rows = match self {
            Self::Page(page) => page.block_rows().await?,
            Self::Record(record) => record.block_rows().await?,
            Self::Sample => return Ok(previews::sample_blocks()),
        };

        Ok(rows.into_iter().map(BlockRow::from).collect())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BlockRow {
    pub id: i64,
    pub r#type: String,
    pub content: Option<Value>,
    pub created_at: Timestamp,
}

impl From<Block> for BlockRow {
    fn from(block: Block) -> Self {
        Self {
            id: block.id,
            r#type: block.r#type,
            content: block.content,
            created_at: block.created_at,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SiteRequest {
    pub query: Vec<(String, String)>,
    pub is_guest: bool,
    pub member: Option<(String, String)>,
}

impl SiteRequest {
    pub fn param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct PageContent {
    pub class: String,
    pub has_code: bool,
    pub blocks: Vec<BlockView>,
}

struct Spacing {
    gap: &'static str,
    bottom: &'static str,
    pad: &'static str,
    flush_top: &'static str,
    flush_bottom: &'static str,
    space_top: &'static str,
}

fn spacing(name: &str) -> Spacing {
    match name {
        "small" => Spacing {
            gap: "gap-12",
            bottom: "mb-24",
            pad: "py-12",
            flush_top: "-mt-12",
            flush_bottom: "-mb-12",
            space_top: "pt-12",
        },
        "large" => Spacing {
            gap: "gap-20",
            bottom: "mb-40",
            pad: "py-20",
            flush_top: "-mt-20",
            flush_bottom: "-mb-20",
            space_top: "pt-20",
        },
        _ => Spacing {
            gap: "gap-16",
            bottom: "mb-32",
            pad: "py-16",
            flush_top: "-mt-16",
            flush_bottom: "-mb-16",
            space_top: "pt-16",
        },
    }
}

pub async fn page_content(owner: BlockOwner<'_>, request: &SiteRequest) -> laravel::Result<PageContent> {
    let rows = owner.rows().await?;

    page_content_from(owner, rows, request).await
}

pub async fn page_content_from(
    owner: BlockOwner<'_>,
    rows: Vec<BlockRow>,
    request: &SiteRequest,
) -> laravel::Result<PageContent> {
    let rows = linked_blocks::resolved(rows).await?;
    let settings = SiteSettings::current().await?;
    let spacing = spacing(&settings.block_spacing());
    let space_top = settings.block_space_top();
    let last_index = rows.len().saturating_sub(1);
    let locale = localization::current_locale();
    let fallback_locale = localization::default_locale();

    let mut blocks = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        let content = match row.content {
            Some(Value::Object(map)) => Value::Object(map),
            _ => Value::Object(Map::new()),
        };
        let block_type = BlockType::from_value(&row.r#type);
        let anchor = match (block_type, content.get("anchor")) {
            (Some(block_type), Some(anchor)) if block_type.has_anchor() => scalar_string(anchor).trim().to_owned(),
            _ => String::new(),
        };
        let full_width_hero = block_type == Some(BlockType::Hero)
            && content.get("width").and_then(Value::as_str).unwrap_or("full") != "container";
        let flush = full_width_hero
            && content
                .get("flush")
                .is_none_or(|flush| flush.is_null() || truthy(flush));

        let wrapper_class = [
            (!anchor.is_empty()).then_some("scroll-mt-24"),
            (space_top && index == 0 && !full_width_hero).then_some(spacing.space_top),
            (flush && index > 0).then_some(spacing.flush_top),
            (flush && index < last_index).then_some(spacing.flush_bottom),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");

        let references = resolve_references(&content, &settings).await?;
        let data = super::data::resolve(block_type, &content, row.id, owner, request).await?;

        blocks.push(BlockView {
            id: row.id,
            created_at: crate::services::seo::atom(row.created_at),
            data,
            view: block_type.map(BlockType::frontend_view).unwrap_or_default(),
            r#type: row.r#type,
            maps_key: if block_type == Some(BlockType::Location) {
                settings.google_maps_api_key()
            } else {
                String::new()
            },
            content,
            anchor,
            wrapper_class,
            pad: spacing.pad.to_owned(),
            owner: owner.kind(),
            locale: locale.clone(),
            fallback_locale: fallback_locale.clone(),
            links: references.links,
            alts: references.alts,
            sizes: references.sizes,
            private_sources: references.private_sources,
        });
    }

    Ok(PageContent {
        has_code: blocks
            .iter()
            .any(|block: &BlockView| block.r#type == BlockType::Code.value()),
        class: format!("flex w-full flex-col {} {}", spacing.gap, spacing.bottom),
        blocks,
    })
}

fn truthy(value: &Value) -> bool {
    crate::models::behaviours::truthy(value)
}

pub fn scalar_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(true) => "1".to_owned(),
        _ => String::new(),
    }
}

#[derive(Default)]
struct References {
    links: BTreeMap<String, String>,
    alts: BTreeMap<String, String>,
    sizes: BTreeMap<String, ImageSize>,
    private_sources: Vec<String>,
}

async fn resolve_references(content: &Value, settings: &SiteSettings) -> laravel::Result<References> {
    let mut link_values = BTreeSet::new();
    let mut sources = BTreeSet::new();
    collect_references(content, &mut link_values, &mut sources);

    let mut references = References::default();
    let page_ids: Vec<i64> = link_values
        .iter()
        .filter(|value| !value.starts_with(AUTH_LINK_PREFIX))
        .filter_map(|value| value.parse().ok())
        .collect();

    if !page_ids.is_empty() {
        let live = Page::query()
            .filter(Page::id.is_in(page_ids) & Page::published_in_locale(None).await?)
            .get()
            .await?;
        for page in live {
            let slug = page.slug().await?;
            references
                .links
                .insert(page.id.to_string(), localization::url(&format!("/{slug}")).await);
        }
    }

    for value in link_values.iter().filter(|value| value.starts_with(AUTH_LINK_PREFIX)) {
        if let Some(url) = settings.resolve_auth_link(value).await {
            references.links.insert(value.clone(), url);
        }
    }

    if !sources.is_empty() {
        for media in Media::query().filter(Media::source.is_in(sources)).get().await? {
            if media.is_private {
                references.private_sources.push(media.source.clone());
            }
            if let Some(size) = ImageSize::of(&media) {
                references.sizes.insert(media.source.clone(), size);
            }
            references.alts.insert(media.source, media.alt_text.unwrap_or_default());
        }
    }

    Ok(references)
}

fn collect_references(value: &Value, links: &mut BTreeSet<String>, sources: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(source)) = map.get("source") {
                sources.insert(source.clone());
            }

            if let Some(Value::Object(link)) = map.get("link")
                && link.get("type").and_then(Value::as_str) == Some("page")
            {
                let target = link
                    .get("value")
                    .map(scalar_string)
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if !target.is_empty() {
                    links.insert(target);
                }
            }

            map.values().for_each(|child| collect_references(child, links, sources));
        }
        Value::Array(items) => items.iter().for_each(|child| collect_references(child, links, sources)),
        _ => {}
    }
}
