use std::collections::BTreeMap;

use laravel::db::{self, Condition, col};
use laravel::model::{MorphType, create, update};
use laravel::validation::InvalidInput;

use crate::localization::{self, OLDER_REQUIRED};
use crate::models::behaviours::pick_translation;
use crate::models::{Category, Translation};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::field_errors;
use crate::services::search_words::{closeness, every_word};

pub type Names = BTreeMap<String, String>;

const NAME: &str = "name";

fn owner(ids: &[i64]) -> Condition {
    Translation::translatable_type.eq(MorphType::of::<Category>())
        & Translation::translatable_id.is_in(ids.to_vec())
        & Translation::key.eq(NAME)
}

pub async fn name_rows(ids: &[i64]) -> laravel::Result<BTreeMap<i64, Vec<Translation>>> {
    let mut rows: BTreeMap<i64, Vec<Translation>> = BTreeMap::new();

    if ids.is_empty() {
        return Ok(rows);
    }

    for row in Translation::query()
        .filter(owner(ids))
        .order_by(Translation::id)
        .get()
        .await?
    {
        rows.entry(row.translatable_id).or_default().push(row);
    }

    Ok(rows)
}

pub fn pick_name(rows: Option<&Vec<Translation>>, locale: &str) -> String {
    rows.and_then(|rows| pick_translation(rows, NAME, locale))
        .and_then(|row| row.body.clone())
        .unwrap_or_default()
}

pub async fn matching(term: &str, limit: u64) -> laravel::Result<Vec<(i64, String)>> {
    let mut found = Translation::query()
        .filter(
            Translation::translatable_type.eq(MorphType::of::<Category>())
                & Translation::key.eq(NAME)
                & every_word(term, |word| Translation::body.like(format!("%{word}%"))),
        )
        .order_by(Translation::translatable_id)
        .get()
        .await?;
    found.sort_by_key(|row| closeness(row.body.as_deref().unwrap_or_default(), term));
    let ids: Vec<i64> = found
        .into_iter()
        .map(|row| row.translatable_id)
        .fold(Vec::new(), |mut ids, id| {
            if !ids.contains(&id) {
                ids.push(id);
            }
            ids
        })
        .into_iter()
        .take(usize::try_from(limit).unwrap_or(usize::MAX))
        .collect();
    let rows = name_rows(&ids).await?;
    let locale = localization::current_locale();

    Ok(ids
        .into_iter()
        .map(|id| (id, pick_name(rows.get(&id), &locale)))
        .collect())
}

pub async fn name(category_id: i64) -> laravel::Result<String> {
    let rows = name_rows(&[category_id]).await?;

    Ok(pick_name(rows.get(&category_id), &localization::current_locale()))
}

pub async fn names(category_id: i64) -> laravel::Result<Names> {
    let mut names: Names = localization::active_locale_codes()
        .await?
        .into_iter()
        .map(|locale| (locale, String::new()))
        .collect();

    for row in name_rows(&[category_id])
        .await?
        .remove(&category_id)
        .unwrap_or_default()
    {
        names.insert(row.locale, row.body.unwrap_or_default());
    }

    Ok(names)
}

pub fn name_like(search: &str) -> Condition {
    every_word(search, name_contains)
}

fn name_contains(word: &str) -> Condition {
    let matching = Translation::query()
        .filter(
            Translation::translatable_type.eq(MorphType::of::<Category>())
                & Translation::key.eq(NAME)
                & Translation::locale.eq(localization::current_locale())
                & Translation::body.like(format!("%{word}%")),
        )
        .select_column(Translation::translatable_id);

    Category::id.is_in(matching)
}

pub async fn check_names(names: &Names) -> laravel::Result<()> {
    let default = localization::default_locale();
    let mut errors = InvalidInput::new();

    for (locale, name) in names {
        let field = format!("name.{locale}");

        if locale == &default && name.trim().is_empty() {
            errors.add(
                field,
                localization::t_or_older("Enter a name.", OLDER_REQUIRED, &[("attribute", "name")]).await,
            );
        } else if name.chars().count() > 255 {
            errors.add(field, field_errors::too_long("name", 255).await);
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(())
}

async fn store_names(category_id: i64, names: &Names) -> laravel::Result<()> {
    for locale in localization::active_locale_codes().await? {
        let body = names
            .get(&locale)
            .map(|name| name.trim().to_owned())
            .unwrap_or_default();

        Translation::update_or_create(
            Translation::translatable_type.eq(MorphType::of::<Category>())
                & Translation::translatable_id.eq(category_id)
                & Translation::key.eq(NAME)
                & Translation::locale.eq(locale.as_str()),
            create!(Translation { body, .. }),
        )
        .await?;
    }

    Ok(())
}

pub async fn create(names: &Names) -> laravel::Result<Category> {
    let category = db::transaction(async |_| {
        let category = Category::factory().create().await?;
        store_names(category.id, names).await?;

        Ok(category)
    })
    .await?;

    entry(ActivityEvent::CategoryCreated)
        .subject("category", category.id, &name(category.id).await?)
        .record()
        .await;

    Ok(category)
}

pub async fn update(mut category: Category, names: &Names) -> laravel::Result<()> {
    let previous = self::names(category.id).await?;

    db::transaction(async |_| {
        store_names(category.id, names).await?;

        if self::names(category.id).await? != previous {
            update!(category {
                updated_at: laravel::now()
            })
            .await?;
        }

        Ok(())
    })
    .await?;

    if self::names(category.id).await? != previous {
        entry(ActivityEvent::CategoryUpdated)
            .subject("category", category.id, &name(category.id).await?)
            .record()
            .await;
    }

    Ok(())
}

pub async fn delete(category: Category) -> laravel::Result<()> {
    let id = category.id;
    let label = name(id).await?;

    db::transaction(async |_| {
        Translation::query().filter(owner(&[id])).delete().await?;
        db::table("categorizables")
            .filter(col("category_id").eq(id))
            .delete()
            .await?;
        category.delete().await?;

        Ok(())
    })
    .await?;

    entry(ActivityEvent::CategoryDeleted)
        .subject("category", id, &label)
        .record()
        .await;

    Ok(())
}
