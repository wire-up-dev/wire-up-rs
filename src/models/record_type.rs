use laravel::model::{Faker, HasMany, IntoCreate, MorphMany, create, factory, model};
use laravel::str::Str;
use laravel::time::Timestamp;

use serde_json::Value;

use crate::localization;
use crate::models::{
    Field, FieldPlacement, FieldType, Record, Translatable, Translation, field_key, field_type, is_translatable,
};

#[model]
pub struct RecordType {
    pub id: i64,
    pub key: String,
    pub slug_prefix: String,
    #[default]
    pub icon: String,
    pub name: String,
    pub fields: Option<serde_json::Value>,
    #[default]
    pub breadcrumbs: bool,
    #[default]
    pub has_detail_page: bool,
    #[default]
    pub has_index_page: bool,
    #[default]
    pub sellable: bool,
    #[default]
    pub bookable: bool,
    #[default]
    pub admin_only: bool,
    #[default]
    pub position: u32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub records: HasMany<Record>,
    #[morph_many(Translation::translatable)]
    pub translations: MorphMany<Translation>,
}

impl RecordType {
    pub fn shown_icon(&self) -> &str {
        if self.icon.is_empty() {
            "rectangle-stack"
        } else {
            &self.icon
        }
    }
}

#[factory(RecordType)]
pub struct RecordTypeFactory;

impl RecordTypeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<RecordType> {
        let key = fake.unique().slug();
        let slug_prefix = key.clone();

        create!(RecordType {
            key,
            slug_prefix,
            name: fake.word(),
        })
    }
}

const TEMPLATE_PLACEMENTS: [(&str, &[(&str, &str)]); 4] = [
    (
        "product",
        &[
            ("gallery", "main"),
            ("heading", "sidebar"),
            ("overview", "sidebar"),
            ("current_price", "sidebar"),
        ],
    ),
    (
        "event",
        &[
            ("heading", "main"),
            ("overview", "main"),
            ("starts_at", "main"),
            ("location", "main"),
            ("photo", "sidebar"),
        ],
    ),
    (
        "project",
        &[
            ("heading", "main"),
            ("overview", "main"),
            ("client", "main"),
            ("link", "main"),
        ],
    ),
    (
        "team-member",
        &[
            ("heading", "main"),
            ("overview", "main"),
            ("role", "main"),
            ("photo", "sidebar"),
        ],
    ),
];

const DEFAULT_TEMPLATE_PLACEMENTS: &[(&str, &str)] = &[("heading", "main"), ("overview", "main"), ("photo", "sidebar")];

impl RecordType {
    pub fn field_list(&self) -> Vec<Field> {
        self.fields
            .as_ref()
            .and_then(Value::as_array)
            .map(|fields| fields.iter().filter_map(|field| field.as_object().cloned()).collect())
            .unwrap_or_default()
    }

    pub fn field_by_key(&self, key: &str) -> Option<Field> {
        self.field_list().into_iter().find(|field| field_key(field) == key)
    }

    pub fn placement_for(&self, field: &Field) -> FieldPlacement {
        if let Some(stored) = field
            .get("placement")
            .and_then(Value::as_str)
            .and_then(FieldPlacement::from_value)
        {
            return stored;
        }

        if field_type(field) == Some(FieldType::Relationship) {
            return FieldPlacement::Main;
        }

        let placements = TEMPLATE_PLACEMENTS
            .iter()
            .find(|(key, _)| *key == self.key)
            .map_or(DEFAULT_TEMPLATE_PLACEMENTS, |(_, placements)| placements);
        let key = field_key(field);

        placements
            .iter()
            .find(|(field, _)| *field == key)
            .and_then(|(_, placement)| FieldPlacement::from_value(placement))
            .unwrap_or(FieldPlacement::Hidden)
    }

    pub fn fields_placed_in(&self, placement: FieldPlacement) -> Vec<Field> {
        self.field_list()
            .into_iter()
            .filter(|field| self.placement_for(field) == placement)
            .collect()
    }

    pub fn field_label(&self, field: &Field) -> String {
        let label = field.get("label").and_then(Value::as_object);
        let non_empty = |value: &Value| value.as_str().filter(|text| !text.is_empty()).map(str::to_owned);

        label
            .and_then(|label| label.get(&localization::current_locale()).and_then(non_empty))
            .or_else(|| label.and_then(|label| label.values().find_map(non_empty)))
            .unwrap_or_else(|| field_key(field))
    }

    pub fn displayable_fields(&self) -> Vec<Field> {
        self.field_list()
            .into_iter()
            .filter(|field| {
                !["heading", "overview"].contains(&field_key(field).as_str())
                    && !field_type(field).is_some_and(FieldType::is_media)
            })
            .collect()
    }

    pub fn pick_fields(&self, keys: &[String]) -> Vec<Field> {
        keys.iter()
            .filter_map(|key| self.field_by_key(key))
            .filter(|field| !field_type(field).is_some_and(FieldType::is_media))
            .collect()
    }

    pub fn searchable_fields(&self) -> Vec<(String, bool)> {
        self.field_list()
            .into_iter()
            .filter(|field| field.get("searchable").is_some_and(crate::models::behaviours::truthy))
            .filter(|field| !field_type(field).is_some_and(FieldType::is_media))
            .map(|field| (field_key(&field), is_translatable(&field)))
            .collect()
    }

    fn flagged(&self, flag: &str) -> Vec<Field> {
        self.field_list()
            .into_iter()
            .filter(|field| field.get(flag).is_some_and(crate::models::behaviours::truthy))
            .collect()
    }

    pub fn index_column_fields(&self) -> Vec<Field> {
        self.flagged("column")
    }

    pub fn filterable_fields(&self) -> Vec<Field> {
        self.flagged("filterable")
            .into_iter()
            .filter(|field| field_type(field).is_some_and(FieldType::is_filterable))
            .collect()
    }

    pub fn sortable_field_keys(&self) -> Vec<String> {
        self.flagged("sortable")
            .iter()
            .filter(|field| !field_type(field).is_some_and(|kind| kind.is_media() || kind.is_list()))
            .map(field_key)
            .collect()
    }

    pub fn has_image_field(&self) -> bool {
        self.field_list()
            .iter()
            .any(|field| field_type(field).is_some_and(|kind| kind.accepts_media().contains(&"image")))
    }

    pub async fn relationships_to(key: &str) -> laravel::Result<Vec<(RecordType, Field)>> {
        let mut links = Vec::new();

        for record_type in RecordType::query().get().await? {
            for field in record_type.field_list() {
                if field_type(&field) == Some(FieldType::Relationship)
                    && field.get("record_type").and_then(Value::as_str) == Some(key)
                {
                    links.push((record_type.clone(), field));
                }
            }
        }

        Ok(links)
    }

    pub async fn item_name(&self) -> laravel::Result<String> {
        let name = self.display_name().await?.to_lowercase();
        let singular = name.singular();

        Ok(if singular == name {
            format!("{name} entry")
        } else {
            singular
        })
    }

    pub async fn display_name(&self) -> laravel::Result<String> {
        let translated = Translation::query()
            .filter(
                Translation::translatable_type.eq(laravel::model::MorphType::<Translatable>::of::<RecordType>())
                    & Translation::translatable_id.eq(self.id)
                    & Translation::key.eq("name")
                    & Translation::locale.eq(localization::current_locale()),
            )
            .first()
            .await?
            .and_then(|translation| translation.body)
            .unwrap_or_default();

        Ok(if translated.is_empty() {
            self.name.clone()
        } else {
            translated
        })
    }
}
