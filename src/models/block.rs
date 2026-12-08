use laravel::model::{Faker, IntoCreate, MorphTo, MorphType, create, factory, model, morph};
use laravel::time::Timestamp;

use crate::models::{Page, Record};

#[morph]
pub enum Blockable {
    Page(Page),
    Record(Record),
}

#[model]
pub struct Block {
    pub id: i64,
    pub blockable_type: MorphType<Blockable>,
    pub blockable_id: i64,
    pub r#type: String,
    #[default]
    pub position: u32,
    pub content: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[morph_to]
    pub blockable: MorphTo<Blockable>,
}

#[factory(Block)]
pub struct BlockFactory;

impl BlockFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Block> {
        create!(Block {
            blockable: Page::factory(),
            r#type: "text",
        })
    }
}
