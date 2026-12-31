use laravel::cache;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::models::User;
use crate::services::content_actions::ManagedContent;
use crate::services::content_drafts::{self, DraftInput};
use crate::services::content_editor;

pub const DAYS_KEPT: i64 = 30;
pub const CHANGES_DISCARDED: &str = "Unsaved changes discarded.";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct KeptChanges {
    pub saved_at: String,
    pub version: String,
    pub content: Value,
}

fn key<C: ManagedContent>(content: &C, user_id: i64) -> String {
    format!("autosave:{}:{}:{user_id}", C::SUBJECT, content.key())
}

pub async fn keep<C: ManagedContent>(
    content: &C,
    editor: &User,
    version: &str,
    input: DraftInput,
) -> laravel::Result<Value> {
    let live = content.revision_snapshot().await?;
    let edited = content_drafts::edited_content(&live, input);
    let saved = match content.draft_row().await? {
        Some(draft) => {
            let mut saved = draft.content;
            if let Some(saved) = saved.as_object_mut() {
                saved.remove("base");
            }
            saved
        }
        None => content_drafts::live_content(&live, content),
    };
    let changed = if version == content_editor::version(content).await? {
        None
    } else {
        Some(content_editor::changed_by(content, editor).await?)
    };

    if edited == saved {
        forget(content, editor.id).await?;

        return Ok(json!({ "kept": false, "changed": changed }));
    }

    let kept = KeptChanges {
        saved_at: laravel::now().timestamp().to_string(),
        version: version.to_owned(),
        content: edited,
    };
    cache::put(&key(content, editor.id), &kept, DAYS_KEPT.days()).await?;

    Ok(json!({ "kept": true, "changed": changed }))
}

pub async fn find<C: ManagedContent>(content: &C, user_id: i64) -> laravel::Result<Option<KeptChanges>> {
    cache::get(&key(content, user_id)).await
}

pub async fn adopt<C: ManagedContent>(
    content: &C,
    user_id: i64,
    kept: &KeptChanges,
    version: &str,
) -> laravel::Result<()> {
    let adopted = KeptChanges {
        version: version.to_owned(),
        ..kept.clone()
    };

    cache::put(&key(content, user_id), &adopted, DAYS_KEPT.days()).await?;

    Ok(())
}

pub async fn saved<C: ManagedContent>(content: &C, user_id: i64, version: Option<&str>) -> laravel::Result<()> {
    if find(content, user_id)
        .await?
        .is_some_and(|kept| Some(kept.version.as_str()) == version)
    {
        forget(content, user_id).await?;
    }

    Ok(())
}

pub async fn forget<C: ManagedContent>(content: &C, user_id: i64) -> laravel::Result<()> {
    cache::forget(&key(content, user_id)).await?;

    Ok(())
}
