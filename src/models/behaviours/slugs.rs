use std::collections::BTreeMap;

use laravel::db::{self, Condition};
use laravel::model::create;

use crate::localization;
use crate::models::Slug;
use crate::models::behaviours::{HasTranslations, pick_translation};
use crate::services::redirects;
use crate::services::text_slug;

pub const RESERVED_PAGE_SLUGS: [&str; 18] = [
    "admin",
    "account",
    "booking",
    "build",
    "cart",
    "checkout",
    "forgot-password",
    "img",
    "livewire",
    "login",
    "logout",
    "mcp",
    "register",
    "reset-password",
    "storage",
    "stripe",
    "two-factor-challenge",
    "verify-email",
];

const STORE_ATTEMPTS: u32 = 3;

pub trait HasSlugs: HasTranslations {
    const SLUG_ATTRIBUTES: &'static [&'static str] = &["title"];

    fn slug_base_path(&self) -> impl Future<Output = laravel::Result<String>> + Send {
        async { Ok(String::new()) }
    }

    fn slug_owner(&self) -> Condition {
        Slug::sluggable_type.eq(Self::sluggable()) & Slug::sluggable_id.eq(self.key())
    }

    fn slug_rows(&self) -> impl Future<Output = laravel::Result<Vec<Slug>>> + Send {
        Slug::query().filter(self.slug_owner()).order_by(Slug::id).get()
    }

    fn slug(&self) -> impl Future<Output = laravel::Result<String>> + Send {
        async move { self.slug_in(&localization::current_locale()).await }
    }

    fn slug_in(&self, locale: &str) -> impl Future<Output = laravel::Result<String>> + Send {
        async move {
            Ok(self
                .slug_rows()
                .await?
                .into_iter()
                .find(|row| row.locale == locale)
                .map(|row| row.slug)
                .unwrap_or_default())
        }
    }

    fn slugs_array(&self) -> impl Future<Output = laravel::Result<BTreeMap<String, String>>> + Send {
        async move {
            Ok(self
                .slug_rows()
                .await?
                .into_iter()
                .map(|row| (row.locale, row.slug))
                .collect())
        }
    }

    fn set_slugs(&self) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let locales = localization::active_locale_codes().await?;
            let translations = self.translation_rows().await?;
            let base_path = self.slug_base_path().await?;

            for locale in locales {
                let raw = Self::SLUG_ATTRIBUTES
                    .iter()
                    .filter_map(|attribute| pick_translation(&translations, attribute, &locale))
                    .filter_map(|row| row.body.clone())
                    .collect::<Vec<_>>()
                    .join(" ");

                self.store_unique_slug(&locale, &text_slug::slug(&raw), &base_path)
                    .await?;
            }

            Ok(())
        }
    }

    fn update_slugs(&self, slugs: &BTreeMap<String, String>) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let base_path = self.slug_base_path().await?;

            for (locale, slug) in slugs {
                self.store_unique_slug(locale, slug, &base_path).await?;
            }

            Ok(())
        }
    }

    fn store_unique_slug(
        &self,
        locale: &str,
        base_slug: &str,
        base_path: &str,
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            if base_slug.is_empty() {
                Slug::query()
                    .filter(self.slug_owner() & Slug::locale.eq(locale))
                    .delete()
                    .await?;

                return Ok(());
            }

            let mut attempt = 1;

            loop {
                let stored = db::transaction(async |_| {
                    let slug = self.resolve_unique_slug(base_slug, locale, base_path).await?;

                    self.upsert_slug(locale, &slug, base_path).await
                })
                .await;

                match stored {
                    Err(error) if attempt < STORE_ATTEMPTS && db::is_unique_violation(&error) => attempt += 1,
                    other => return other,
                }
            }
        }
    }

    fn upsert_slug(
        &self,
        locale: &str,
        slug: &str,
        base_path: &str,
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let existing = Slug::query()
                .filter(self.slug_owner() & Slug::locale.eq(locale))
                .first()
                .await?;
            let moved = existing.is_none_or(|row| row.slug != slug || row.base_path != base_path);

            Slug::update_or_create(
                self.slug_owner() & Slug::locale.eq(locale),
                create!(Slug { slug, base_path, .. }),
            )
            .await?;

            if moved {
                redirects::release(&[redirects::localized_path(locale, &[base_path, slug])]).await?;
            }

            Ok(())
        }
    }

    fn resolve_unique_slug(
        &self,
        base_slug: &str,
        locale: &str,
        base_path: &str,
    ) -> impl Future<Output = laravel::Result<String>> + Send {
        async move {
            let mut slug = base_slug.to_owned();
            let mut counter = 1;

            loop {
                let reserved = base_path.is_empty() && RESERVED_PAGE_SLUGS.contains(&slug.as_str());
                let taken = !reserved
                    && Slug::query()
                        .filter(
                            Slug::locale.eq(locale)
                                & Slug::slug.eq(slug.as_str())
                                & Slug::base_path.eq(base_path)
                                & (Slug::sluggable_id.ne(self.key()) | Slug::sluggable_type.ne(Self::sluggable())),
                        )
                        .exists()
                        .await?;

                if !reserved && !taken {
                    return Ok(slug);
                }

                slug = format!("{base_slug}-{counter}");
                counter += 1;
            }
        }
    }

    fn delete_slugs(&self) -> impl Future<Output = laravel::Result<u64>> + Send {
        Slug::query().filter(self.slug_owner()).delete()
    }

    fn for_slug(slug: &str, locale: Option<&str>, base_path: &str) -> Condition {
        let locale = locale.map_or_else(localization::current_locale, str::to_owned);
        let matching = Slug::query()
            .filter(
                Slug::sluggable_type.eq(Self::sluggable())
                    & Slug::slug.eq(slug)
                    & Slug::locale.eq(locale)
                    & Slug::base_path.eq(base_path),
            )
            .select_column(Slug::sluggable_id);

        Self::key_column().is_in(matching)
    }
}
