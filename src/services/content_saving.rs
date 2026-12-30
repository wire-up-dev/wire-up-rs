use std::collections::BTreeMap;

use laravel::db;
use laravel::time::Timestamp;
use serde_json::{Map, Value};

use crate::models::behaviours::{BlockInput, HasCategories, HasTranslations, PublishingStatus, TranslatedTexts};
use crate::services::categories;
use crate::services::content_actions::{self, ManagedContent};
use crate::services::content_drafts::DraftInput;
use crate::services::editor_media::{self, MediaInput};
use crate::services::redirects::{self, Movable};

pub struct Publication {
    pub status: PublishingStatus,
    pub published_at: Option<Timestamp>,
}

pub struct ChosenCategories {
    pub ids: Vec<i64>,
    pub new_names: Vec<String>,
    pub locale: String,
}

#[derive(Default)]
pub struct ContentChanges {
    pub publication: Option<Publication>,
    pub metadata: Option<Value>,
    pub data: Option<Map<String, Value>>,
    pub stock: Option<Option<u32>>,
    pub texts: TranslatedTexts,
    pub slugs: BTreeMap<String, String>,
    pub blocks: Option<Vec<BlockInput>>,
    pub categories: Option<ChosenCategories>,
    pub media: MediaInput,
    pub replaces_draft: bool,
}

impl From<DraftInput> for ContentChanges {
    fn from(input: DraftInput) -> Self {
        let checked = input.checked;

        Self {
            publication: Some(Publication {
                status: checked.status,
                published_at: checked.published_at,
            }),
            metadata: Some(input.metadata),
            data: input.data,
            stock: None,
            texts: checked.texts,
            slugs: checked.slugs,
            blocks: checked.blocks,
            categories: Some(ChosenCategories {
                ids: checked.categories,
                new_names: checked.new_categories,
                locale: checked.locale,
            }),
            media: input.media,
            replaces_draft: true,
        }
    }
}

pub struct Saved {
    pub before: PublishingStatus,
    pub changed: bool,
}

pub async fn save<C: ManagedContent + Movable>(content: &mut C, changes: ContentChanges) -> laravel::Result<Saved> {
    let before = content.computed_status();
    let settings = (content.published_locales(), content.unpublish_at());
    let stock_changed = changes.stock.is_some();

    let changed = db::transaction(async |_| {
        content.record_baseline_revision().await?;
        let previous_paths = redirects::live_paths(content).await?;
        let (status, published_at) = match changes.publication {
            Some(publication) => content.publication_attributes(publication.status, publication.published_at),
            None => (content.status(), content.published_at()),
        };
        let metadata = changes.metadata.or_else(|| content.metadata().cloned());

        content.save_row(status, published_at, metadata).await?;
        content.save_details(changes.data, changes.stock).await?;
        update_texts(content, changes.texts).await?;
        content.update_slugs(&changes.slugs).await?;
        redirects::redirect_moved_content(content, &previous_paths).await?;
        if let Some(blocks) = &changes.blocks {
            content.update_blocks(blocks).await?;
        }
        if let Some(chosen) = &changes.categories {
            sync_categories(content, chosen).await?;
        }
        editor_media::sync_media(content, &changes.media).await?;
        let revised = content.record_revision().await?;
        let drafted = changes.replaces_draft && content.discard_draft().await?;
        content_actions::content_saved(content, before, revised).await?;

        Ok(revised || drafted || stock_changed || settings != (content.published_locales(), content.unpublish_at()))
    })
    .await?;
    content.after_save().await?;

    Ok(Saved { before, changed })
}

async fn update_texts<C: HasTranslations>(content: &C, texts: TranslatedTexts) -> laravel::Result<()> {
    let mut merged = TranslatedTexts::new();
    for (key, bodies) in texts {
        let mut all = content.translations_for(&key).await?;
        all.extend(bodies);
        merged.insert(key, all);
    }

    content.update_translations(&merged).await
}

async fn sync_categories<C: HasCategories>(content: &C, chosen: &ChosenCategories) -> laravel::Result<()> {
    let mut ids = chosen.ids.clone();

    for name in &chosen.new_names {
        let category = categories::create(&BTreeMap::from([(chosen.locale.clone(), name.clone())])).await?;
        ids.push(category.id);
    }

    content.detach_categories().await?;
    content.attach_categories(&ids).await
}
