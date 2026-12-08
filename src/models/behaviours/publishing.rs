use laravel::db::Condition;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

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

    fn computed_status(&self) -> PublishingStatus {
        match (self.status(), self.published_at()) {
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
            PublishingStatus::Published => {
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

    fn published() -> Condition {
        Self::status_column().eq(ContentStatus::Published)
            & Self::published_at_column().is_not_null()
            & Self::published_at_column().is_past()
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
