use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::db;
use laravel::db::{Builder, Condition};
use laravel::http::Download;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest, invalid};
use serde_json::{Value, json};

use crate::http::handlers::content_list::{
    category_options, counted, deleted, list_statuses, locale_options, publishing_date, slugs, soonest_first,
    sort_direction, status_filter, statuses, titles, with_kept_copies,
};
use crate::http::handlers::pages::{BulkAction, NewPage, PER_PAGE, draft_toast};
use crate::http::handlers::site;
use crate::http::handlers::users::{authorize, toast};
use crate::localization;
use crate::models::behaviours::{
    DELETED_SOURCE, HasBlocks, HasCategories, HasPublishing, HasRevisions, HasSlugs, HasTranslations, PublishingStatus,
};
use crate::models::{
    ContentStatus, Field, FieldType, Record, RecordType, User, field_key, field_type, is_translatable,
};
use crate::services::admin_shell::Access;
use crate::services::autosave::{self, CHANGES_DISCARDED};
use crate::services::block_sources::title_of;
use crate::services::content_actions::{self, status_json};
use crate::services::content_drafts::{self, DRAFT_DISCARDED, DraftInput, NOT_PUBLISHED};
use crate::services::content_editor::{self, CHANGED_ELSEWHERE, ContentForm, EditorRules, Saving};
use crate::services::media_urls::media_image_url;
use crate::services::previews::{self, RecordDraft};
use crate::services::role_presets::DEVELOPER;
use crate::services::site_search_query::matching_search;
use crate::services::site_settings::SiteSettings;
use crate::services::{
    block_editor, deleted_records, editor_media, linked_blocks, record_editor, redirects, revision_history,
};
use crate::services::{csv_export, record_field_text, viewer_clock};

#[laravel::query]
pub struct RecordFilters {
    #[default]
    q: String,
    #[default]
    status: String,
    #[default]
    sort: String,
    #[default]
    direction: String,
    #[default]
    f: BTreeMap<String, String>,
    #[default]
    ids: Vec<i64>,
}

async fn record_type(key: &str) -> laravel::Result<RecordType> {
    RecordType::query()
        .filter(RecordType::key.eq(key))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

async fn record_of(record_type: &RecordType, id: i64) -> laravel::Result<Record> {
    Record::query()
        .filter(Record::id.eq(id) & Record::record_type_id.eq(record_type.id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

fn ability(record_type: &RecordType, action: &str) -> String {
    format!("records.{}.{action}", record_type.key)
}

fn field_path(field: &Field) -> String {
    let key = field_key(field);
    if is_translatable(field) {
        format!("{key}->{}", localization::current_locale())
    } else {
        key
    }
}

fn sort_column(record_type: &RecordType, filters: &RecordFilters) -> String {
    let sort = filters.sort.as_str();

    if sort == "title" || record_type.sortable_field_keys().iter().any(|key| key == sort) {
        sort.to_owned()
    } else if sort.is_empty() && !record_type.admin_only && soonest_first::<Record>(&filters.status).is_some() {
        String::new()
    } else {
        "updated_at".to_owned()
    }
}

fn filter_values(record_type: &RecordType, filters: &RecordFilters) -> BTreeMap<String, String> {
    record_type
        .filterable_fields()
        .iter()
        .filter_map(|field| {
            let key = field_key(field);
            filters
                .f
                .get(&key)
                .filter(|value| !value.is_empty())
                .map(|value| (key, value.clone()))
        })
        .collect()
}

fn records_query(record_type: &RecordType, filters: &RecordFilters) -> Builder<Record> {
    let mut query = Record::query().filter(Record::record_type_id.eq(record_type.id));

    if !record_type.admin_only
        && let Some(condition) = status_filter::<Record>(&filters.status)
    {
        query = query.filter(condition);
    }
    if !filters.q.trim().is_empty() {
        query = query.filter(matching_search(filters.q.trim(), record_type));
    }

    for field in record_type.filterable_fields() {
        let Some(value) = filters.f.get(&field_key(&field)).filter(|value| !value.is_empty()) else {
            continue;
        };
        let path = Record::data.path(field_path(&field));
        let condition: Condition = match field_type(&field) {
            Some(FieldType::Boolean) => path.eq(value == "1"),
            Some(FieldType::MultiSelect) => path.json_contains(value.as_str()),
            _ => path.eq(value.as_str()),
        };
        query = query.filter(condition);
    }

    let descending = sort_direction(&filters.direction) == "desc";
    let column = sort_column(record_type, filters);
    if column.is_empty()
        && let Some(soonest) = soonest_first::<Record>(&filters.status)
    {
        return query.order_by(soonest).order_by(Record::id.asc());
    }

    match column.as_str() {
        "title" => Record::order_by_translation(query, "title", descending),
        "updated_at" if descending => query.order_by(Record::updated_at.desc()).order_by(Record::id.desc()),
        "updated_at" => query.order_by(Record::updated_at.asc()).order_by(Record::id.asc()),
        key => {
            let path = Record::data.path(
                record_type
                    .field_by_key(key)
                    .map(|field| field_path(&field))
                    .unwrap_or_default(),
            );
            query.order_by(if descending { path.desc() } else { path.asc() })
        }
    }
}

async fn type_json(record_type: &RecordType) -> laravel::Result<Value> {
    let name = record_type.display_name().await?;

    Ok(json!({
        "key": record_type.key,
        "name": name,
        "item_name": record_type.item_name().await?,
        "admin_only": record_type.admin_only,
        "has_image_field": record_type.has_image_field(),
    }))
}

pub async fn index(
    auth: Auth<User>,
    Params(key): Params<String>,
    Query(filters): Query<RecordFilters>,
) -> laravel::Result<InertiaPage> {
    let record_type = record_type(&key).await?;
    let viewer = authorize(&auth, &ability(&record_type, "view")).await?;
    let can_delete = viewer.may(&ability(&record_type, "delete")).await?;
    let showing_deleted = can_delete && filters.status == DELETED_SOURCE;
    let deleted = if showing_deleted {
        Some(deleted_records::list(&record_type, &viewer, PER_PAGE).await?)
    } else {
        None
    };
    let column_fields = record_type.index_column_fields();
    let sortable = record_type.sortable_field_keys();

    let paginator = records_query(&record_type, &filters)
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let ids: Vec<i64> = paginator.items().iter().map(|record| record.id).collect();
    let titles = titles::<Record>(&ids).await?;
    let slugs = slugs::<Record>(&ids).await?;
    let drafted = content_drafts::drafted_ids::<Record>(&ids).await?;
    let locale = localization::current_locale();
    let mut linked = BTreeMap::new();
    for field in &column_fields {
        if field_type(field) == Some(FieldType::Relationship) {
            linked.insert(
                field_key(field),
                record_field_text::linked_titles(paginator.items(), field).await?,
            );
        }
    }
    let mut rows = Vec::with_capacity(ids.len());

    for record in paginator.items() {
        let mut columns = Vec::with_capacity(column_fields.len());
        for field in &column_fields {
            columns.push(match linked.get(&field_key(field)) {
                Some(titles) => record_field_text::relationship_column(record, field, titles),
                None => record_field_text::column(record, &record_type, field, false).await?,
            });
        }
        let thumbnail = if record_type.has_image_field() {
            record
                .primary_image(&record_type)
                .await?
                .map(|item| media_image_url(&item, 200))
        } else {
            None
        };
        let slug = slugs.get(&record.id).cloned().unwrap_or_default();
        let url = if record_type.admin_only || slug.is_empty() {
            None
        } else {
            Some(localization::localized_url(&format!("/{}/{slug}", record_type.slug_prefix), &locale).await)
        };

        rows.push(json!({
            "id": record.id,
            "title": titles.get(&record.id).cloned().unwrap_or_default(),
            "thumbnail": thumbnail,
            "columns": columns,
            "url": url,
            "status": status_json(record.computed_status()).await,
            "publishing_date": publishing_date(record),
            "has_draft": drafted.contains(&record.id),
            "published_locales": record.published_locales(),
            "updated_at": viewer_clock::shown(record.updated_at),
        }));
    }

    let mut records = serde_json::to_value(paginator.map(|record| record.id))?;
    records["data"] = Value::Array(rows);

    let columns: Vec<Value> = column_fields
        .iter()
        .map(|field| {
            let key = field_key(field);
            json!({
                "key": key,
                "label": record_type.field_label(field),
                "sortable": sortable.contains(&key),
            })
        })
        .collect();
    let field_filters: Vec<Value> = record_type
        .filterable_fields()
        .iter()
        .map(|field| {
            json!({
                "key": field_key(field),
                "label": record_type.field_label(field),
                "type": field_type(field).map(FieldType::value),
                "options": field.get("options").cloned().unwrap_or_else(|| json!([])),
            })
        })
        .collect();

    Ok(inertia::render(
        "Records/Index",
        props! {
            record_type => type_json(&record_type).await?,
            records => records,
            columns => columns,
            field_filters => field_filters,
            filters => json!({
                "q": filters.q,
                "status": if showing_deleted || (!record_type.admin_only && filters.status != DELETED_SOURCE) {
                    filters.status.clone()
                } else {
                    String::new()
                },
                "sort": sort_column(&record_type, &filters),
                "direction": sort_direction(&filters.direction),
                "f": filter_values(&record_type, &filters),
            }),
            statuses => if record_type.admin_only { Vec::new() } else { list_statuses().await },
            deleted => deleted,
            has_deleted => can_delete && deleted_records::count(&record_type).await? > 0,
            locales => locale_options().await?,
            categories => category_options().await?,
            can => json!({
                "create": viewer.may(&ability(&record_type, "create")).await?,
                "edit": viewer.may(&ability(&record_type, "edit")).await?,
                "delete": can_delete,
            }),
        },
    ))
}

fn edit_path(record_type: &RecordType, id: i64) -> String {
    format!("/admin/records/{}/{id}/edit", record_type.key)
}

#[laravel::query]
pub struct EditorQuery {
    #[default]
    locale: String,
    restore: Option<i64>,
    kept: Option<i64>,
}

pub async fn revisions(auth: Auth<User>, Params((key, id)): Params<(String, i64)>) -> laravel::Result<Json<Value>> {
    let record_type = record_type(&key).await?;
    let editor = authorize(&auth, &ability(&record_type, "edit")).await?;
    let record = record_of(&record_type, id).await?;

    Ok(Json(json!(revision_history::history(&record, &editor).await?)))
}

pub async fn edit(
    auth: Auth<User>,
    Params((key, id)): Params<(String, i64)>,
    Query(query): Query<EditorQuery>,
) -> laravel::Result<InertiaPage> {
    let record_type = record_type(&key).await?;
    let editor = authorize(&auth, &ability(&record_type, "edit")).await?;
    let record = record_of(&record_type, id).await?;
    let settings = SiteSettings::current().await?;
    let menus = content_editor::menu_options().await?;
    let menu_keys: Vec<String> = menus
        .iter()
        .filter_map(|menu| menu["key"].as_str().map(str::to_owned))
        .collect();
    let locales = content_editor::editor_locales().await?;
    let codes = localization::active_locale_codes().await?;
    let roles = record_editor::media_roles(&record_type, &codes, &record.published_locales());
    let mut form = content_editor::form_json(&record, &menu_keys).await?;
    form["values"] = record_editor::editor_data(&record_type, record.data.as_ref(), &codes);
    form["media"] = editor_media::editor_media(&record, &roles).await?;
    let mut blocks = block_editor::editor_blocks(&record).await?;
    let restoring = revision_history::requested(&record, query.restore).await?;
    let draft = record.draft_row().await?;
    let kept = match restoring {
        Some(_) => None,
        None => autosave::find(&record, editor.id).await?,
    };
    let showing_kept = kept
        .as_ref()
        .is_some_and(|kept| query.kept.is_some() || form["version"] == kept.version.as_str());
    if let Some(revision) = &restoring {
        revision_history::restore_form(&revision.content, &mut form, &roles, &menu_keys).await?;
        form["values"] = record_editor::editor_data(&record_type, revision.content.get("data"), &codes);
        blocks = revision_history::restored_blocks(&record, &revision.content).await?;
    } else if let Some(kept) = kept.as_ref().filter(|_| showing_kept) {
        if let Some(version) = form["version"].as_str().filter(|version| *version != kept.version) {
            autosave::adopt(&record, editor.id, kept, version).await?;
        }
        content_drafts::load_form(&kept.content, &mut form, &roles, &menu_keys).await?;
        form["values"] = record_editor::editor_data(&record_type, kept.content.get("data"), &codes);
        blocks = revision_history::restored_blocks(&record, &kept.content).await?;
    } else if let Some(draft) = &draft {
        content_drafts::load_form(&draft.content, &mut form, &roles, &menu_keys).await?;
        form["values"] = record_editor::editor_data(&record_type, draft.content.get("data"), &codes);
        blocks = revision_history::restored_blocks(&record, &draft.content).await?;
    }
    form["stock"] = json!(record.stock.map(|stock| stock.to_string()).unwrap_or_default());
    form["loaded_stock"] = json!(record.stock);
    let can_draft = can_draft(&record_type, &record);
    let mut draft_links = serde_json::Map::new();
    for code in locales.iter().filter_map(|locale| locale["code"].as_str()) {
        if can_draft {
            draft_links.insert(
                code.to_owned(),
                json!(previews::draft_preview_url("record", record.id, code).await?),
            );
        } else if !record.slug_in(code).await?.is_empty() && !record.is_live_in_locale(Some(code)).await? {
            draft_links.insert(
                code.to_owned(),
                json!(previews::record_preview_url(&record, Some(code)).await?),
            );
        }
    }

    Ok(inertia::render(
        "Records/Edit",
        props! {
            record => json!({
                "id": record.id,
                "title": record.translation("title").await?,
                "updated_at": record.updated_at.to_string(),
            }),
            record_type => json!({
                "key": record_type.key,
                "name": record_type.display_name().await?,
                "item_name": record_type.item_name().await?,
                "admin_only": record_type.admin_only,
                "sellable": record_type.sellable,
                "slug_prefix": record_type.slug_prefix,
            }),
            fields => record_editor::editor_fields(&record_type).await?,
            form => form,
            linked_blocks => linked_blocks::for_editor(&Access::of(&editor).await?, &blocks).await?,
            blocks => blocks,
            can_draft => can_draft,
            draft => match &draft {
                Some(draft) => Some(content_drafts::notice(&record, draft, &editor).await?),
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
            currency => json!({
                "symbol": settings.currency_symbol().await?,
                "decimals": settings.currency_decimals().await?,
            }),
            can => json!({
                "developer": editor.may(DEVELOPER).await?,
                "create_categories": editor.may("categories.create").await?,
            }),
        },
    ))
}

fn can_draft(record_type: &RecordType, record: &Record) -> bool {
    !record_type.admin_only && content_drafts::allowed(record)
}

async fn check(
    record_type: &RecordType,
    record: &Record,
    form: &mut ContentForm,
    editor: &User,
    saving: Saving,
) -> laravel::Result<(DraftInput, Option<u32>)> {
    if saving != Saving::Autosave && form.version.as_deref() != Some(content_editor::version(record).await?.as_str()) {
        invalid!(version => localization::t(CHANGED_ELSEWHERE).await);
    }

    let stays_draft = !record_type.admin_only && form.status.as_deref() == Some("draft");
    let checked_type = if saving == Saving::Live && !stays_draft {
        record_type.clone()
    } else {
        record_editor::without_required(record_type)
    };
    let locales = localization::active_locale_codes().await?;
    let input = form.data.clone().unwrap_or(Value::Null);
    record_editor::apply_prefills(record_type, &input, form, &locales);

    let mut errors = InvalidInput::new();
    let data = record_editor::check_data(&mut errors, &checked_type, &input, &form.published_locales, &locales).await?;
    let stock = if saving == Saving::Live {
        record_editor::check_stock(&mut errors, form.stock.as_ref()).await
    } else {
        record.stock
    };
    let roles = record_editor::media_roles(&checked_type, &locales, &form.published_locales);
    let media = if saving == Saving::Autosave {
        editor_media::read_media(form.media.as_ref(), &roles)
    } else {
        editor_media::check_media(&mut errors, form.media.as_ref(), &roles).await
    };
    let developer = editor.may(DEVELOPER).await?;
    let checked = content_editor::check_with(
        record,
        form,
        &EditorRules {
            access: &Access::of(editor).await?,
            base_path: &record_type.slug_prefix,
            schedule_message: &format!("Choose a date to schedule this {}.", record_type.item_name().await?),
            can_create_categories: editor.may("categories.create").await?,
            developer,
            saving,
        },
        errors,
    )
    .await?;
    let layout = content_editor::layout(record, form.layout.as_ref(), developer).await?;
    let metadata = content_editor::metadata(record, form, &checked, layout);

    Ok((
        DraftInput {
            checked,
            media,
            metadata,
            data: Some(data),
        },
        stock,
    ))
}

pub async fn update(
    auth: Auth<User>,
    Params((key, id)): Params<(String, i64)>,
    mut form: ValidRequest<ContentForm>,
) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    let editor = authorize(&auth, &ability(&record_type, "edit")).await?;
    let mut record = record_of(&record_type, id).await?;
    let (input, stock) = check(&record_type, &record, &mut form, &editor, Saving::Live).await?;
    let DraftInput {
        checked,
        media,
        metadata,
        data,
    } = input;
    let loaded_stock = form
        .loaded_stock
        .as_ref()
        .and_then(Value::as_u64)
        .map(|stock| stock as u32);
    let stock_changed = record_type.sellable && stock != loaded_stock;

    let before = record.computed_status();
    let settings = (record.published_locales(), record.unpublish_at());

    let changed = db::transaction(async |_| {
        record.record_baseline_revision().await?;
        let previous_paths = redirects::live_paths(&record).await?;
        let (status, published_at) = record.publication_attributes(checked.status, checked.published_at);

        update!(record {
            status,
            published_at,
            metadata: Some(metadata),
            data: data.map(Value::Object),
            updated_at: laravel::now(),
        })
        .await?;
        if stock_changed {
            update!(record { stock }).await?;
        }
        record.update_translations(&checked.texts).await?;
        record.update_slugs(&checked.slugs).await?;
        redirects::redirect_moved_content(&record, &previous_paths).await?;
        if let Some(blocks) = &checked.blocks {
            record.update_blocks(blocks).await?;
        }
        content_editor::sync_categories(&record, &checked).await?;
        editor_media::sync_media(&record, &media).await?;
        let revised = record.record_revision().await?;
        let drafted = record.discard_draft().await?;
        content_actions::content_saved(&record, before, revised).await?;

        Ok(revised || drafted || settings != (record.published_locales(), record.unpublish_at()) || stock_changed)
    })
    .await?;
    autosave::saved(&record, editor.id, form.version.as_deref()).await?;

    let toast = if record_type.admin_only {
        editor_media::make_documents_private(&record).await?;
        toast(localization::t(content_editor::CHANGES_SAVED).await, "success", None)
    } else {
        content_editor::saved_toast(&record, before, changed, form.locale.as_deref()).await?
    };

    Ok(
        content_editor::edit_redirect(&edit_path(&record_type, record.id), form.locale.as_deref())
            .await?
            .with("toast", toast),
    )
}

pub async fn save_draft(
    auth: Auth<User>,
    Params((key, id)): Params<(String, i64)>,
    mut form: ValidRequest<ContentForm>,
) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    let editor = authorize(&auth, &ability(&record_type, "edit")).await?;
    let record = record_of(&record_type, id).await?;
    let (input, _) = check(&record_type, &record, &mut form, &editor, Saving::Draft).await?;
    if !can_draft(&record_type, &record) {
        invalid!(status => localization::t(NOT_PUBLISHED).await);
    }
    let saved = content_drafts::save(&record, input).await?;
    autosave::saved(&record, editor.id, form.version.as_deref()).await?;

    Ok(
        content_editor::edit_redirect(&edit_path(&record_type, record.id), form.locale.as_deref())
            .await?
            .with("toast", draft_toast(saved).await),
    )
}

pub async fn discard_draft(auth: Auth<User>, Params((key, id)): Params<(String, i64)>) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    let editor = authorize(&auth, &ability(&record_type, "edit")).await?;
    let record = record_of(&record_type, id).await?;
    content_drafts::discard(&record).await?;
    autosave::forget(&record, editor.id).await?;

    Ok(Redirect::to(edit_path(&record_type, record.id))
        .with("toast", toast(localization::t(DRAFT_DISCARDED).await, "success", None)))
}

pub async fn keep_changes(
    auth: Auth<User>,
    Params((key, id)): Params<(String, i64)>,
    mut form: ValidRequest<ContentForm>,
) -> laravel::Result<Json<Value>> {
    let record_type = record_type(&key).await?;
    let editor = authorize(&auth, &ability(&record_type, "edit")).await?;
    let record = record_of(&record_type, id).await?;
    let (input, _) = check(&record_type, &record, &mut form, &editor, Saving::Autosave).await?;
    let version = form.version.as_deref().unwrap_or_default();

    Ok(Json(autosave::keep(&record, editor.id, version, input).await?))
}

pub async fn discard_changes(auth: Auth<User>, Params((key, id)): Params<(String, i64)>) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    let editor = authorize(&auth, &ability(&record_type, "edit")).await?;
    let record = record_of(&record_type, id).await?;
    autosave::forget(&record, editor.id).await?;

    Ok(Redirect::to(edit_path(&record_type, record.id)).with(
        "toast",
        toast(localization::t(CHANGES_DISCARDED).await, "success", None),
    ))
}

pub async fn preview(
    auth: Auth<User>,
    Params((key, id)): Params<(String, i64)>,
    form: ValidRequest<ContentForm>,
) -> laravel::Result<Json<Value>> {
    let record_type = record_type(&key).await?;
    let editor = authorize(&auth, &ability(&record_type, "edit")).await?;
    let record = record_of(&record_type, id).await?;
    let locales = content_editor::editor_locales().await?;
    let locale = content_editor::requested_locale(form.locale.as_deref().unwrap_or_default(), &locales);
    let codes = localization::active_locale_codes().await?;
    let input = form.data.clone().unwrap_or(Value::Null);
    let data = record_editor::check_data(&mut InvalidInput::new(), &record_type, &input, &[], &codes).await?;
    let media = editor_media::check_media(
        &mut InvalidInput::new(),
        form.media.as_ref(),
        &record_editor::media_roles(&record_type, &codes, &[]),
    )
    .await;
    let snapshot = record.revision_snapshot().await?;
    let stored = snapshot["media"].as_array().map(Vec::as_slice).unwrap_or_default();
    let text = |texts: &BTreeMap<String, Option<String>>| texts.get(&locale).cloned().flatten().unwrap_or_default();
    let draft = RecordDraft {
        record_id: record.id,
        title: text(&form.title),
        description: text(&form.description),
        layout: content_editor::layout(&record, form.layout.as_ref(), editor.may(DEVELOPER).await?).await?,
        data: Value::Object(data),
        media: Some(editor_media::merged_rows(stored, &media)),
        blocks: previews::draft_blocks(
            &linked_blocks::visible(&Access::of(&editor).await?, form.blocks.as_deref().unwrap_or_default()).await?,
        )
        .await?,
        locale,
    };
    let token = previews::store_record_draft(&draft, editor.id).await?;

    Ok(Json(
        json!({ "url": format!("/admin/records/{}/{}/preview/{token}", record_type.key, record.id) }),
    ))
}

pub async fn show_preview(
    auth: Auth<User>,
    Params((key, id, token)): Params<(String, i64, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let record_type = record_type(&key).await?;
    let editor = authorize(&auth, &ability(&record_type, "edit")).await?;
    let record = record_of(&record_type, id).await?;
    let draft = previews::record_draft(id, editor.id, &token)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    localization::use_locale(&draft.locale).await;

    site::render_record_draft(record, record_type, draft, auth, request).await
}

pub async fn store(
    auth: Auth<User>,
    Params(key): Params<String>,
    form: ValidRequest<NewPage>,
) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    authorize(&auth, &ability(&record_type, "create")).await?;
    let record = content_actions::create_record(&record_type, form.title.trim()).await?;

    Ok(Redirect::to(edit_path(&record_type, record.id)))
}

pub async fn duplicate(
    auth: Auth<User>,
    Params((key, id)): Params<(String, i64)>,
    form: ValidRequest<NewPage>,
) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    authorize(&auth, &ability(&record_type, "create")).await?;
    let source = record_of(&record_type, id).await?;
    let copy = content_actions::duplicate_record(&source, form.title.trim()).await?;

    Ok(Redirect::to(edit_path(&record_type, copy.id)))
}

pub async fn destroy(auth: Auth<User>, Params((key, id)): Params<(String, i64)>) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    authorize(&auth, &ability(&record_type, "delete")).await?;
    let record = record_of(&record_type, id).await?;
    let copies = linked_blocks::places_keeping_copies::<Record>(&[record.id]).await?;
    let title = title_of(&record).await?;
    content_actions::delete(record).await?;
    let text = with_kept_copies(deleted(&title).await, copies).await;

    Ok(Redirect::back().with("toast", toast(text, "success", None)))
}

pub async fn restore(auth: Auth<User>, Params((key, id)): Params<(String, i64)>) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    authorize(&auth, &ability(&record_type, "delete")).await?;
    deleted_records::restore(&record_type, id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(Redirect::back().with("toast", toast(localization::t("Item restored.").await, "success", None)))
}

pub async fn purge(auth: Auth<User>, Params((key, id)): Params<(String, i64)>) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    authorize(&auth, &ability(&record_type, "delete")).await?;
    if !deleted_records::purge(&record_type, id).await? {
        return Err(laravel::abort(404));
    }

    Ok(Redirect::back().with(
        "toast",
        toast(localization::t("Item deleted for good.").await, "success", None),
    ))
}

pub async fn bulk(
    auth: Auth<User>,
    Params(key): Params<String>,
    form: ValidRequest<BulkAction>,
) -> laravel::Result<Redirect> {
    let record_type = record_type(&key).await?;
    let action = if form.action == "delete" { "delete" } else { "edit" };
    authorize(&auth, &ability(&record_type, action)).await?;

    if record_type.admin_only && matches!(form.action.as_str(), "publish" | "unpublish") {
        return Err(laravel::abort(403));
    }

    let mut ids = form.ids.clone();
    ids.sort_unstable();
    ids.dedup();
    let records = Record::query()
        .filter(Record::record_type_id.eq(record_type.id) & Record::id.is_in(ids))
        .get()
        .await?;

    let text = match form.action.as_str() {
        "publish" => {
            let mut count = 0;
            let mut unfinished = 0;
            for mut record in records {
                if record.computed_status() == PublishingStatus::Published {
                    continue;
                }
                if record_editor::is_unfinished(&record_type, &record).await? {
                    unfinished += 1;
                } else {
                    content_actions::set_status(&mut record, PublishingStatus::Published).await?;
                    count += 1;
                }
            }
            if unfinished > 0 {
                let published = counted(count, "", ":count item published.", ":count items published.", "").await;
                let skipped = counted(
                    unfinished,
                    "",
                    ":count unfinished item was skipped. Open it and click Publish to see what’s missing.",
                    ":count unfinished items were skipped. Open each one and click Publish to see what’s missing.",
                    "",
                )
                .await;

                return Ok(Redirect::back().with(
                    "toast",
                    toast(
                        format!("{published} {skipped}").trim().to_owned(),
                        "warning",
                        Some(10_000),
                    ),
                ));
            }
            counted(
                count,
                "The selected items are already published.",
                ":count item published.",
                ":count items published.",
                "",
            )
            .await
        }
        "unpublish" => {
            let mut count = 0;
            for mut record in records {
                if record.status != ContentStatus::Draft {
                    content_actions::set_status(&mut record, PublishingStatus::Draft).await?;
                    count += 1;
                }
            }
            counted(
                count,
                "The selected items are already drafts.",
                ":count item unpublished.",
                ":count items unpublished.",
                "",
            )
            .await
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
            for mut record in records {
                if content_actions::add_to_category(&mut record, category_id).await? {
                    count += 1;
                }
            }
            counted(
                count,
                "The selected items are already in :category.",
                ":count item added to :category.",
                ":count items added to :category.",
                category["name"].as_str().unwrap_or_default(),
            )
            .await
        }
        "delete" => {
            let count = records.len();
            let deleted: Vec<i64> = records.iter().map(|record| record.id).collect();
            let copies = linked_blocks::places_keeping_copies::<Record>(&deleted).await?;
            for record in records {
                content_actions::delete(record).await?;
            }
            let message = counted(
                count,
                "No items deleted.",
                ":count item deleted.",
                ":count items deleted.",
                "",
            )
            .await;
            with_kept_copies(message, copies).await
        }
        _ => return Err(laravel::abort(422)),
    };

    Ok(Redirect::back().with("toast", toast(text, "success", None)))
}

pub async fn export(
    auth: Auth<User>,
    Params(key): Params<String>,
    Query(filters): Query<RecordFilters>,
) -> laravel::Result<Download> {
    let record_type = record_type(&key).await?;
    authorize(&auth, &ability(&record_type, "view")).await?;
    let fields = record_type.field_list();
    let publishing = !record_type.admin_only;

    let mut query = records_query(&record_type, &filters);
    if !filters.ids.is_empty() {
        query = query.filter(Record::id.is_in(filters.ids.clone()));
    }
    let records = query.get().await?;
    let ids: Vec<i64> = records.iter().map(|record| record.id).collect();
    let titles = titles::<Record>(&ids).await?;
    let slugs = slugs::<Record>(&ids).await?;
    let category_names: BTreeMap<i64, String> = category_options()
        .await?
        .into_iter()
        .filter_map(|option| Some((option["id"].as_i64()?, option["name"].as_str()?.to_owned())))
        .collect();

    let mut headers = vec![localization::t("Title").await];
    if publishing {
        headers.push(localization::t("Slug").await);
        headers.push(localization::t("Status").await);
        headers.push(localization::t("Published on").await);
        headers.push(localization::t("Take down on").await);
    }
    headers.extend(fields.iter().map(|field| record_type.field_label(field)));
    headers.push(localization::t("Categories").await);
    headers.push(localization::t("Last updated").await);

    let mut rows = Vec::with_capacity(records.len());
    for record in &records {
        let mut row = vec![titles.get(&record.id).cloned().unwrap_or_default()];
        if publishing {
            row.push(slugs.get(&record.id).cloned().unwrap_or_default());
            row.push(
                status_json(record.computed_status()).await["label"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            );
            row.push(record.published_at.map(viewer_clock::exported).unwrap_or_default());
            row.push(record.unpublish_at().map(viewer_clock::exported).unwrap_or_default());
        }
        for field in &fields {
            row.push(record_field_text::export(record, field).await?);
        }
        let categories: Vec<String> = record
            .category_ids()
            .await?
            .iter()
            .filter_map(|id| category_names.get(id).cloned())
            .collect();
        row.push(categories.join("; "));
        row.push(viewer_clock::exported(record.updated_at));
        rows.push(row);
    }

    let filename = format!("{}-{}.csv", record_type.key, laravel::now().strftime("%Y-%m-%d"));

    Ok(csv_export::download(&filename, &headers, &rows))
}
