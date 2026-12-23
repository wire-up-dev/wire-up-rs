use laravel::db::Condition;
use laravel::model::{create, update};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::models::Block;
use crate::models::behaviours::Content;
use crate::services::{block_html_sanitizer, linked_blocks};

#[derive(Clone, Debug, Deserialize)]
pub struct BlockInput {
    pub id: Option<i64>,
    #[serde(rename = "type")]
    pub r#type: String,
    #[serde(default)]
    pub content: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BlockEntry {
    pub id: i64,
    #[serde(rename = "type")]
    pub r#type: String,
    pub position: u32,
    pub content: Value,
}

pub trait HasBlocks: Content {
    fn block_owner(&self) -> Condition {
        Block::blockable_type.eq(Self::blockable()) & Block::blockable_id.eq(self.key())
    }

    fn block_rows(&self) -> impl Future<Output = laravel::Result<Vec<Block>>> + Send {
        Block::query()
            .filter(self.block_owner())
            .order_by(Block::position)
            .order_by(Block::id)
            .get()
    }

    fn block_entries(&self) -> impl Future<Output = laravel::Result<Vec<BlockEntry>>> + Send {
        async move {
            Ok(self
                .block_rows()
                .await?
                .into_iter()
                .map(|block| BlockEntry {
                    id: block.id,
                    r#type: block.r#type,
                    position: block.position,
                    content: block.content.unwrap_or_else(|| Value::Object(Map::new())),
                })
                .collect())
        }
    }

    fn update_blocks(&self, blocks: &[BlockInput]) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let kept = blocks.iter().filter_map(|block| block.id).collect::<Vec<_>>();

            let removed = self.block_owner() & Block::id.is_not_in(kept);
            let removed_ids: Vec<i64> = Block::query().filter(removed.clone()).pluck(Block::id).await?;
            linked_blocks::keep_copies(&removed_ids).await?;
            Block::query().filter(removed).delete().await?;

            for (position, block) in blocks.iter().enumerate() {
                let position = u32::try_from(position).unwrap_or(u32::MAX);
                let content = Value::Object(block_html_sanitizer::for_block(&block.r#type, block.content.clone()));
                let existing = match block.id {
                    Some(id) => {
                        Block::query()
                            .filter(self.block_owner() & Block::id.eq(id))
                            .first()
                            .await?
                    }
                    None => None,
                };

                match existing {
                    Some(mut existing) => {
                        update!(existing {
                            r#type: block.r#type.clone(),
                            position,
                            content: Some(content)
                        })
                        .await?;
                    }
                    None => {
                        create!(Block {
                            blockable_type: Self::blockable(),
                            blockable_id: self.key(),
                            r#type: block.r#type.clone(),
                            position,
                            content,
                        })
                        .await?;
                    }
                }
            }

            Ok(())
        }
    }

    fn delete_blocks(&self) -> impl Future<Output = laravel::Result<u64>> + Send {
        async move {
            let ids: Vec<i64> = Block::query().filter(self.block_owner()).pluck(Block::id).await?;
            linked_blocks::keep_copies(&ids).await?;

            Block::query().filter(self.block_owner()).delete().await
        }
    }
}
