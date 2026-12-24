use laravel::context;
use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::models::Revision;
use crate::models::behaviours::{
    HasBlocks, HasCategories, HasMedia, HasSlugs, HasTranslations, UNPUBLISH_AT, userstamps,
};

pub const REVISIONS_KEPT: u64 = 50;
pub const DRAFT_SOURCE: &str = "draft";
pub const DELETED_SOURCE: &str = "deleted";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevisionSource {
    #[default]
    Editor,
    Assistant,
    Agent,
    System,
}

impl RevisionSource {
    pub const CONTEXT_KEY: &str = "revision_source";

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Editor => "editor",
            Self::Assistant => "assistant",
            Self::Agent => "agent",
            Self::System => "system",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "editor" => Some(Self::Editor),
            "assistant" => Some(Self::Assistant),
            "agent" => Some(Self::Agent),
            "system" => Some(Self::System),
            _ => None,
        }
    }

    pub fn current() -> Self {
        context::get::<String>(Self::CONTEXT_KEY)
            .and_then(|value| Self::parse(&value))
            .unwrap_or_default()
    }

    pub fn set_current(self) {
        context::add(Self::CONTEXT_KEY, self.as_str().to_owned());
    }
}

pub fn normalize_snapshot(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries = map.into_iter().collect::<Vec<_>>();
            entries.sort_by(|a, b| a.0.cmp(&b.0));

            Value::Object(
                entries
                    .into_iter()
                    .map(|(key, value)| (key, normalize_snapshot(value)))
                    .collect::<Map<String, Value>>(),
            )
        }
        Value::Array(items) => Value::Array(items.into_iter().map(normalize_snapshot).collect()),
        other => other,
    }
}

pub fn snapshot_hash(content: &Value) -> laravel::Result<String> {
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(content)?)))
}

pub trait HasRevisions: HasTranslations + HasSlugs + HasBlocks + HasMedia + HasCategories {
    fn snapshot_owner(&self) -> Condition {
        Revision::revisionable_type.eq(Self::revisionable()) & Revision::revisionable_id.eq(self.key())
    }

    fn revision_owner(&self) -> Condition {
        self.snapshot_owner() & Revision::source.is_not_in([DRAFT_SOURCE, DELETED_SOURCE])
    }

    fn draft_owner(&self) -> Condition {
        self.snapshot_owner() & Revision::source.eq(DRAFT_SOURCE)
    }

    fn draft_row(&self) -> impl Future<Output = laravel::Result<Option<Revision>>> + Send {
        Revision::query()
            .filter(self.draft_owner())
            .latest(Revision::id)
            .first()
    }

    fn store_draft(&self, content: Value) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move {
            db::table(Self::META.table)
                .filter(col("id").eq(self.key()))
                .lock_for_update()
                .pluck::<i64>("id")
                .await?;

            let hash = snapshot_hash(&content)?;
            let user_id = userstamps::acting_user_id();
            let created_at = laravel::now().timestamp();

            if let Some(mut draft) = self.draft_row().await? {
                update!(draft {
                    user_id,
                    hash,
                    content,
                    created_at: Some(created_at),
                })
                .await?;

                return Ok(false);
            }

            create!(Revision {
                revisionable_type: Self::revisionable(),
                revisionable_id: self.key(),
                user_id,
                source: DRAFT_SOURCE,
                hash,
                content,
                created_at: Some(created_at),
            })
            .await?;

            Ok(true)
        }
    }

    fn discard_draft(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move { Ok(Revision::query().filter(self.draft_owner()).delete().await? > 0) }
    }

    fn revision_rows(&self) -> impl Future<Output = laravel::Result<Vec<Revision>>> + Send {
        Revision::query()
            .filter(self.revision_owner())
            .latest(Revision::id)
            .get()
    }

    fn record_revision(&self) -> impl Future<Output = laravel::Result<bool>> + Send {
        self.store_revision(userstamps::acting_user_id(), RevisionSource::current(), None)
    }

    fn record_baseline_revision(&self) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            if Revision::query().filter(self.revision_owner()).exists().await? {
                return Ok(());
            }

            self.store_revision(self.updated_by(), RevisionSource::Editor, Some(self.updated_at()))
                .await?;

            Ok(())
        }
    }

    fn revision_snapshot(&self) -> impl Future<Output = laravel::Result<Value>> + Send {
        async move {
            let blocks = self
                .block_entries()
                .await?
                .into_iter()
                .map(|block| json!({ "id": block.id, "type": block.r#type, "content": block.content }))
                .collect::<Vec<_>>();
            let mut media = self
                .mediable_rows()
                .await?
                .into_iter()
                .map(|item| {
                    (
                        item.role.clone().unwrap_or_default(),
                        item.locale.clone(),
                        item.position,
                        json!({
                            "role": item.role.unwrap_or_default(),
                            "locale": item.locale,
                            "position": item.position,
                            "media_id": item.media_id,
                            "crop": item.crop,
                            "metadata": item.metadata,
                        }),
                    )
                })
                .collect::<Vec<_>>();
            media.sort_by(|a, b| (&a.0, &a.1, a.2).cmp(&(&b.0, &b.1, b.2)));
            let mut categories = self.category_ids().await?;
            categories.sort_unstable();
            let mut metadata = self.metadata().and_then(Value::as_object).cloned().unwrap_or_default();
            metadata.remove("published_locales");
            metadata.remove(UNPUBLISH_AT);

            let mut snapshot = Map::new();
            snapshot.insert("title".into(), json!(self.translations_for("title").await?));
            snapshot.insert("description".into(), json!(self.translations_for("description").await?));
            snapshot.insert("slugs".into(), json!(self.slugs_array().await?));
            snapshot.insert("blocks".into(), Value::Array(blocks));
            snapshot.insert(
                "media".into(),
                Value::Array(media.into_iter().map(|(_, _, _, item)| item).collect()),
            );
            snapshot.insert("categories".into(), json!(categories));
            snapshot.insert("metadata".into(), Value::Object(metadata));

            if let Some(data) = self.revision_data() {
                snapshot.insert("data".into(), data);
            }

            Ok(normalize_snapshot(Value::Object(snapshot)))
        }
    }

    fn store_revision(
        &self,
        user_id: Option<i64>,
        source: RevisionSource,
        created_at: Option<Timestamp>,
    ) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move {
            let content = self.revision_snapshot().await?;
            let hash = snapshot_hash(&content)?;
            let latest: Option<String> = Revision::query()
                .filter(self.revision_owner())
                .latest(Revision::id)
                .value(Revision::hash)
                .await?;

            if latest.as_deref() == Some(hash.as_str()) {
                return Ok(false);
            }

            create!(Revision {
                revisionable_type: Self::revisionable(),
                revisionable_id: self.key(),
                user_id,
                source: source.as_str(),
                hash,
                content,
                created_at: Some(created_at.unwrap_or_else(|| laravel::now().timestamp())),
            })
            .await?;

            let kept: Vec<i64> = Revision::query()
                .filter(self.revision_owner())
                .latest(Revision::id)
                .limit(REVISIONS_KEPT)
                .pluck(Revision::id)
                .await?;

            Revision::query()
                .filter(self.revision_owner() & Revision::id.is_not_in(kept))
                .delete()
                .await?;

            Ok(true)
        }
    }

    fn delete_revisions(&self) -> impl Future<Output = laravel::Result<u64>> + Send {
        Revision::query().filter(self.snapshot_owner()).delete()
    }
}
