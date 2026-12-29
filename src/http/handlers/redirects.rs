use laravel::auth::Auth;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization;
use crate::models::{NotFoundPath, Redirect as RedirectRule, User};
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::redirects::{self, ImportSummary, RedirectOrigin};
use crate::services::viewer_clock;

const PER_PAGE: u64 = 25;
const MAX_IMPORT_ROWS: usize = 5000;
const MAX_IMPORT_BYTES: u64 = 2 * 1024 * 1024;
const IMPORT_SUMMARY: &str = "redirect_import_summary";

#[laravel::query]
pub struct RedirectFilters {
    #[default]
    q: String,
    #[default]
    tab: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct RedirectForm {
    #[validate(required.message("Enter the old address."), max_length(500).message("Use :max characters or fewer."), label = "old address")]
    from: String,
    #[validate(required.message("Enter the new address."), max_length(2048).message("Use :max characters or fewer."), label = "new address")]
    to: String,
    #[validate(required.message("Choose a type."), one_of(["301", "302"]).message("Choose a type."), label = "type")]
    status_code: u16,
}

#[laravel::input]
#[validate(anyone)]
pub struct RedirectImport {
    csv: Option<UploadedFile>,
}

pub async fn index(
    auth: Auth<User>,
    session: Session,
    Query(filters): Query<RedirectFilters>,
) -> laravel::Result<Page> {
    let viewer = authorize(&auth, "settings.view").await?;
    let search = filters.q.trim();
    let mut query = RedirectRule::query();

    if !search.is_empty() {
        query =
            query.filter(RedirectRule::from.like(format!("%{search}%")) | RedirectRule::to.like(format!("%{search}%")));
    }

    let never = localization::t("Never").await;
    let automatic = localization::t("Automatic").await;
    let imported = localization::t("Imported").await;
    let redirects = query
        .order_by(RedirectRule::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string()
        .map(|redirect| {
            json!({
                "id": redirect.id,
                "from": redirect.from,
                "to": redirect.to,
                "status_code": redirect.status_code,
                "origin": match redirect.origin.as_str() {
                    "automatic" => Some(&automatic),
                    "import" => Some(&imported),
                    _ => None::<&String>,
                },
                "hits": redirect.hits,
                "last_used": redirect.last_hit_at.map_or_else(|| never.clone(), viewer_clock::shown),
            })
        });
    let not_found = NotFoundPath::query()
        .order_by(NotFoundPath::hits.desc())
        .order_by(NotFoundPath::last_seen_at.desc())
        .order_by(NotFoundPath::id.desc())
        .paginate(PER_PAGE)
        .page_name("not_found_page")
        .await?
        .with_query_string()
        .map(|path| {
            json!({
                "id": path.id,
                "path": path.path,
                "referrer": path.referrer,
                "hits": path.hits,
                "last_seen": viewer_clock::shown(path.last_seen_at),
            })
        });

    Ok(inertia::render(
        "Redirects/Index",
        props! {
            redirects => redirects,
            not_found => not_found,
            filters => json!({ "q": filters.q, "tab": if filters.tab == "not-found" { "not-found" } else { "redirects" } }),
            import_summary => session.get::<Value>(IMPORT_SUMMARY),
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

pub async fn store(auth: Auth<User>, form: ValidRequest<RedirectForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    save(&form, None).await
}

pub async fn update(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<RedirectForm>,
) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let redirect = RedirectRule::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    save(&form, Some(redirect)).await
}

async fn save(form: &RedirectForm, existing: Option<RedirectRule>) -> laravel::Result<Redirect> {
    let redirect = redirects::save(&form.from, &form.to, form.status_code, RedirectOrigin::Manual, existing).await?;

    entry(ActivityEvent::RedirectSaved)
        .subject("redirect", redirect.id, &redirect.from)
        .record()
        .await;

    Ok(Redirect::back().with(
        "toast",
        toast(localization::t("Redirect saved.").await, "success", None),
    ))
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    if let Some(redirect) = RedirectRule::find(id).await? {
        let from = redirect.from.clone();
        redirect.delete().await?;
        redirects::flush().await?;

        entry(ActivityEvent::RedirectDeleted)
            .subject("redirect", id, &from)
            .record()
            .await;
    }

    Ok(Redirect::back().with(
        "toast",
        toast(localization::t("Redirect deleted.").await, "success", None),
    ))
}

pub async fn dismiss(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    NotFoundPath::query().filter(NotFoundPath::id.eq(id)).delete().await?;

    Ok(Redirect::back())
}

pub async fn import(auth: Auth<User>, form: ValidRequest<RedirectImport>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let Some(csv) = &form.csv else {
        invalid!(csv => localization::t("Choose a CSV file.").await);
    };
    let extension = csv.client_extension().unwrap_or_default().to_lowercase();
    if !matches!(extension.as_str(), "csv" | "txt") {
        invalid!(csv => localization::t("Choose a CSV file.").await);
    }
    if csv.size() > MAX_IMPORT_BYTES {
        invalid!(csv => localization::t("The CSV file can be up to 2 MB.").await);
    }
    let Ok(contents) = String::from_utf8(csv.bytes().await?) else {
        invalid!(csv => localization::t("Save the CSV file with UTF-8 text and try again.").await);
    };

    let rows = redirects::csv_rows(&contents);
    if rows.len() > MAX_IMPORT_ROWS {
        invalid!(csv => localization::t("Import up to :count redirects at a time.").await.replace(":count", "5,000"));
    }

    let summary: ImportSummary = redirects::import(rows, RedirectOrigin::Import).await?;

    if summary.added + summary.updated > 0 {
        entry(ActivityEvent::RedirectsImported)
            .properties(json!({ "added": summary.added, "updated": summary.updated }))
            .record()
            .await;
    }

    Ok(Redirect::back().with(IMPORT_SUMMARY, serde_json::to_value(summary)?))
}
