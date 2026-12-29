use laravel::auth::Auth;
use laravel::db;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::content_list::{
    category_options, counted, deleted, list_statuses, locale_options, publishing_date, slugs, soonest_first,
    sort_direction, status_filter, statuses, titles, with_kept_copies,
};
use crate::http::handlers::site;
use crate::http::handlers::users::{authorize, toast};
use crate::localization;
use crate::models::behaviours::{HasBlocks, HasPublishing, HasRevisions, HasSlugs, HasTranslations, PublishingStatus};
use crate::models::{ContentStatus, Page, User};
use crate::services::admin_shell::Access;
use crate::services::autosave::{self, CHANGES_DISCARDED};
use crate::services::block_editor;
use crate::services::block_sources::title_of;
use crate::services::content_actions::{self, status_json};
use crate::services::content_drafts::{self, DRAFT_DISCARDED, DRAFT_SAVED, DraftInput, NO_CHANGES, NOT_PUBLISHED};
use crate::services::content_editor::{self, CHANGED_ELSEWHERE, ContentForm, EditorRules, Saving};
use crate::services::editor_media::{self, MediaRole};
use crate::services::previews::{self, PageDraft};
use crate::services::role_presets::DEVELOPER;
use crate::services::search_words::every_word;
use crate::services::site_settings::SiteSettings;
use crate::services::{linked_blocks, redirects, revision_history, viewer_clock};

pub const PER_PAGE: u64 = 20;
pub const HOME_PAGE_KEPT: &str =
    "The homepage can’t be deleted. Choose another homepage in Settings → Site → General first.";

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
    #[validate(required.message("Enter a title."), max_length(255).message("Use :max characters or fewer."))]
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
        "" if soonest_first::<Page>(&filters.status).is_some() => "",
        _ => "updated_at",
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
        query = query.filter(every_word(&filters.q, |word| Page::translation_like("title", word)));
    }
    query = match (sort(&filters), descending) {
        ("title", _) => Page::order_by_translation(query, "title", descending),
        ("updated_at", false) => query.order_by(Page::updated_at.asc()).order_by(Page::id.asc()),
        ("", _) if let Some(soonest) = soonest_first::<Page>(&filters.status) => {
            query.order_by(soonest).order_by(Page::id.asc())
        }
        _ => query.order_by(Page::updated_at.desc()).order_by(Page::id.desc()),
    };

    let paginator = query.paginate(PER_PAGE).await?.with_query_string();
    let ids: Vec<i64> = paginator.items().iter().map(|page| page.id).collect();
    let titles = titles::<Page>(&ids).await?;
    let slugs = slugs::<Page>(&ids).await?;
    let drafted = content_drafts::drafted_ids::<Page>(&ids).await?;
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
            "publishing_date": publishing_date(page),
            "has_draft": drafted.contains(&page.id),
            "published_locales": page.published_locales(),
            "updated_at": viewer_clock::shown(page.updated_at),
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
            statuses => list_statuses().await,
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

#[laravel::query]
pub struct EditorQuery {
    #[default]
    locale: String,
    restore: Option<i64>,
    kept: Option<i64>,
}

pub async fn edit(
    auth: Auth<User>,
    Params(id): Params<i64>,
    Query(query): Query<EditorQuery>,
) -> laravel::Result<InertiaPage> {
    let editor = authorize(&auth, "pages.edit").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let settings = SiteSettings::current().await?;
    let menus = content_editor::menu_options().await?;
    let menu_keys: Vec<String> = menus
        .iter()
        .filter_map(|menu| menu["key"].as_str().map(str::to_owned))
        .collect();
    let locales = content_editor::editor_locales().await?;
    let mut form = page_form(&page, &menu_keys).await?;
    let mut blocks = block_editor::editor_blocks(&page).await?;
    let restoring = revision_history::requested(&page, query.restore).await?;
    let draft = page.draft_row().await?;
    let kept = match restoring {
        Some(_) => None,
        None => autosave::find(&page, editor.id).await?,
    };
    let showing_kept = kept
        .as_ref()
        .is_some_and(|kept| query.kept.is_some() || form["version"] == kept.version.as_str());
    if let Some(revision) = &restoring {
        revision_history::restore_form(&revision.content, &mut form, &media_roles().await?, &menu_keys).await?;
        blocks = revision_history::restored_blocks(&page, &revision.content).await?;
    } else if let Some(kept) = kept.as_ref().filter(|_| showing_kept) {
        if let Some(version) = form["version"].as_str().filter(|version| *version != kept.version) {
            autosave::adopt(&page, editor.id, kept, version).await?;
        }
        content_drafts::load_form(&kept.content, &mut form, &media_roles().await?, &menu_keys).await?;
        blocks = revision_history::restored_blocks(&page, &kept.content).await?;
    } else if let Some(draft) = &draft {
        content_drafts::load_form(&draft.content, &mut form, &media_roles().await?, &menu_keys).await?;
        blocks = revision_history::restored_blocks(&page, &draft.content).await?;
    }
    let can_draft = content_drafts::allowed(&page);
    let mut draft_links = serde_json::Map::new();
    for code in locales.iter().filter_map(|locale| locale["code"].as_str()) {
        if can_draft {
            draft_links.insert(
                code.to_owned(),
                json!(previews::draft_preview_url("page", page.id, code).await?),
            );
        } else if !page.slug_in(code).await?.is_empty() && !page.is_live_in_locale(Some(code)).await? {
            draft_links.insert(
                code.to_owned(),
                json!(previews::page_preview_url(&page, Some(code)).await?),
            );
        }
    }

    Ok(inertia::render(
        "Pages/Edit",
        props! {
            page => json!({
                "id": page.id,
                "title": page.translation("title").await?,
                "is_home": settings.home_page_id().await? == Some(page.id),
                "updated_at": page.updated_at.to_string(),
            }),
            form => form,
            linked_blocks => linked_blocks::for_editor(&Access::of(&editor).await?, &blocks).await?,
            blocks => blocks,
            can_draft => can_draft,
            draft => match &draft {
                Some(draft) => Some(content_drafts::notice(&page, draft, &editor).await?),
                None => None,
            },
            kept => kept.map(|kept| json!({ "saved_at": kept.saved_at, "shown": showing_kept })),
            restored_from => restoring.and_then(|revision| revision.created_at.map(|created_at| created_at.to_string())),
            block_types => block_editor::block_types(),
            block_options => block_editor::block_options().await?,
            draft_links => draft_links,
            draft_days => previews::PREVIEW_DAYS,
            locale => content_editor::requested_locale(&query.locale, &locales),
            default_locale => localization::default_locale(),
            locales => locales,
            statuses => statuses().await,
            categories => category_options().await?,
            menus => menus,
            app_url => laravel::config().app.url.trim_end_matches('/').to_owned(),
            members => settings.allows_registration(),
            can => json!({
                "developer": editor.may(DEVELOPER).await?,
                "create_categories": editor.may("categories.create").await?,
            }),
        },
    ))
}

async fn media_roles() -> laravel::Result<Vec<MediaRole>> {
    Ok(vec![MediaRole::og_image(&localization::active_locale_codes().await?)])
}

async fn page_form(page: &Page, menu_keys: &[String]) -> laravel::Result<Value> {
    let mut form = content_editor::form_json(page, menu_keys).await?;
    form["media"] = editor_media::editor_media(page, &media_roles().await?).await?;

    Ok(form)
}

pub async fn revisions(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Json<Value>> {
    let editor = authorize(&auth, "pages.edit").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    Ok(Json(json!(revision_history::history(&page, &editor).await?)))
}

async fn check(page: &Page, form: &ContentForm, editor: &User, saving: Saving) -> laravel::Result<DraftInput> {
    if saving != Saving::Autosave && form.version.as_deref() != Some(content_editor::version(page).await?.as_str()) {
        invalid!(version => localization::t(CHANGED_ELSEWHERE).await);
    }

    let developer = editor.may(DEVELOPER).await?;
    let mut errors = InvalidInput::new();
    let roles = media_roles().await?;
    let media = if saving == Saving::Autosave {
        editor_media::read_media(form.media.as_ref(), &roles)
    } else {
        editor_media::check_media(&mut errors, form.media.as_ref(), &roles).await
    };
    if saving != Saving::Autosave
        && form.unpublish_at.as_deref().is_some_and(|at| !at.is_empty())
        && SiteSettings::current().await?.home_page_id().await? == Some(page.id)
    {
        errors.add(
            "unpublish_at",
            localization::t("The homepage can’t have a take-down date.").await,
        );
    }
    let checked = content_editor::check_with(
        page,
        form,
        &EditorRules {
            access: &Access::of(editor).await?,
            base_path: "",
            schedule_message: "Choose a date to schedule this page.",
            can_create_categories: editor.may("categories.create").await?,
            developer,
            saving,
        },
        errors,
    )
    .await?;
    let layout = content_editor::layout(page, form.layout.as_ref(), developer).await?;
    let metadata = content_editor::metadata(page, form, &checked, layout);

    Ok(DraftInput {
        checked,
        media,
        metadata,
        data: None,
    })
}

pub async fn update(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<ContentForm>,
) -> laravel::Result<Redirect> {
    let editor = authorize(&auth, "pages.edit").await?;
    let mut page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let DraftInput {
        checked,
        media,
        metadata,
        ..
    } = check(&page, &form, &editor, Saving::Live).await?;

    let before = page.computed_status();
    let settings = (page.published_locales(), page.unpublish_at());

    let changed = db::transaction(async |_| {
        page.record_baseline_revision().await?;
        let previous_paths = redirects::live_paths(&page).await?;
        let (status, published_at) = page.publication_attributes(checked.status, checked.published_at);

        update!(page {
            status,
            published_at,
            metadata: Some(metadata),
            updated_at: laravel::now(),
        })
        .await?;
        page.update_translations(&checked.texts).await?;
        page.update_slugs(&checked.slugs).await?;
        redirects::redirect_moved_content(&page, &previous_paths).await?;
        if let Some(blocks) = &checked.blocks {
            page.update_blocks(blocks).await?;
        }
        content_editor::sync_categories(&page, &checked).await?;
        editor_media::sync_media(&page, &media).await?;
        let revised = page.record_revision().await?;
        let drafted = page.discard_draft().await?;
        content_actions::content_saved(&page, before, revised).await?;

        Ok(revised || drafted || settings != (page.published_locales(), page.unpublish_at()))
    })
    .await?;
    autosave::saved(&page, editor.id, form.version.as_deref()).await?;

    let mut toast = content_editor::saved_toast(&page, before, changed, form.locale.as_deref()).await?;
    if SiteSettings::current().await?.home_page_id().await? == Some(page.id) {
        toast["link"] = content_editor::view_link("/").await;
    }

    Ok(
        content_editor::edit_redirect(&edit_path(page.id), form.locale.as_deref())
            .await?
            .with("toast", toast),
    )
}

pub async fn save_draft(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<ContentForm>,
) -> laravel::Result<Redirect> {
    let editor = authorize(&auth, "pages.edit").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let input = check(&page, &form, &editor, Saving::Draft).await?;
    if !content_drafts::allowed(&page) {
        invalid!(status => localization::t(NOT_PUBLISHED).await);
    }
    let saved = content_drafts::save(&page, input).await?;
    autosave::saved(&page, editor.id, form.version.as_deref()).await?;

    Ok(
        content_editor::edit_redirect(&edit_path(page.id), form.locale.as_deref())
            .await?
            .with("toast", draft_toast(saved).await),
    )
}

pub async fn discard_draft(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let editor = authorize(&auth, "pages.edit").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    content_drafts::discard(&page).await?;
    autosave::forget(&page, editor.id).await?;

    Ok(Redirect::to(edit_path(page.id)).with("toast", toast(localization::t(DRAFT_DISCARDED).await, "success", None)))
}

pub async fn keep_changes(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<ContentForm>,
) -> laravel::Result<Json<Value>> {
    let editor = authorize(&auth, "pages.edit").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let input = check(&page, &form, &editor, Saving::Autosave).await?;
    let version = form.version.as_deref().unwrap_or_default();

    Ok(Json(autosave::keep(&page, editor.id, version, input).await?))
}

pub async fn discard_changes(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let editor = authorize(&auth, "pages.edit").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    autosave::forget(&page, editor.id).await?;

    Ok(Redirect::to(edit_path(page.id)).with(
        "toast",
        toast(localization::t(CHANGES_DISCARDED).await, "success", None),
    ))
}

pub async fn draft_toast(saved: bool) -> Value {
    if saved {
        toast(localization::t(DRAFT_SAVED).await, "success", None)
    } else {
        toast(localization::t(NO_CHANGES).await, "warning", None)
    }
}

pub async fn preview(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<ContentForm>,
) -> laravel::Result<Json<Value>> {
    let editor = authorize(&auth, "pages.edit").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let locales = content_editor::editor_locales().await?;
    let locale = content_editor::requested_locale(form.locale.as_deref().unwrap_or_default(), &locales);
    let text = |texts: &std::collections::BTreeMap<String, Option<String>>| {
        texts.get(&locale).cloned().flatten().unwrap_or_default()
    };
    let draft = PageDraft {
        page_id: page.id,
        title: text(&form.title),
        description: text(&form.description),
        layout: content_editor::layout(&page, form.layout.as_ref(), editor.may(DEVELOPER).await?).await?,
        blocks: previews::draft_blocks(
            &linked_blocks::visible(&Access::of(&editor).await?, form.blocks.as_deref().unwrap_or_default()).await?,
        )
        .await?,
        locale,
    };
    let token = previews::store_page_draft(&draft, editor.id).await?;

    Ok(Json(json!({ "url": format!("/admin/pages/{id}/preview/{token}") })))
}

pub async fn show_preview(
    auth: Auth<User>,
    Params((id, token)): Params<(i64, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let editor = authorize(&auth, "pages.edit").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let draft = previews::page_draft(id, editor.id, &token)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    localization::use_locale(&draft.locale).await;

    site::render_draft(page, draft, auth, request).await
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
    let copy = content_actions::duplicate_page(&source, form.title.trim()).await?;

    Ok(Redirect::to(edit_path(copy.id)))
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "pages.delete").await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    if Some(page.id) == SiteSettings::current().await?.configured_home_page_id() {
        return Ok(Redirect::back().with("toast", toast(localization::t(HOME_PAGE_KEPT).await, "danger", None)));
    }

    let copies = linked_blocks::places_keeping_copies::<Page>(&[page.id]).await?;
    let title = title_of(&page).await?;
    content_actions::delete(page).await?;
    let text = with_kept_copies(deleted(&title).await, copies).await;

    Ok(Redirect::back().with("toast", toast(text, "success", None)))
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
            let deleted: Vec<i64> = deletable.iter().map(|page| page.id).collect();
            let copies = linked_blocks::places_keeping_copies::<Page>(&deleted).await?;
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
            let message = with_kept_copies(message, copies).await;
            if kept.is_empty() {
                (message, "success")
            } else {
                (
                    format!(
                        "{message} {}",
                        localization::t(
                            "The homepage was kept. Choose another homepage in Settings → Site → General to delete it."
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
