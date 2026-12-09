use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization;
use crate::models::behaviours::{Content, HasPublishing, HasTranslations, PublishingStatus, pick_translation};
use crate::models::{Category, ContentStatus, Page, Slug, Translation, User};
use crate::services::content_actions::{self, status_json};
use crate::services::site_settings::SiteSettings;

pub const PER_PAGE: u64 = 20;
pub const HOME_PAGE_KEPT: &str = "The homepage can’t be deleted. Choose another homepage in Settings → General first.";
pub const PAGE_DELETED: &str = "Page deleted successfully.";

#[laravel::query]
pub struct PageFilters {
    #[default]
    q: String,
    #[default]
    status: String,
    #[default]
    sort: String,
    #[default]
    direction: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewPage {
    #[validate(required, max_length(255))]
    title: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct BulkAction {
    #[validate(required)]
    action: String,
    #[serde(default)]
    ids: Vec<i64>,
    #[serde(default)]
    category_id: Option<i64>,
}

pub async fn titles<C: Content>(ids: &[i64]) -> laravel::Result<BTreeMap<i64, String>> {
    let locale = localization::current_locale();
    let mut rows: BTreeMap<i64, Vec<Translation>> = BTreeMap::new();

    for row in Translation::query()
        .filter(
            Translation::translatable_type.eq(C::translatable())
                & Translation::translatable_id.is_in(ids.to_vec())
                & Translation::key.eq("title"),
        )
        .get()
        .await?
    {
        rows.entry(row.translatable_id).or_default().push(row);
    }

    Ok(rows
        .into_iter()
        .map(|(id, rows)| {
            let title = pick_translation(&rows, "title", &locale)
                .and_then(|row| row.body.clone())
                .unwrap_or_default();
            (id, title)
        })
        .collect())
}

pub async fn slugs<C: Content>(ids: &[i64]) -> laravel::Result<BTreeMap<i64, String>> {
    let locale = localization::current_locale();

    Ok(Slug::query()
        .filter(
            Slug::sluggable_type.eq(C::sluggable())
                & Slug::sluggable_id.is_in(ids.to_vec())
                & Slug::locale.eq(locale.as_str()),
        )
        .get()
        .await?
        .into_iter()
        .map(|slug| (slug.sluggable_id, slug.slug))
        .collect())
}

pub async fn category_options() -> laravel::Result<Vec<Value>> {
    let locale = localization::current_locale();
    let ids: Vec<i64> = Category::query()
        .get()
        .await?
        .into_iter()
        .map(|category| category.id)
        .collect();
    let mut rows: BTreeMap<i64, Vec<Translation>> = BTreeMap::new();

    if !ids.is_empty() {
        for row in Translation::query()
            .filter(
                Translation::translatable_type.eq(laravel::model::MorphType::of::<Category>())
                    & Translation::translatable_id.is_in(ids.clone())
                    & Translation::key.eq("name"),
            )
            .get()
            .await?
        {
            rows.entry(row.translatable_id).or_default().push(row);
        }
    }

    let mut options: Vec<(String, i64)> = ids
        .into_iter()
        .map(|id| {
            let name = rows
                .get(&id)
                .and_then(|rows| pick_translation(rows, "name", &locale))
                .and_then(|row| row.body.clone())
                .unwrap_or_default();
            (name, id)
        })
        .collect();
    options.sort_by_key(|(name, _)| name.to_lowercase());

    Ok(options
        .into_iter()
        .map(|(name, id)| json!({ "id": id, "name": name }))
        .collect())
}

pub async fn locale_options() -> laravel::Result<Vec<Value>> {
    if !localization::is_multilingual().await? {
        return Ok(Vec::new());
    }

    Ok(localization::active_locales()
        .await
        .iter()
        .map(|locale| json!({ "code": locale.code, "name": locale.name }))
        .collect())
}

pub async fn statuses() -> Vec<Value> {
    let mut statuses = Vec::new();
    for status in [
        PublishingStatus::Draft,
        PublishingStatus::Published,
        PublishingStatus::Private,
        PublishingStatus::Scheduled,
    ] {
        statuses.push(status_json(status).await);
    }
    statuses
}

fn status_filter<C: HasPublishing>(status: &str) -> Option<laravel::db::Condition> {
    match status {
        "scheduled" => Some(C::status_column().eq(ContentStatus::Published) & C::published_at_column().is_future()),
        "draft" => Some(C::status_column().eq(ContentStatus::Draft)),
        "published" => Some(C::status_column().eq(ContentStatus::Published)),
        "private" => Some(C::status_column().eq(ContentStatus::Private)),
        _ => None,
    }
}

fn direction(filters: &PageFilters) -> &'static str {
    if filters.direction == "asc" { "asc" } else { "desc" }
}

fn sort(filters: &PageFilters) -> &'static str {
    match filters.sort.as_str() {
        "title" => "title",
        "updated_at" => "updated_at",
        _ => "created_at",
    }
}

pub async fn index(auth: Auth<User>, Query(filters): Query<PageFilters>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "pages.view").await?;
    let settings = SiteSettings::current().await?;
    let descending = direction(&filters) == "desc";
    let mut query = Page::query();

    if let Some(condition) = status_filter::<Page>(&filters.status) {
        query = query.filter(condition);
    }
    if !filters.q.trim().is_empty() {
        query = query.filter(Page::translation_like("title", filters.q.trim()));
    }
    query = match (sort(&filters), descending) {
        ("title", _) => Page::order_by_translation(query, "title", descending),
        ("updated_at", true) => query.order_by(Page::updated_at.desc()),
        ("updated_at", false) => query.order_by(Page::updated_at.asc()),
        (_, true) => query.order_by(Page::created_at.desc()),
        (_, false) => query.order_by(Page::created_at.asc()),
    };

    let paginator = query.paginate(PER_PAGE).await?.with_query_string();
    let ids: Vec<i64> = paginator.items().iter().map(|page| page.id).collect();
    let titles = titles::<Page>(&ids).await?;
    let slugs = slugs::<Page>(&ids).await?;
    let home = settings.home_page_id().await?;
    let configured_home = settings.configured_home_page_id();
    let locale = localization::current_locale();
    let mut rows = Vec::with_capacity(ids.len());

    for page in paginator.items() {
        let path = if Some(page.id) == home {
            "/".to_owned()
        } else {
            format!("/{}", slugs.get(&page.id).cloned().unwrap_or_default())
        };

        rows.push(json!({
            "id": page.id,
            "title": titles.get(&page.id).cloned().unwrap_or_default(),
            "url": localization::localized_url(&path, &locale).await,
            "status": status_json(page.computed_status()).await,
            "published_locales": page.published_locales(),
            "updated_at": page.updated_at.strftime("%b %d, %Y %H:%M").to_string(),
            "is_home": Some(page.id) == home,
            "deletable": Some(page.id) != configured_home,
        }));
    }

    let mut pages = serde_json::to_value(paginator.map(|page| page.id))?;
    pages["data"] = Value::Array(rows);

    Ok(inertia::render(
        "Pages/Index",
        props! {
            pages => pages,
            filters => json!({
                "q": filters.q,
                "status": filters.status,
                "sort": sort(&filters),
                "direction": direction(&filters),
            }),
            statuses => statuses().await,
            locales => locale_options().await?,
            categories => category_options().await?,
            can => json!({
                "create": viewer.may("pages.create").await?,
                "edit": viewer.may("pages.edit").await?,
                "delete": viewer.may("pages.delete").await?,
            }),
        },
    ))
}

fn edit_path(id: i64) -> String {
    format!("/admin/pages/{id}/edit")
}

pub async fn edit(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<InertiaPage> {
    authorize(&auth, "pages.view").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    Ok(inertia::render(
        "Placeholder",
        props! { title => page.translation("title").await?, settings => false },
    ))
}

pub async fn store(auth: Auth<User>, form: ValidRequest<NewPage>) -> laravel::Result<Redirect> {
    authorize(&auth, "pages.create").await?;
    let page = content_actions::create_page(form.title.trim()).await?;

    Ok(Redirect::to(edit_path(page.id)))
}

pub async fn duplicate(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<NewPage>,
) -> laravel::Result<Redirect> {
    authorize(&auth, "pages.create").await?;
    let source = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let copy = content_actions::duplicate_page(&source, Some(form.title.trim())).await?;

    Ok(Redirect::to(edit_path(copy.id)))
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "pages.delete").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    if Some(page.id) == SiteSettings::current().await?.configured_home_page_id() {
        return Ok(Redirect::back().with("toast", toast(localization::t(HOME_PAGE_KEPT).await, "danger", None)));
    }

    content_actions::delete(page).await?;

    Ok(Redirect::back().with("toast", toast(localization::t(PAGE_DELETED).await, "success", None)))
}

pub async fn counted(count: usize, none: &str, one: &str, many: &str, category: &str) -> String {
    let template = match count {
        0 => none,
        1 => one,
        _ => many,
    };

    localization::t(template)
        .await
        .replace(":count", &count.to_string())
        .replace(":category", category)
}

pub async fn bulk(auth: Auth<User>, form: ValidRequest<BulkAction>) -> laravel::Result<Redirect> {
    let ability = if form.action == "delete" {
        "pages.delete"
    } else {
        "pages.edit"
    };
    authorize(&auth, ability).await?;

    let mut ids = form.ids.clone();
    ids.sort_unstable();
    ids.dedup();
    let pages = Page::query().filter(Page::id.is_in(ids)).get().await?;

    let (text, variant) = match form.action.as_str() {
        "publish" => {
            let mut count = 0;
            for mut page in pages {
                if page.computed_status() != PublishingStatus::Published {
                    content_actions::set_status(&mut page, PublishingStatus::Published).await?;
                    count += 1;
                }
            }
            (
                counted(
                    count,
                    "The selected pages are already published.",
                    ":count page published.",
                    ":count pages published.",
                    "",
                )
                .await,
                "success",
            )
        }
        "unpublish" => {
            let mut count = 0;
            for mut page in pages {
                if page.status != ContentStatus::Draft {
                    content_actions::set_status(&mut page, PublishingStatus::Draft).await?;
                    count += 1;
                }
            }
            (
                counted(
                    count,
                    "The selected pages are already drafts.",
                    ":count page unpublished.",
                    ":count pages unpublished.",
                    "",
                )
                .await,
                "success",
            )
        }
        "category" => {
            let category_id = form.category_id.unwrap_or_default();
            let Some(category) = category_options()
                .await?
                .into_iter()
                .find(|option| option["id"] == category_id)
            else {
                laravel::validation::invalid!(category_id => localization::t("Choose a category.").await);
            };
            let mut count = 0;
            for mut page in pages {
                if content_actions::add_to_category(&mut page, category_id).await? {
                    count += 1;
                }
            }
            let name = category["name"].as_str().unwrap_or_default();
            (
                counted(
                    count,
                    "The selected pages are already in :category.",
                    ":count page added to :category.",
                    ":count pages added to :category.",
                    name,
                )
                .await,
                "success",
            )
        }
        "delete" => {
            let home = SiteSettings::current().await?.configured_home_page_id();
            let (kept, deletable): (Vec<Page>, Vec<Page>) = pages.into_iter().partition(|page| Some(page.id) == home);
            let count = deletable.len();
            for page in deletable {
                content_actions::delete(page).await?;
            }
            let message = counted(
                count,
                "No pages deleted.",
                ":count page deleted.",
                ":count pages deleted.",
                "",
            )
            .await;
            if kept.is_empty() {
                (message, "success")
            } else {
                (
                    format!(
                        "{message} {}",
                        localization::t(
                            "The homepage was kept. Choose another homepage in Settings → General to delete it."
                        )
                        .await
                    ),
                    "warning",
                )
            }
        }
        _ => return Err(laravel::abort(422)),
    };

    Ok(Redirect::back().with("toast", toast(text, variant, None)))
}
