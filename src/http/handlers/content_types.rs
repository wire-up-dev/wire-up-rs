use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, settings_saved, toast};
use crate::localization;
use crate::models::{FieldPlacement, FieldType, RecordType, User};
use crate::services::record_type_editor::{self, flag, placement_value, prefills, text};
use crate::services::record_type_presets::{self as presets, label_in};
use crate::services::{deleted_records, feeds, record_types};

#[laravel::input]
#[validate(anyone)]
pub struct ContentTypesForm {
    #[serde(default)]
    types: Vec<Value>,
}

fn editor_field(field: &Value, placement: Option<&'static str>, locale: &str) -> Value {
    let options: Vec<&str> = field
        .get("options")
        .and_then(Value::as_array)
        .map(|options| options.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    json!({
        "key": text(field, "key"),
        "type": field.get("type").and_then(Value::as_str).unwrap_or("text"),
        "label": label_in(field, locale),
        "required": flag(field, "required"),
        "translatable": flag(field, "translatable"),
        "column": flag(field, "column"),
        "sortable": flag(field, "sortable"),
        "searchable": flag(field, "searchable"),
        "filterable": flag(field, "filterable"),
        "help": text(field, "help"),
        "options": options.join("\n"),
        "prefills": prefills(field),
        "record_type": text(field, "record_type"),
        "multiple": flag(field, "multiple"),
        "placement": placement.unwrap_or_else(|| placement_value(field)),
    })
}

async fn editor_type(record_type: &RecordType, locale: &str) -> laravel::Result<Value> {
    let fields: Vec<Value> = record_type
        .field_list()
        .iter()
        .map(|field| {
            editor_field(
                &Value::Object(field.clone()),
                Some(record_type.placement_for(field).value()),
                locale,
            )
        })
        .collect();

    Ok(json!({
        "id": record_type.id,
        "key": record_type.key,
        "name": record_type.name,
        "translations": record_types::name_translations(record_type.id).await?,
        "slug_prefix": record_type.slug_prefix,
        "icon": record_type.icon,
        "breadcrumbs": record_type.breadcrumbs,
        "has_detail_page": record_type.has_detail_page,
        "has_index_page": record_type.has_index_page,
        "sellable": record_type.sellable,
        "bookable": record_type.bookable,
        "admin_only": record_type.admin_only,
        "fields": fields,
        "feed_url": feeds::path(record_type)
            .map(|path| format!("{}{path}", laravel::config().app.url.trim_end_matches('/'))),
        "record_count": record_types::record_count(record_type).await?,
        "linked_from": record_types::linked_from_other_types(record_type).await?,
    }))
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let locale = localization::default_locale();
    let mut types = Vec::new();

    for record_type in RecordType::query()
        .order_by(RecordType::position.asc())
        .order_by(RecordType::id.asc())
        .get()
        .await?
    {
        types.push(editor_type(&record_type, &locale).await?);
    }

    let to_editor =
        |fields: Vec<Value>| -> Vec<Value> { fields.iter().map(|field| editor_field(field, None, &locale)).collect() };
    let preset_list: Vec<Value> = presets::all()
        .into_iter()
        .map(|preset| {
            json!({
                "key": preset.key,
                "name": preset.name,
                "slug_prefix": preset.slug_prefix,
                "icon": preset.icon,
                "sellable": preset.sellable,
                "fields": to_editor(preset.fields),
            })
        })
        .collect();
    let field_types: Vec<Value> = FieldType::ALL
        .iter()
        .map(|kind| {
            json!({
                "value": kind.value(),
                "label": kind.label(),
                "group": kind.group(),
                "icon": kind.icon(),
                "translatable": kind.is_translatable_by_default(),
                "can_translate": kind.can_be_translated(),
                "placement": kind.default_placement().value(),
                "options": kind.supports_options(),
                "filterable": kind.is_filterable(),
                "list": kind.is_list(),
            })
        })
        .collect();
    let placements: Vec<Value> = FieldPlacement::ALL
        .iter()
        .map(|placement| json!({ "value": placement.value(), "label": placement.label() }))
        .collect();
    let extra_locales: Vec<Value> = localization::active_locales()
        .await
        .iter()
        .filter(|active| active.code != locale)
        .map(|active| json!({ "code": active.code, "name": active.name }))
        .collect();

    Ok(inertia::render(
        "Settings/ContentTypes",
        props! {
            types => types,
            presets => preset_list,
            sellable_fields => to_editor(presets::sellable_additions()),
            bookable_fields => to_editor(presets::bookable_additions()),
            field_types => field_types,
            placements => placements,
            extra_locales => extra_locales,
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<ContentTypesForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let text = match record_type_editor::save(&form.types).await? {
        0 => return Ok(settings_saved().await),
        1 => localization::t("Settings saved. 1 redirect was added, so the old address keeps working.").await,
        count => {
            localization::t_with(
                "Settings saved. :count redirects were added, so the old addresses keep working.",
                &[("count", &count.to_string())],
            )
            .await
        }
    };

    Ok(Redirect::back().with("toast", toast(text, "success", None)))
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    let record_type = RecordType::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    let deleted = deleted_records::count(&record_type).await?;
    let message = if deleted > 0 && record_types::record_count(&record_type).await? == 0 {
        toast(
            localization::t("Its deleted items can still be restored. Delete them for good first.").await,
            "danger",
            None,
        )
    } else if record_types::delete(record_type).await? {
        toast(localization::t("Content type deleted.").await, "success", None)
    } else {
        toast(
            localization::t("This content type is still in use.").await,
            "danger",
            None,
        )
    };

    Ok(Redirect::back().with("toast", message))
}
