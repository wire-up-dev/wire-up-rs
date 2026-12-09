use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::http::handlers::content_list::{
    category_options, counted, locale_options, slugs, sort_direction, status_filter, statuses, titles,
};
use crate::http::handlers::users::{authorize, toast};
use crate::localization;
use crate::models::behaviours::{HasPublishing, HasTranslations, PublishingStatus};
use crate::models::{ContentStatus, Page, User};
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
    pub title: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct BulkAction {
    #[validate(required)]
    pub action: String,
    #[serde(default)]
    pub ids: Vec<i64>,
    #[serde(default)]
    pub category_id: Option<i64>,
}

fn direction(filters: &PageFilters) -> &'static str {
    sort_direction(&filters.direction)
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
