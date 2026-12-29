use std::collections::BTreeMap;

use laravel::validation::{Field as ValidatedField, RuleError, ValidationRule};
use laravel::{context, crypt};
use serde::Serialize;
use serde_json::{Value, json};

use crate::blocks::scalar_string;
use crate::localization::{self, OLDER_REQUIRED};
use crate::models::behaviours::truthy;
use crate::services::site_settings::SiteSettings;
use crate::services::turnstile;

pub const MIN_SECONDS: i64 = 3;
pub const MAX_ATTEMPTS: u32 = 5;
pub const BUILTIN_KEYS: [&str; 5] = ["name", "email", "phone", "subject", "message"];

const STARTED_KEY: &str = "site-forms.started";

#[derive(Clone, Debug, Serialize)]
pub struct FormField {
    pub kind: &'static str,
    pub key: String,
    pub input: String,
    pub error_key: String,
    pub label: String,
    pub aria: String,
    pub placeholder: String,
    pub r#type: String,
    pub required: bool,
    pub column: &'static str,
    pub options: Vec<String>,
}

pub fn localized(content: &Value, path: &str) -> String {
    let map = path.split('.').try_fold(content, |value, segment| value.get(segment));
    let pick = |locale: String| map.and_then(|map| map.get(locale)).filter(|value| !value.is_null());

    pick(localization::current_locale())
        .or_else(|| pick(localization::default_locale()))
        .map(scalar_string)
        .unwrap_or_default()
}

pub fn has_text(html: &str) -> bool {
    !crate::blocks::template::plain_text(html).trim().is_empty()
}

fn column(content: &Value, path: &[&str]) -> &'static str {
    let value = path.iter().try_fold(content, |value, segment| value.get(segment));

    if value.and_then(Value::as_str) == Some("right") {
        "right"
    } else {
        "left"
    }
}

fn field_order(content: &Value) -> Option<Vec<String>> {
    match content.get("fieldOrder") {
        Some(Value::Array(items)) => Some(items.iter().filter_map(Value::as_str).map(str::to_owned).collect()),
        _ => None,
    }
}

pub async fn builtin_fields(content: &Value) -> Vec<FormField> {
    let order = field_order(content).unwrap_or_else(|| BUILTIN_KEYS.iter().map(|key| (*key).to_owned()).collect());
    let mut fields = Vec::new();

    for key in order {
        let Some(default) = builtin_label(&key) else {
            continue;
        };
        let default = localization::t(default).await;
        let label = localized(content, &format!("fields.{key}.label"));
        let placeholder = localized(content, &format!("fields.{key}.placeholder"));
        let required = content
            .get("fields")
            .and_then(|fields| fields.get(&key))
            .and_then(|field| field.get("required"))
            .is_some_and(truthy);

        fields.push(FormField {
            kind: "builtin",
            input: key.clone(),
            error_key: key.clone(),
            label: if !label.is_empty() {
                label.clone()
            } else if placeholder.is_empty() {
                default.clone()
            } else {
                String::new()
            },
            aria: if !label.is_empty() {
                label
            } else if !placeholder.is_empty() {
                placeholder.clone()
            } else {
                default
            },
            placeholder,
            r#type: builtin_type(&key).to_owned(),
            required,
            column: column(content, &["fields", &key, "column"]),
            options: Vec::new(),
            key,
        });
    }

    fields
}

fn builtin_label(key: &str) -> Option<&'static str> {
    match key {
        "name" => Some("Name"),
        "email" => Some("Email"),
        "phone" => Some("Phone"),
        "subject" => Some("Subject"),
        "message" => Some("Message"),
        _ => None,
    }
}

pub async fn missing(key: &str, label: &str) -> String {
    match key {
        "name" => localization::t_or_older("Enter your name.", OLDER_REQUIRED, &[("attribute", label)]).await,
        "email" => localization::t_or_older("Enter your email address.", OLDER_REQUIRED, &[("attribute", label)]).await,
        "phone" => localization::t_or_older("Enter your phone number.", OLDER_REQUIRED, &[("attribute", label)]).await,
        "subject" => localization::t_or_older("Enter a subject.", OLDER_REQUIRED, &[("attribute", label)]).await,
        "message" => localization::t_or_older("Enter a message.", OLDER_REQUIRED, &[("attribute", label)]).await,
        "select" => {
            localization::t_or_older(
                "Choose an option for “:attribute”.",
                OLDER_REQUIRED,
                &[("attribute", label)],
            )
            .await
        }
        _ => localization::t_or_older("Fill in “:attribute”.", OLDER_REQUIRED, &[("attribute", label)]).await,
    }
}

pub async fn missing_field(field: &FormField) -> String {
    let renamed = match builtin_label(&field.key) {
        Some(default) => field.key != "email" && field.aria != localization::t(default).await,
        None => true,
    };
    let key = if field.r#type == "select" {
        "select"
    } else if field.kind == "custom" || renamed {
        ""
    } else {
        &field.key
    };

    missing(key, &field.aria).await
}

fn builtin_type(key: &str) -> &'static str {
    match key {
        "email" => "email",
        "phone" => "tel",
        "message" => "textarea",
        _ => "text",
    }
}

pub async fn custom_fields(content: &Value) -> Vec<FormField> {
    let Some(Value::Array(items)) = content.get("customFields") else {
        return Vec::new();
    };
    let fallback = localization::t("Field").await;
    let mut fields = Vec::new();

    for item in items {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            continue;
        };
        let label = localized(item, "label");
        let options = item
            .get("options")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();

        fields.push(FormField {
            kind: "custom",
            key: id.to_owned(),
            input: format!("custom[{id}]"),
            error_key: format!("custom.{id}"),
            aria: if label.is_empty() {
                fallback.clone()
            } else {
                label.clone()
            },
            label,
            placeholder: String::new(),
            r#type: item.get("type").and_then(Value::as_str).unwrap_or("text").to_owned(),
            required: item.get("required").is_some_and(truthy),
            column: column(item, &["column"]),
            options,
        });
    }

    fields
}

pub async fn ordered_fields(content: &Value) -> Vec<FormField> {
    let mut builtins: Vec<Option<FormField>> = builtin_fields(content).await.into_iter().map(Some).collect();
    let mut customs: Vec<Option<FormField>> = custom_fields(content).await.into_iter().map(Some).collect();
    let mut ordered = Vec::new();

    for token in field_order(content).unwrap_or_default() {
        let found = builtins
            .iter_mut()
            .chain(customs.iter_mut())
            .find(|field| field.as_ref().is_some_and(|field| field.key == token));
        if let Some(field) = found.and_then(Option::take) {
            ordered.push(field);
        }
    }

    ordered.extend(builtins.into_iter().flatten());
    ordered.extend(customs.into_iter().flatten());

    ordered
}

pub fn page_started_token() -> String {
    rendered_started_token().unwrap_or_else(|| {
        let token = started_token();
        context::add_hidden(STARTED_KEY, &token);

        token
    })
}

pub fn rendered_started_token() -> Option<String> {
    context::get_hidden::<String>(STARTED_KEY).filter(|token| !token.is_empty())
}

pub fn started_token() -> String {
    crypt::encrypt_string(&laravel::now().timestamp().as_second().to_string()).unwrap_or_default()
}

pub fn filled_too_fast(token: Option<&str>) -> bool {
    let started = token
        .and_then(|token| crypt::decrypt_string(token).ok())
        .and_then(|started| started.parse::<i64>().ok());

    started.is_none_or(|started| laravel::now().timestamp().as_second() - started < MIN_SECONDS)
}

pub fn recipients(content: &Value, settings: &SiteSettings) -> Vec<String> {
    let raw = content.get("recipient").map(scalar_string).unwrap_or_default();
    let emails: Vec<String> = raw
        .split(|character: char| character == ',' || character.is_whitespace())
        .map(str::trim)
        .filter(|email| !email.is_empty() && is_email(email))
        .map(str::to_owned)
        .collect();

    if !emails.is_empty() {
        return emails;
    }

    let contact = settings.contact_email();
    if !contact.is_empty() {
        return vec![contact];
    }

    let from = laravel::config().mail.from.email().to_owned();
    if from.is_empty() { Vec::new() } else { vec![from] }
}

pub struct DomainEnding;

impl ValidationRule for DomainEnding {
    async fn validate(&self, field: &ValidatedField<'_>) -> Result<(), RuleError> {
        let address = field.value.and_then(|value| value.as_str()).unwrap_or_default();
        let incomplete = address
            .rsplit_once('@')
            .is_some_and(|(_, domain)| domain.split('.').filter(|label| !label.trim().is_empty()).count() < 2);

        if incomplete {
            Err(field.reject("The :attribute must end with a domain, such as example.com."))
        } else {
            Ok(())
        }
    }
}

pub fn is_email(value: &str) -> bool {
    let Some((local, domain)) = value.rsplit_once('@') else {
        return false;
    };

    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
        && !local.contains('@')
}

pub async fn contact_data(block_id: i64, content: &Value, settings: &SiteSettings) -> Value {
    let rows = content
        .get("textareaRows")
        .and_then(|rows| {
            rows.as_i64()
                .or_else(|| rows.as_str().and_then(|rows| rows.parse().ok()))
        })
        .filter(|rows| (2..=30).contains(rows))
        .unwrap_or(5);
    let layout = content
        .get("layout")
        .and_then(Value::as_str)
        .filter(|layout| matches!(*layout, "stacked" | "split" | "full"))
        .unwrap_or("stacked");
    let submit_align = content
        .get("submitAlign")
        .and_then(Value::as_str)
        .filter(|align| matches!(*align, "left" | "center" | "right"))
        .unwrap_or("left");
    let submit = localized(content, "submitText");
    let success = localized(content, "successMessage");

    json!({
        "form": form_name(block_id),
        "fields": ordered_fields(content).await,
        "heading": localized(content, "heading"),
        "intro": localized(content, "description"),
        "submit": if submit.is_empty() { localization::t("Send").await } else { submit },
        "success": if success.is_empty() { localization::t("Thanks, your message has been sent.").await } else { success },
        "layout": layout,
        "rows": rows,
        "submit_align": submit_align,
        "hidden": hidden_fields(block_id, settings),
    })
}

pub async fn newsletter_data(block_id: i64, content: &Value, settings: &SiteSettings) -> Value {
    let text = async |key: &str, default: Option<&str>| {
        let value = localized(content, key);
        match default {
            _ if has_text(&value) => value,
            Some(default) => localization::t(default).await,
            None => String::new(),
        }
    };
    let success = localized(content, "successMessage");

    json!({
        "form": form_name(block_id),
        "asks_name": content.get("askName") == Some(&Value::Bool(true)),
        "inline": content.get("layout").and_then(Value::as_str) != Some("stacked"),
        "centered": content.get("align").and_then(Value::as_str) != Some("left"),
        "heading": text("heading", None).await,
        "intro": text("intro", None).await,
        "name_placeholder": text("namePlaceholder", Some("First name")).await,
        "email_placeholder": text("emailPlaceholder", Some("Your email")).await,
        "button": text("buttonText", Some("Subscribe")).await,
        "success": if has_text(&success) {
            success
        } else {
            escape(&localization::t("Thanks for signing up!").await)
        },
        "privacy": text("privacyNote", None).await,
        "hidden": hidden_fields(block_id, settings),
    })
}

fn hidden_fields(block_id: i64, settings: &SiteSettings) -> Value {
    json!({
        "action": format!("/forms/{block_id}"),
        "started": page_started_token(),
        "locale": localization::current_locale(),
        "turnstile": turnstile::enabled(settings).then(|| turnstile::site_key(settings)),
    })
}

pub fn form_name(block_id: i64) -> String {
    format!("form-{block_id}")
}

pub fn custom_metadata(fields: &[FormField], custom: &BTreeMap<String, Value>) -> Value {
    let mut metadata = serde_json::Map::new();

    for (position, field) in fields.iter().filter(|field| field.kind == "custom").enumerate() {
        let value = custom.get(&field.key).cloned().unwrap_or(Value::Null);
        let value = if field.r#type == "checkbox" {
            Value::Bool(truthy(&value))
        } else {
            match value {
                Value::String(text) if text.trim().is_empty() => Value::Null,
                Value::String(text) => Value::String(text.trim().to_owned()),
                other => other,
            }
        };
        metadata.insert(
            field.key.clone(),
            json!({ "label": field.label, "value": value, "position": position }),
        );
    }

    Value::Object(metadata)
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}
