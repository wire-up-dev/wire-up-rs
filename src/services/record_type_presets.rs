use serde_json::{Value, json};

use crate::localization;
use crate::models::{DURATION_FIELD, FieldPlacement, FieldType, PRICE_FIELD};

pub const BILLING_FIELD: &str = "billing";
pub const SHIPPABLE_FIELD: &str = "shippable";
pub const BILLING_OPTIONS: [&str; 3] = ["One-time", "Monthly", "Yearly"];
pub const CHARGE_FIELD: &str = "charge_when_booking";
pub const LOCATION_FIELD: &str = "booking_location";

pub struct Preset {
    pub key: &'static str,
    pub slug_prefix: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    pub sellable: bool,
    pub fields: Vec<Value>,
}

pub fn field(key: &str, kind: FieldType, label: &str, overrides: Value) -> Value {
    let mut field = json!({
        "key": key,
        "type": kind.value(),
        "label": { localization::default_locale(): label },
        "required": false,
        "translatable": kind.is_translatable_by_default(),
        "column": false,
        "sortable": false,
        "searchable": false,
        "filterable": false,
        "help": "",
        "options": [],
        "prefills": null,
        "placement": kind.default_placement().value(),
    });

    if let (Some(field), Value::Object(overrides)) = (field.as_object_mut(), overrides) {
        field.extend(overrides);
    }

    field
}

fn content_fields(placement: FieldPlacement) -> Vec<Value> {
    vec![
        field(
            "heading",
            FieldType::Text,
            "Heading on the page",
            json!({
                "prefills": "title",
                "placement": placement.value(),
                "help": "Leave empty to use the title.",
            }),
        ),
        field(
            "overview",
            FieldType::RichText,
            "Description",
            json!({ "prefills": "description", "placement": placement.value() }),
        ),
    ]
}

fn sellable_fields() -> Vec<Value> {
    vec![
        field(
            PRICE_FIELD,
            FieldType::Money,
            "Price",
            json!({ "column": true, "sortable": true, "translatable": false }),
        ),
        field(
            BILLING_FIELD,
            FieldType::Select,
            "Billing",
            json!({ "translatable": false, "options": BILLING_OPTIONS, "placement": "hidden" }),
        ),
        field(
            SHIPPABLE_FIELD,
            FieldType::Boolean,
            "Needs shipping",
            json!({ "translatable": false, "placement": "hidden" }),
        ),
    ]
}

fn bookable_fields() -> Vec<Value> {
    vec![
        field(
            DURATION_FIELD,
            FieldType::Number,
            "Length",
            json!({ "translatable": false, "required": true, "column": true, "help": "In minutes, in steps of 5." }),
        ),
        field(
            PRICE_FIELD,
            FieldType::Money,
            "Price",
            json!({ "column": true, "sortable": true, "translatable": false }),
        ),
        field(
            CHARGE_FIELD,
            FieldType::Boolean,
            "Charge when booking",
            json!({
                "translatable": false,
                "help": "Visitors pay through Stripe before the booking is confirmed.",
                "placement": "hidden",
            }),
        ),
        field(
            LOCATION_FIELD,
            FieldType::Text,
            "Where it happens",
            json!({
                "help": "An address, or how you will meet online. Shown in the confirmation email.",
                "placement": "hidden",
            }),
        ),
    ]
}

fn key_of(field: &Value) -> &str {
    field.get("key").and_then(Value::as_str).unwrap_or_default()
}

fn append_missing(mut fields: Vec<Value>, additions: Vec<Value>) -> Vec<Value> {
    for addition in additions {
        if !fields.iter().any(|field| key_of(field) == key_of(&addition)) {
            fields.push(addition);
        }
    }

    fields
}

pub fn with_sellable_fields(mut fields: Vec<Value>) -> Vec<Value> {
    let sellable = sellable_fields();

    for field in &mut fields {
        if sellable.iter().any(|definition| key_of(definition) == key_of(field))
            && let Some(map) = field.as_object_mut()
        {
            map.insert("translatable".to_owned(), Value::Bool(false));
        }
    }

    append_missing(fields, sellable)
}

pub fn with_bookable_fields(fields: Vec<Value>) -> Vec<Value> {
    append_missing(fields, bookable_fields())
}

pub fn sellable_additions() -> Vec<Value> {
    sellable_fields()
}

pub fn bookable_additions() -> Vec<Value> {
    bookable_fields()
}

pub fn all() -> Vec<Preset> {
    let main = || content_fields(FieldPlacement::Main);
    let photo = || field("photo", FieldType::Photo, "Photo", json!({}));

    vec![
        Preset {
            key: "product",
            slug_prefix: "products",
            icon: "shopping-bag",
            name: "Products",
            sellable: true,
            fields: with_sellable_fields(
                [
                    content_fields(FieldPlacement::Sidebar),
                    vec![
                        field("gallery", FieldType::MediaGallery, "Gallery", json!({})),
                        field(
                            PRICE_FIELD,
                            FieldType::Money,
                            "Price",
                            json!({ "column": true, "sortable": true }),
                        ),
                        field(
                            "regular_price",
                            FieldType::Money,
                            "Regular price",
                            json!({ "placement": "hidden" }),
                        ),
                        field(
                            "sku",
                            FieldType::Text,
                            "SKU",
                            json!({
                                "translatable": false,
                                "searchable": true,
                                "column": true,
                                "help": "Your own product code, for your records.",
                                "placement": "hidden",
                            }),
                        ),
                    ],
                ]
                .concat(),
            ),
        },
        Preset {
            key: "service",
            slug_prefix: "services",
            icon: "wrench-screwdriver",
            name: "Services",
            sellable: false,
            fields: [main(), vec![photo()]].concat(),
        },
        Preset {
            key: "post",
            slug_prefix: "blog",
            icon: "newspaper",
            name: "Blog posts",
            sellable: false,
            fields: [main(), vec![photo()]].concat(),
        },
        Preset {
            key: "event",
            slug_prefix: "events",
            icon: "calendar-days",
            name: "Events",
            sellable: false,
            fields: [
                main(),
                vec![
                    field(
                        "starts_at",
                        FieldType::Datetime,
                        "Starts",
                        json!({ "column": true, "sortable": true }),
                    ),
                    field("ends_at", FieldType::Datetime, "Ends", json!({ "placement": "hidden" })),
                    field(
                        "location",
                        FieldType::Text,
                        "Location",
                        json!({ "translatable": false }),
                    ),
                    photo(),
                ],
            ]
            .concat(),
        },
        Preset {
            key: "team-member",
            slug_prefix: "team",
            icon: "users",
            name: "Team members",
            sellable: false,
            fields: [
                main(),
                vec![
                    field(
                        "role",
                        FieldType::Text,
                        "Role",
                        json!({ "column": true, "placement": "main" }),
                    ),
                    photo(),
                ],
            ]
            .concat(),
        },
        Preset {
            key: "project",
            slug_prefix: "projects",
            icon: "rectangle-group",
            name: "Projects",
            sellable: false,
            fields: [
                main(),
                vec![
                    field(
                        "client",
                        FieldType::Text,
                        "Client",
                        json!({ "translatable": false, "column": true }),
                    ),
                    field("link", FieldType::Url, "Link", json!({ "translatable": false })),
                ],
            ]
            .concat(),
        },
        Preset {
            key: "job",
            slug_prefix: "jobs",
            icon: "briefcase",
            name: "Jobs",
            sellable: false,
            fields: [
                main(),
                vec![
                    field(
                        "location",
                        FieldType::Text,
                        "Location",
                        json!({ "translatable": false }),
                    ),
                    field("department", FieldType::Text, "Department", json!({})),
                    field(
                        "employment_type",
                        FieldType::Text,
                        "Employment type",
                        json!({ "column": true }),
                    ),
                ],
            ]
            .concat(),
        },
    ]
}

pub fn label_in(field: &Value, locale: &str) -> String {
    match field.get("label") {
        Some(Value::Object(labels)) => labels
            .get(locale)
            .or_else(|| labels.values().next())
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        Some(Value::String(label)) => label.clone(),
        _ => String::new(),
    }
}
