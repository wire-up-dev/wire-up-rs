use std::collections::BTreeMap;

use laravel::db::{Builder, Condition, col};
use laravel::model::create;

use crate::localization;
use crate::models::Translation;
use crate::models::behaviours::Content;

pub type TranslatedTexts = BTreeMap<String, BTreeMap<String, String>>;

pub fn pick_translation<'a>(rows: &'a [Translation], key: &str, locale: &str) -> Option<&'a Translation> {
    let filled = || {
        rows.iter()
            .filter(|row| row.key == key && row.body.as_deref().is_some_and(|body| !body.is_empty()))
    };

    filled().find(|row| row.locale == locale).or_else(|| filled().next())
}

pub trait HasTranslations: Content {
    const TRANSLATED_ATTRIBUTES: &'static [&'static str] = &["title"];

    fn translation_owner(&self) -> Condition {
        Translation::translatable_type.eq(Self::translatable()) & Translation::translatable_id.eq(self.key())
    }

    fn translation_rows(&self) -> impl Future<Output = laravel::Result<Vec<Translation>>> + Send {
        Translation::query()
            .filter(self.translation_owner())
            .order_by(Translation::id)
            .get()
    }

    fn translation(&self, key: &str) -> impl Future<Output = laravel::Result<String>> + Send {
        async move { self.translation_in(key, &localization::current_locale()).await }
    }

    fn translation_in(&self, key: &str, locale: &str) -> impl Future<Output = laravel::Result<String>> + Send {
        async move {
            let rows = self.translation_rows().await?;

            Ok(pick_translation(&rows, key, locale)
                .and_then(|row| row.body.clone())
                .unwrap_or_default())
        }
    }

    fn translations_for(&self, key: &str) -> impl Future<Output = laravel::Result<BTreeMap<String, String>>> + Send {
        async move {
            Ok(self
                .translation_rows()
                .await?
                .into_iter()
                .filter(|row| row.key == key)
                .map(|row| (row.locale, row.body.unwrap_or_default()))
                .collect())
        }
    }

    fn store_translations(&self, texts: &TranslatedTexts) -> impl Future<Output = laravel::Result<()>> + Send {
        self.sync_translations(texts, false)
    }

    fn update_translations(&self, texts: &TranslatedTexts) -> impl Future<Output = laravel::Result<()>> + Send {
        self.sync_translations(texts, true)
    }

    fn sync_translations(
        &self,
        texts: &TranslatedTexts,
        only_filled: bool,
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let locales = localization::active_locale_codes().await?;

            for attribute in Self::TRANSLATED_ATTRIBUTES {
                if only_filled && !texts.contains_key(*attribute) {
                    continue;
                }

                for locale in &locales {
                    let body = texts
                        .get(*attribute)
                        .and_then(|bodies| bodies.get(locale))
                        .cloned()
                        .unwrap_or_default();

                    Translation::update_or_create(
                        self.translation_owner()
                            & Translation::locale.eq(locale.as_str())
                            & Translation::key.eq(*attribute),
                        create!(Translation { body, .. }),
                    )
                    .await?;
                }
            }

            Ok(())
        }
    }

    fn delete_translations(&self) -> impl Future<Output = laravel::Result<u64>> + Send {
        Translation::query().filter(self.translation_owner()).delete()
    }

    fn order_by_translation(query: Builder<Self>, field: &str, descending: bool) -> Builder<Self> {
        let table = Self::META.table;
        let owner = col("translations.translatable_id").eq(col(format!("{table}.id")))
            & col("translations.translatable_type").eq(Self::translatable().name())
            & col("translations.key").eq(field)
            & col("translations.locale").eq(localization::current_locale());
        let body = col("translations.body");

        query
            .left_join("translations", owner)
            .order_by(if descending { body.desc() } else { body.asc() })
    }

    fn translation_like(field: &str, value: &str) -> Condition {
        Self::translation_matches(field, format!("%{value}%"))
    }

    fn translation_starts_with(field: &str, value: &str) -> Condition {
        Self::translation_matches(field, format!("{value}%"))
    }

    fn translation_matches(field: &str, pattern: String) -> Condition {
        let matching = Translation::query()
            .filter(
                Translation::translatable_type.eq(Self::translatable())
                    & Translation::key.eq(field)
                    & Translation::locale.eq(localization::current_locale())
                    & Translation::body.like(pattern),
            )
            .select_column(Translation::translatable_id);

        Self::key_column().is_in(matching)
    }
}
