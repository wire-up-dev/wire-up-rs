use std::collections::HashSet;

use laravel::validation::InvalidInput;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::blocks::BlockType;
use crate::localization;
use crate::models::behaviours::{BlockEntry, BlockInput};
use crate::services::admin_shell::Access;
use crate::services::block_editor::check_blocks;
use crate::services::block_media;
use crate::services::content_actions::ManagedContent;
use crate::services::content_saving::{self, ContentChanges, Saved};
use crate::services::linked_blocks;
use crate::services::menu_resolver::MENU_ICONS;
use crate::services::redirects::Movable;

const REPEATING_KEYS: [&str; 2] = ["items", "customFields"];
const LIST_KEYS: [&str; 7] = [
    "sources",
    "recordIds",
    "media",
    "labels",
    "files",
    "fields",
    "customFields",
];
const LINK_KEYS: [&str; 2] = ["block", "anchor"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Update,
    Add,
    Remove,
    Move,
    UpdateItem,
    AddItem,
    RemoveItem,
}

impl Action {
    pub const ALL: [Self; 7] = [
        Self::Update,
        Self::Add,
        Self::Remove,
        Self::Move,
        Self::UpdateItem,
        Self::AddItem,
        Self::RemoveItem,
    ];

    pub fn value(self) -> &'static str {
        match self {
            Self::Update => "update",
            Self::Add => "add",
            Self::Remove => "remove",
            Self::Move => "move",
            Self::UpdateItem => "update-item",
            Self::AddItem => "add-item",
            Self::RemoveItem => "remove-item",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct BlockChange {
    pub action: Action,
    pub block: Option<Value>,
    pub item: Option<Value>,
    #[serde(rename = "type")]
    pub r#type: Option<String>,
    pub after: Option<Value>,
    pub before: Option<Value>,
    pub content: Option<Map<String, Value>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditedBlock {
    pub id: Option<i64>,
    pub name: String,
    pub r#type: String,
    pub content: Map<String, Value>,
}

impl From<&BlockEntry> for EditedBlock {
    fn from(block: &BlockEntry) -> Self {
        Self {
            id: Some(block.id),
            name: block.id.to_string(),
            r#type: block.r#type.clone(),
            content: block.content.as_object().cloned().unwrap_or_default(),
        }
    }
}

pub enum Edited {
    Saved(Saved),
    Refused(String),
}

fn text_of(id: &Value) -> String {
    id.as_str().map_or_else(|| id.to_string(), str::to_owned)
}

fn given(id: Option<&Value>) -> Option<&Value> {
    id.filter(|id| !id.is_null() && id.as_str() != Some(""))
}

fn item_id(item: &Value) -> String {
    given(item.get("id")).map(text_of).unwrap_or_default()
}

fn wrap_text(value: Value, default: &Value, key: &str, locale: &str) -> Value {
    match (value, default) {
        (Value::String(text), Value::Array(empty)) if empty.is_empty() && !LIST_KEYS.contains(&key) => {
            json!({ locale: text })
        }
        (Value::Array(items), Value::Array(defaults)) if !defaults.is_empty() => items
            .into_iter()
            .map(|item| wrap_text(item, &defaults[0], key, locale))
            .collect(),
        (Value::Object(map), Value::Object(defaults)) => map
            .into_iter()
            .map(|(key, child)| {
                let child = match defaults.get(&key) {
                    Some(default) => wrap_text(child, default, &key, locale),
                    None => child,
                };

                (key, child)
            })
            .collect(),
        (value, _) => value,
    }
}

fn localized(content: Map<String, Value>, default: &Value) -> Map<String, Value> {
    let locale = localization::default_locale();

    content
        .into_iter()
        .map(|(key, child)| {
            let child = wrap_text(child, &default[key.as_str()], &key, &locale);

            (key, child)
        })
        .collect()
}

fn default_content(block_type: &str) -> Value {
    BlockType::from_value(block_type).map_or(Value::Null, BlockType::default_content)
}

fn default_item(block_type: &str) -> Option<Value> {
    BlockType::from_value(block_type).and_then(BlockType::default_item)
}

fn is_other_media(current: &Map<String, Value>, change: &Map<String, Value>) -> bool {
    ["id", "source"]
        .iter()
        .any(|key| change.contains_key(*key) && current.get(*key) != change.get(*key))
}

fn merge(current: &mut Map<String, Value>, change: Map<String, Value>) {
    for (key, value) in change {
        match (current.get_mut(&key), value) {
            (Some(Value::Object(existing)), Value::Object(value)) if !is_other_media(existing, &value) => {
                merge(existing, value);
            }
            (_, value) => {
                current.insert(key, value);
            }
        }
    }
}

fn items(content: &Map<String, Value>) -> &[Value] {
    content
        .get("items")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn item_position(block: &EditedBlock, id: &Value) -> Result<usize, String> {
    let wanted = text_of(id);
    let ids: Vec<String> = items(&block.content).iter().map(item_id).collect();

    ids.iter().position(|id| *id == wanted).ok_or_else(|| {
        let listed = if ids.is_empty() {
            "It has no items.".to_owned()
        } else {
            format!("Its items are: {}.", ids.join(", "))
        };

        format!("block {} has no item {id}. {listed}", block.name)
    })
}

struct Blocks(Vec<EditedBlock>);

impl Blocks {
    fn find(&self, id: Option<&Value>) -> Result<usize, String> {
        let id = given(id).ok_or(
            "pass \"block\" with the id of the block to change. Use get-page or get-record with \"outline\": true to see them.",
        )?;
        let wanted = text_of(id);

        self.0
            .iter()
            .position(|block| block.name == wanted)
            .ok_or_else(|| self.missing(id))
    }

    fn missing(&self, id: &Value) -> String {
        if self.0.is_empty() {
            return format!("there is no block {id}. There are no blocks.");
        }
        let names: Vec<String> = self
            .0
            .iter()
            .map(|block| format!("{} ({})", block.name, block.r#type))
            .collect();

        format!("there is no block {id}. The blocks are: {}.", names.join(", "))
    }

    fn target(&self, change: &BlockChange) -> Result<usize, String> {
        match (given(change.after.as_ref()), given(change.before.as_ref())) {
            (Some(after), _) => Ok(self.find(Some(after))? + 1),
            (None, Some(before)) => self.find(Some(before)),
            (None, None) => Ok(self.0.len()),
        }
    }

    fn own(&self, change: &BlockChange) -> Result<usize, String> {
        let position = self.find(change.block.as_ref())?;
        let block = &self.0[position];

        if block.r#type == BlockType::Linked.value() {
            let original = block.content.get("block").unwrap_or(&Value::Null);

            return Err(format!(
                "block {} shows block {original} from another page or record. Change block {original} there instead.",
                block.name
            ));
        }

        Ok(position)
    }

    fn own_item(&self, change: &BlockChange) -> Result<(usize, usize), String> {
        let position = self.own(change)?;
        let item = given(change.item.as_ref()).ok_or("pass \"item\" with the id of the item to change.")?;

        Ok((position, item_position(&self.0[position], item)?))
    }

    fn items_of(&mut self, position: usize) -> &mut Vec<Value> {
        let items = self.0[position].content.entry("items").or_insert_with(|| json!([]));
        if !items.is_array() {
            *items = json!([]);
        }

        items.as_array_mut().expect("items is a list")
    }

    fn update(&mut self, change: &BlockChange) -> Result<(), String> {
        let content = change.content.clone().unwrap_or_default();
        let only_link = content.keys().all(|key| LINK_KEYS.contains(&key.as_str()));
        let position = if only_link {
            self.find(change.block.as_ref())?
        } else {
            self.own(change)?
        };
        let block = &mut self.0[position];
        merge(&mut block.content, localized(content, &default_content(&block.r#type)));

        Ok(())
    }

    fn add(&mut self, change: &BlockChange, number: usize) -> Result<(), String> {
        let block_type = change
            .r#type
            .as_deref()
            .and_then(BlockType::from_value)
            .ok_or_else(|| format!("pass \"type\", one of: {}.", BlockType::values().join(", ")))?;
        let position = self.target(change)?;
        self.0.insert(
            position,
            EditedBlock {
                id: None,
                name: format!("new-{number}"),
                r#type: block_type.value().to_owned(),
                content: change.content.clone().unwrap_or_default(),
            },
        );

        Ok(())
    }

    fn remove(&mut self, change: &BlockChange) -> Result<(), String> {
        let position = self.find(change.block.as_ref())?;
        self.0.remove(position);

        Ok(())
    }

    fn reorder(&mut self, change: &BlockChange) -> Result<(), String> {
        let position = self.find(change.block.as_ref())?;
        let anchor = given(change.after.as_ref())
            .or(given(change.before.as_ref()))
            .ok_or("pass \"after\" or \"before\" with the id of the block to move it next to.")?;
        if self.find(Some(anchor))? == position {
            return Err("a block can’t be moved next to itself.".to_owned());
        }
        let block = self.0.remove(position);
        let target = self.target(change)?;
        self.0.insert(target, block);

        Ok(())
    }

    fn update_item(&mut self, change: &BlockChange) -> Result<(), String> {
        let (position, index) = self.own_item(change)?;
        let template = default_item(&self.0[position].r#type).unwrap_or_default();
        let values = localized(change.content.clone().unwrap_or_default(), &template);
        let item = &mut self.items_of(position)[index];
        let mut merged = item.as_object().cloned().unwrap_or_default();
        merge(&mut merged, values);
        *item = Value::Object(merged);

        Ok(())
    }

    fn add_item(&mut self, change: &BlockChange) -> Result<(), String> {
        let position = self.own(change)?;
        let block = &self.0[position];
        let (name, block_type) = (&block.name, &block.r#type);
        let template = default_item(block_type)
            .ok_or_else(|| format!("block {name} is a {block_type} block, which has no items."))?;
        let index = match (given(change.after.as_ref()), given(change.before.as_ref())) {
            (Some(after), _) => item_position(block, after)? + 1,
            (None, Some(before)) => item_position(block, before)?,
            (None, None) => items(&block.content).len(),
        };
        let most = BlockType::from_value(block_type).and_then(BlockType::max_items);
        if let Some(most) = most.filter(|most| items(&block.content).len() >= *most) {
            return Err(format!(
                "block {name} already has {most} items, the most a {block_type} block takes."
            ));
        }
        let values = localized(change.content.clone().unwrap_or_default(), &template);
        self.items_of(position).insert(index, Value::Object(values));

        Ok(())
    }

    fn remove_item(&mut self, change: &BlockChange) -> Result<(), String> {
        let (position, index) = self.own_item(change)?;
        self.items_of(position).remove(index);

        Ok(())
    }
}

pub fn apply(blocks: Vec<EditedBlock>, changes: &[BlockChange]) -> Result<Vec<EditedBlock>, String> {
    let mut blocks = Blocks(blocks);

    for (index, change) in changes.iter().enumerate() {
        let number = index + 1;
        match change.action {
            Action::Update => blocks.update(change),
            Action::Add => blocks.add(change, number),
            Action::Remove => blocks.remove(change),
            Action::Move => blocks.reorder(change),
            Action::UpdateItem => blocks.update_item(change),
            Action::AddItem => blocks.add_item(change),
            Action::RemoveItem => blocks.remove_item(change),
        }
        .map_err(|problem| format!("Change {number} ({}): {problem}", change.action.value()))?;
    }

    Ok(blocks.0)
}

fn with_item_ids(mut content: Map<String, Value>) -> Map<String, Value> {
    for key in REPEATING_KEYS {
        let items = content.get_mut(key).and_then(Value::as_array_mut);
        for item in items.into_iter().flatten().filter(|item| item.is_object()) {
            if given(item.get("id")).is_none() {
                item["id"] = json!(laravel::str::uuid().to_string());
            }
        }
    }

    content
}

fn item_problems(label: &str, block: &EditedBlock) -> (Vec<String>, bool) {
    let (mut problems, mut bad_icon) = (Vec::new(), false);
    let mut seen = HashSet::new();

    for item in items(&block.content) {
        let id = item_id(item);
        let icon = item["icon"].as_str().unwrap_or_default();
        let shows_icon = block.r#type == BlockType::FeatureCards.value() && item["media"] == "icon";
        if shows_icon && !icon.is_empty() && !MENU_ICONS.contains(&icon) {
            problems.push(format!("{label}, item \"{id}\": there is no icon called \"{icon}\"."));
            bad_icon = true;
        }
        if !seen.insert(id.clone()) {
            problems.push(format!(
                "{label} has two items with the id \"{id}\". Item ids must be unique within a block."
            ));
        }
    }

    (problems, bad_icon)
}

async fn problems(
    access: &Access,
    original: &[EditedBlock],
    touched: &[(usize, &EditedBlock)],
) -> laravel::Result<Vec<String>> {
    let mut problems = Vec::new();
    let mut bad_icon = false;

    for (position, block) in touched {
        let label = match block.id {
            Some(id) => format!("Block {id} ({})", block.r#type),
            None => format!("Block #{} ({})", position + 1, block.r#type),
        };
        let Some(block_type) = BlockType::from_value(&block.r#type) else {
            problems.push(format!(
                "{label}: there is no such block type. Use one of: {}.",
                BlockType::values().join(", ")
            ));
            continue;
        };
        let (found, icon) = item_problems(&label, block);
        problems.extend(found);
        bad_icon |= icon;

        let content = Value::Object(block.content.clone());
        let before = match original
            .iter()
            .find(|before| before.id == block.id && block.id.is_some())
        {
            Some(before) => block_media::unusable(block_type, &Value::Object(before.content.clone())).await?,
            None => Vec::new(),
        };
        for media in block_media::unusable(block_type, &content).await? {
            if before.iter().all(|before| before.reference != media.reference) {
                problems.push(format!("{label}, {}", media.problem));
            }
        }

        let mut errors = InvalidInput::new();
        let link = json!({ "id": block.id, "type": block.r#type, "content": content });
        linked_blocks::check(&mut errors, access, &[link]).await?;
        if !errors.is_empty() {
            problems.push(format!("{label}: {}", linked_blocks::NOT_LINKABLE));
        }
    }

    if bad_icon {
        problems.push(format!("Available icons: {}.", MENU_ICONS.join(", ")));
    }

    Ok(problems)
}

pub async fn prepare(
    access: &Access,
    original: &[EditedBlock],
    blocks: Vec<EditedBlock>,
) -> laravel::Result<Result<Vec<BlockInput>, String>> {
    let (mut kept, mut touched) = (Vec::new(), Vec::new());
    for (position, block) in blocks.into_iter().enumerate() {
        if original.contains(&block) {
            kept.push((position, block));
        } else {
            let content = localized(block.content, &default_content(&block.r#type));
            let content = with_item_ids(content);
            touched.push((position, EditedBlock { content, ..block }));
        }
    }

    let changed: Vec<(usize, &EditedBlock)> = touched.iter().map(|(position, block)| (*position, block)).collect();
    let problems = problems(access, original, &changed).await?;
    if !problems.is_empty() {
        return Ok(Err(problems.join(" ")));
    }

    let known: Vec<Value> = kept
        .iter()
        .filter(|(_, block)| BlockType::from_value(&block.r#type).is_some())
        .chain(&touched)
        .map(|(_, block)| json!({ "id": block.id, "type": block.r#type, "content": block.content }))
        .collect();
    let mut checked = check_blocks(&mut InvalidInput::new(), &known).await?;
    let checked = checked.split_off(checked.len() - touched.len());

    let mut inputs: Vec<(usize, BlockInput)> = kept
        .into_iter()
        .map(|(position, block)| {
            let input = BlockInput {
                id: block.id,
                r#type: block.r#type,
                content: block.content,
            };

            (position, input)
        })
        .chain(touched.iter().map(|(position, _)| *position).zip(checked))
        .collect();
    inputs.sort_by_key(|(position, _)| *position);

    Ok(Ok(inputs.into_iter().map(|(_, input)| input).collect()))
}

pub async fn edit<C: ManagedContent + Movable>(
    content: &mut C,
    access: &Access,
    changes: &[BlockChange],
) -> laravel::Result<Edited> {
    let refused = |problem: String| Ok(Edited::Refused(format!("{problem} Nothing was saved.")));
    let original: Vec<EditedBlock> = content.block_entries().await?.iter().map(EditedBlock::from).collect();

    let blocks = match apply(original.clone(), changes) {
        Ok(blocks) => blocks,
        Err(problem) => return refused(problem),
    };
    let blocks = match prepare(access, &original, blocks).await? {
        Ok(blocks) => blocks,
        Err(problem) => return refused(problem),
    };

    let changes = ContentChanges {
        blocks: Some(blocks),
        ..ContentChanges::default()
    };

    Ok(Edited::Saved(content_saving::save(content, changes).await?))
}
