use std::collections::HashSet;

use laravel::db::{self, AssertSqlSafe, col};
use laravel::model::MorphType;
use laravel::stream::TryStreamExt;

use crate::blocks::BlockType;
use crate::localization;
use crate::models::behaviours::DELETED_SOURCE;
use crate::models::{Block, HasTranslations, Media, Mediable, Page, Record, Revision, Setting};
use crate::services::content_drafts::{self, UNPUBLISHED_CHANGES};
use crate::services::deleted_records;

const FILE_NAME_COLUMNS: [(&str, &str); 4] = [
    ("blocks", "content"),
    ("settings", "value"),
    ("pages", "metadata"),
    ("records", "metadata"),
];

#[derive(db::FromRow)]
struct TextRow {
    body: Option<String>,
}

fn needle(media: &Media) -> String {
    let name = media.source.rsplit('/').next().unwrap_or_default();

    format!("%{name}%")
}

fn mentioning(column: &str, needle: &str) -> db::Condition {
    col(column).like(needle)
}

fn as_text(column: &str) -> laravel::Result<String> {
    let kind = match db::default_connection()?.driver() {
        db::Driver::MySql | db::Driver::MariaDb => "char",
        _ => "text",
    };

    Ok(format!("cast({column} as {kind})"))
}

pub async fn is_in_use(media: &Media) -> laravel::Result<bool> {
    let needle = needle(media);

    Ok(Mediable::query()
        .filter(Mediable::media_id.eq(media.id))
        .exists()
        .await?
        || Block::query().filter(mentioning("content", &needle)).exists().await?
        || Page::query().filter(mentioning("metadata", &needle)).exists().await?
        || Record::query().filter(mentioning("metadata", &needle)).exists().await?
        || Setting::query().filter(mentioning("value", &needle)).exists().await?
        || !drafts_with(media, kept_versions().await?).is_empty())
}

pub async fn unused_ids() -> laravel::Result<Vec<i64>> {
    let drafts = kept_versions().await?;
    let mut attached: Vec<i64> = Mediable::query().pluck(Mediable::media_id).await?;
    attached.extend(drafts.iter().flat_map(draft_media_ids));
    let candidates = Media::query()
        .filter(Media::id.is_not_in(attached))
        .order_by(Media::id)
        .get()
        .await?;

    if candidates.is_empty() {
        return Ok(Vec::new());
    }

    let mut referenced = referenced_file_names().await?;
    for draft in &drafts {
        referenced.extend(file_names_in(&draft.content.to_string()));
    }

    Ok(candidates
        .into_iter()
        .filter(|media| !referenced.contains(media.source.rsplit('/').next().unwrap_or_default()))
        .map(|media| media.id)
        .collect())
}

pub async fn labels(media: &Media) -> laravel::Result<Vec<String>> {
    let needle = needle(media);
    let mut labels = Vec::new();

    let attachments = Mediable::query()
        .filter(Mediable::media_id.eq(media.id))
        .order_by(Mediable::id)
        .get()
        .await?;
    for attachment in attachments {
        if let Some(label) = parent_label(
            attachment.mediable_type == MorphType::of::<Page>(),
            attachment.mediable_id,
        )
        .await?
        {
            labels.push(label);
        }
    }

    let blocks = Block::query()
        .filter(mentioning("content", &needle))
        .order_by(Block::id)
        .get()
        .await?;
    for block in blocks {
        labels.push(block_label(&block).await?);
    }

    let background = localization::t("Background").await;
    for page in Page::query().filter(mentioning("metadata", &needle)).get().await? {
        labels.push(format!("{} — {background}", owner_label("Page", &page).await?));
    }
    for record in Record::query().filter(mentioning("metadata", &needle)).get().await? {
        labels.push(format!("{} — {background}", owner_label("Record", &record).await?));
    }

    let unpublished = localization::t(UNPUBLISHED_CHANGES).await;
    let deleted = localization::t("Deleted").await;
    for draft in drafts_with(media, kept_versions().await?) {
        if draft.source == DELETED_SOURCE {
            labels.push(format!("Record: {} — {deleted}", deleted_records::title(&draft)));
            continue;
        }
        let is_page = draft.revisionable_type == MorphType::of::<Page>();
        if let Some(owner) = parent_label(is_page, draft.revisionable_id).await? {
            labels.push(format!("{owner} — {unpublished}"));
        }
    }

    if Setting::query().filter(mentioning("value", &needle)).exists().await? {
        labels.push(localization::t("Site settings").await);
    }

    let mut seen = HashSet::new();
    labels.retain(|label| seen.insert(label.clone()));

    Ok(labels)
}

async fn kept_versions() -> laravel::Result<Vec<Revision>> {
    let mut versions = content_drafts::all().await?;
    versions.extend(deleted_records::all().await?);

    Ok(versions)
}

fn drafts_with(media: &Media, drafts: Vec<Revision>) -> Vec<Revision> {
    let name = media.source.rsplit('/').next().unwrap_or_default().to_owned();

    drafts
        .into_iter()
        .filter(|draft| draft_media_ids(draft).contains(&media.id) || draft.content.to_string().contains(&name))
        .collect()
}

fn draft_media_ids(draft: &Revision) -> Vec<i64> {
    draft.content["media"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["media_id"].as_i64())
        .collect()
}

async fn owner_label<T: HasTranslations>(kind: &str, owner: &T) -> laravel::Result<String> {
    let title = owner.translation("title").await?;

    Ok(if title.is_empty() {
        format!("{kind} #{}", owner.key())
    } else {
        format!("{kind}: {title}")
    })
}

async fn parent_label(is_page: bool, id: i64) -> laravel::Result<Option<String>> {
    Ok(if is_page {
        match Page::find(id).await? {
            Some(page) => Some(owner_label("Page", &page).await?),
            None => None,
        }
    } else {
        match Record::find(id).await? {
            Some(record) => Some(owner_label("Record", &record).await?),
            None => None,
        }
    })
}

async fn block_label(block: &Block) -> laravel::Result<String> {
    let owner = parent_label(block.blockable_type == MorphType::of::<Page>(), block.blockable_id)
        .await?
        .unwrap_or_else(|| format!("Block #{}", block.id));
    let kind =
        BlockType::from_value(&block.r#type).map_or_else(|| block.r#type.clone(), |kind| kind.label().to_owned());

    Ok(format!("{owner} — {kind}"))
}

async fn referenced_file_names() -> laravel::Result<HashSet<String>> {
    let mut names = HashSet::new();

    for (table, column) in FILE_NAME_COLUMNS {
        let mut rows = db::table(table)
            .select(("id", db::raw!(AssertSqlSafe(as_text(column)?)).alias("body")))
            .filter(col(column).is_not_null())
            .lazy_by_id::<TextRow>(500, "id");

        while let Some(row) = rows.try_next().await? {
            names.extend(file_names_in(row.body.as_deref().unwrap_or_default()));
        }
    }

    Ok(names)
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'~' | b'%' | b'+' | b'-')
}

pub fn file_names_in(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut names = Vec::new();
    let mut start = 0;

    while start < bytes.len() {
        if !is_name_byte(bytes[start]) {
            start += 1;
            continue;
        }

        let mut end = start;
        while end < bytes.len() && is_name_byte(bytes[end]) {
            end += 1;
        }

        match name_at(bytes, start, end) {
            Some(stop) => {
                names.push(text[start..stop].to_owned());
                start = stop;
            }
            None => start = end,
        }
    }

    names
}

fn name_at(bytes: &[u8], start: usize, end: usize) -> Option<usize> {
    (start + 1..end)
        .rev()
        .filter(|dot| bytes[*dot] == b'.')
        .find_map(|dot| {
            let extension = bytes[dot + 1..end]
                .iter()
                .take(5)
                .take_while(|byte| byte.is_ascii_alphanumeric())
                .count();

            (extension >= 2).then_some(dot + 1 + extension)
        })
}
