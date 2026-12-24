use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::model::MorphType;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::http::handlers::users::{authorize, toast};
use crate::localization;
use crate::models::{Category, Translatable, User};
use crate::services::categories::{self, Names};
use crate::services::content_editor::editor_locales;
use crate::services::viewer_clock;

const PER_PAGE: u64 = 20;

#[laravel::query]
pub struct CategoryFilters {
    #[default]
    q: String,
    #[default]
    sort: String,
    #[default]
    direction: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewCategory {
    #[validate(required, max_length(255), label = "name")]
    name: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct CategoryNames {
    #[serde(default)]
    name: BTreeMap<String, Option<String>>,
}

async fn find(id: i64) -> laravel::Result<Category> {
    Category::find(id).await?.ok_or_else(|| laravel::abort(404))
}

pub async fn index(auth: Auth<User>, Query(filters): Query<CategoryFilters>) -> laravel::Result<Page> {
    let viewer = authorize(&auth, "categories.view").await?;
    let locale = localization::current_locale();
    let search = filters.q.trim();
    let ascending = filters.direction == "asc";
    let sort = match filters.sort.as_str() {
        "name" => "name",
        "updated_at" => "updated_at",
        _ => "created_at",
    };
    let mut query = Category::query();

    if !search.is_empty() {
        query = query.filter(categories::name_like(search));
    }

    query = match sort {
        "name" => {
            let owner = col("translations.translatable_id").eq(col("categories.id"))
                & col("translations.translatable_type").eq(MorphType::<Translatable>::of::<Category>().name())
                & col("translations.key").eq("name")
                & col("translations.locale").eq(locale.as_str());
            let body = col("translations.body");

            query
                .left_join("translations", owner)
                .order_by(if ascending { body.asc() } else { body.desc() })
        }
        "updated_at" if ascending => query.order_by(Category::updated_at.asc()),
        "updated_at" => query.order_by(Category::updated_at.desc()),
        _ if ascending => query.order_by(Category::created_at.asc()),
        _ => query.order_by(Category::created_at.desc()),
    };

    let page = query
        .order_by(Category::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let ids: Vec<i64> = page.items().iter().map(|category| category.id).collect();
    let names = categories::name_rows(&ids).await?;
    let mut used: BTreeMap<i64, usize> = BTreeMap::new();

    if !ids.is_empty() {
        let tagged: Vec<i64> = db::table("categorizables")
            .filter(col("category_id").is_in(ids.clone()))
            .pluck("category_id")
            .await?;

        for id in tagged {
            *used.entry(id).or_default() += 1;
        }
    }

    let rows = page.map(|category| {
        json!({
            "id": category.id,
            "name": categories::pick_name(names.get(&category.id), &locale),
            "used": used.get(&category.id).copied().unwrap_or_default(),
            "updated_at": viewer_clock::shown(category.updated_at),
        })
    });

    Ok(inertia::render(
        "Categories/Index",
        props! {
            categories => rows,
            filters => json!({ "q": filters.q, "sort": sort, "direction": if ascending { "asc" } else { "desc" } }),
            can => json!({
                "create": viewer.may("categories.create").await?,
                "edit": viewer.may("categories.edit").await?,
                "delete": viewer.may("categories.delete").await?,
            }),
        },
    ))
}

pub async fn store(auth: Auth<User>, form: ValidRequest<NewCategory>) -> laravel::Result<Redirect> {
    authorize(&auth, "categories.create").await?;

    let names = Names::from([(localization::default_locale(), form.name.trim().to_owned())]);
    let category = categories::create(&names).await?;

    Ok(Redirect::to(format!("/admin/categories/{}/edit", category.id)))
}

pub async fn edit(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    authorize(&auth, "categories.edit").await?;
    let category = find(id).await?;

    Ok(inertia::render(
        "Categories/Edit",
        props! {
            category => json!({
                "id": category.id,
                "name": categories::name(category.id).await?,
                "updated_at": category.updated_at.to_string(),
            }),
            names => categories::names(category.id).await?,
            locale => localization::current_locale(),
            locales => editor_locales().await?,
        },
    ))
}

pub async fn update(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<CategoryNames>,
) -> laravel::Result<Redirect> {
    authorize(&auth, "categories.edit").await?;
    let category = find(id).await?;
    let locales = localization::active_locale_codes().await?;
    let names: Names = locales
        .into_iter()
        .map(|locale| {
            let name = form.name.get(&locale).cloned().flatten().unwrap_or_default();
            (locale, name)
        })
        .collect();

    categories::check_names(&names).await?;
    categories::update(category, &names).await?;

    Ok(Redirect::back().with("toast", toast(localization::t("Changes saved.").await, "success", None)))
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "categories.delete").await?;

    categories::delete(find(id).await?).await?;

    Ok(Redirect::back().with(
        "toast",
        toast(localization::t("Category deleted successfully.").await, "success", None),
    ))
}
