use laravel::db::Condition;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::localization;
use crate::models::ContentStatus;
use crate::models::behaviours::Content;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishingStatus {
    #[default]
    Draft,
    Published,
    Scheduled,
    Private,
    Ended,
}

pub const UNPUBLISH_AT: &str = "unpublish_at";

pub fn unpublish_text(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn with_unpublish_at(metadata: Option<&Value>, at: Option<Timestamp>) -> Option<Value> {
    let mut metadata = metadata.cloned()?;
    if let Some(metadata) = metadata.as_object_mut() {
        match at {
            Some(at) => metadata.insert(UNPUBLISH_AT.to_owned(), unpublish_text(at).into()),
            None => metadata.remove(UNPUBLISH_AT),
        };
    }

    Some(metadata)
}

impl PublishingStatus {
    pub fn is_public(self) -> bool {
        !matches!(self, Self::Draft | Self::Private)
    }
}

pub trait HasPublishing: Content {
    fn published_locales(&self) -> Vec<String> {
        self.metadata()
            .and_then(|metadata| metadata.get("published_locales"))
            .and_then(|locales| locales.as_array())
            .map(|locales| {
                locales
                    .iter()
                    .filter_map(|locale| locale.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn unpublish_at(&self) -> Option<Timestamp> {
        self.metadata()?.get(UNPUBLISH_AT)?.as_str()?.parse().ok()
    }

    fn has_ended(&self) -> bool {
        self.unpublish_at().is_some_and(|at| at <= laravel::now().timestamp())
    }

    fn computed_status(&self) -> PublishingStatus {
        match (self.status(), self.published_at()) {
            (ContentStatus::Published, _) if self.has_ended() => PublishingStatus::Ended,
            (ContentStatus::Published, Some(published_at)) if published_at > laravel::now().timestamp() => {
                PublishingStatus::Scheduled
            }
            (ContentStatus::Published, _) => PublishingStatus::Published,
            (ContentStatus::Private, _) => PublishingStatus::Private,
            (ContentStatus::Draft, _) => PublishingStatus::Draft,
        }
    }

    fn is_live_in_locale(&self, locale: Option<&str>) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move {
            let locale = locale.map_or_else(localization::current_locale, str::to_owned);

            if self.computed_status() != PublishingStatus::Published {
                return Ok(false);
            }

            if !localization::is_multilingual().await? {
                return Ok(true);
            }

            Ok(self.published_locales().contains(&locale))
        }
    }

    fn publication_attributes(
        &self,
        requested: PublishingStatus,
        published_at: Option<Timestamp>,
    ) -> (ContentStatus, Option<Timestamp>) {
        let now = laravel::now().timestamp();

        match requested {
            PublishingStatus::Published | PublishingStatus::Ended => {
                let keeps = self
                    .published_at()
                    .filter(|current| self.status() == ContentStatus::Published && *current <= now);

                (ContentStatus::Published, Some(keeps.unwrap_or(now)))
            }
            PublishingStatus::Scheduled => (ContentStatus::Published, published_at),
            PublishingStatus::Private => (ContentStatus::Private, None),
            PublishingStatus::Draft => (ContentStatus::Draft, None),
        }
    }

    fn ended() -> Condition {
        Self::metadata_column()
            .path(UNPUBLISH_AT)
            .le(unpublish_text(laravel::now().timestamp()))
    }

    fn not_ended() -> Condition {
        let ends = || Self::metadata_column().path(UNPUBLISH_AT);

        ends().is_null() | ends().gt(unpublish_text(laravel::now().timestamp()))
    }

    fn published() -> Condition {
        Self::status_column().eq(ContentStatus::Published)
            & Self::published_at_column().is_not_null()
            & Self::published_at_column().is_past()
            & Self::not_ended()
    }

    fn published_in_locale(locale: Option<&str>) -> impl Future<Output = laravel::Result<Condition>> + Send {
        async move {
            let locale = locale.map_or_else(localization::current_locale, str::to_owned);
            let mut condition = Self::published();

            if localization::is_multilingual().await? {
                condition &= Self::metadata_column().path("published_locales").json_contains(locale);
            }

            Ok(condition)
        }
    }
}
