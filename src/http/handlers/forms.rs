use std::collections::BTreeMap;

use laravel::prelude::*;
use laravel::queue;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{InvalidInput, Validate};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::blocks::BlockType;
use crate::jobs::SubscribeToNewsletter;
use crate::localization;
use crate::models::Submission;
use crate::models::behaviours::truthy;
use crate::services::site_forms::{self, FormField, MAX_ATTEMPTS};
use crate::services::site_settings::SiteSettings;
use crate::services::submissions::{self, NewSubmission};
use crate::services::{linked_blocks, newsletter, turnstile};

pub const SENT: &str = "form_sent";
pub const NOT_SENT: &str = "Sorry, your message could not be sent. Please try again.";
pub const NOT_SIGNED_UP: &str = "Sorry, we couldn’t sign you up. Please try again.";
pub const TOO_MANY: &str = "Too many attempts. Please wait a moment and try again.";
pub const NOT_HUMAN: &str = "Please confirm you’re human and try again.";

#[derive(Debug, Default, Deserialize, Validate)]
#[validate(anyone)]
pub struct FormSubmission {
    name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    subject: Option<String>,
    message: Option<String>,
    #[serde(default)]
    custom: BTreeMap<String, Value>,
    website: Option<String>,
    #[serde(rename = "_started")]
    started: Option<String>,
    #[serde(rename = "_locale")]
    locale: Option<String>,
    #[serde(rename = "cf-turnstile-response")]
    turnstile: Option<String>,
}

fn trimmed(value: Option<&String>) -> String {
    value.map(|value| value.trim().to_owned()).unwrap_or_default()
}

struct Context<'a> {
    request: &'a Request,
    form: String,
}

impl Context<'_> {
    fn back(&self) -> Redirect {
        Redirect::back().with_fragment(&self.form)
    }

    fn invalid(&self, errors: InvalidInput) -> Redirect {
        self.back()
            .with_errors(errors.for_form(self.form.clone()))
            .with_input(self.request)
    }

    async fn refuse(&self, message: &str) -> Redirect {
        let mut errors = InvalidInput::new();
        errors.add("form", localization::t(message).await);

        self.invalid(errors)
    }
}

pub async fn submit(Params(block_id): Params<i64>, request: Request) -> laravel::Result<Redirect> {
    let block = linked_blocks::find(block_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let block_type = BlockType::from_value(&block.r#type);
    if !matches!(block_type, Some(BlockType::ContactForm | BlockType::Newsletter)) {
        return Err(laravel::abort(404));
    }

    let input: FormSubmission = request.validate().await.map_err(laravel::Error::from)?;
    if let Some(locale) = input.locale.as_deref()
        && localization::is_active_locale(locale).await
    {
        localization::use_locale(locale).await;
    }

    let newsletter = block_type == Some(BlockType::Newsletter);
    let context = Context {
        request: &request,
        form: site_forms::form_name(block.id),
    };
    let content = block.content.clone().unwrap_or_else(|| json!({}));

    if !trimmed(input.website.as_ref()).is_empty() || site_forms::filled_too_fast(input.started.as_deref()) {
        return Ok(context.refuse(if newsletter { NOT_SIGNED_UP } else { NOT_SENT }).await);
    }

    let ip = request.ip().to_string();
    let form = if newsletter { "newsletter" } else { "contact-form" };
    let key = format!("{form}:{}", request.ip_network());
    let limit = Limit::per_minute(MAX_ATTEMPTS);
    if rate_limit::check(&key, limit).await?.is_err() {
        return Ok(context.refuse(TOO_MANY).await);
    }
    rate_limit::hit(&key, limit).await?;

    let settings = SiteSettings::current().await?;
    if !turnstile::verify(&settings, input.turnstile.as_deref().unwrap_or_default(), &ip).await {
        return Ok(context.refuse(NOT_HUMAN).await);
    }

    let page_id = block
        .blockable_type
        .is::<crate::models::Page>()
        .then_some(block.blockable_id);
    let base = NewSubmission {
        page_id,
        block_id: Some(block.id),
        ip: Some(ip),
        locale: Some(localization::current_locale()),
        country: request
            .header("cf-ipcountry")
            .map(str::trim)
            .filter(|country| country.len() == 2)
            .map(str::to_uppercase),
        ..NewSubmission::default()
    };

    let result = if newsletter {
        subscribe(&context, &input, &content, &settings, base).await?
    } else {
        contact(&context, &input, &content, &settings, base).await?
    };

    Ok(result.unwrap_or_else(|| context.back().with(SENT, context.form.clone())))
}

async fn subscribe(
    context: &Context<'_>,
    input: &FormSubmission,
    content: &Value,
    settings: &SiteSettings,
    base: NewSubmission,
) -> laravel::Result<Option<Redirect>> {
    let name = trimmed(input.name.as_ref());
    let email = trimmed(input.email.as_ref());
    let first_name = localization::t("First name").await;
    let email_label = localization::t("Email").await;
    let mut errors = InvalidInput::new();

    if name.chars().count() > 100 {
        errors.add("name", too_long(&first_name, 100).await);
    }
    if email.is_empty() {
        errors.add("email", required(&email_label).await);
    } else if !site_forms::is_email(&email) {
        errors.add("email", not_email(&email_label).await);
    } else if email.chars().count() > 255 {
        errors.add("email", too_long(&email_label, 255).await);
    }
    if !errors.is_empty() {
        return Ok(Some(context.invalid(errors)));
    }

    let provider = newsletter::provider(settings);
    let asks_name = content.get("askName") == Some(&Value::Bool(true));
    let submission = submissions::create(
        NewSubmission {
            r#type: Submission::NEWSLETTER,
            form_name: Some("Newsletter sign-up".to_owned()),
            name: (asks_name && !name.is_empty()).then_some(name),
            email: Some(email),
            metadata: provider.map(|provider| {
                json!({ "newsletter": {
                    "provider": provider,
                    "status": "pending",
                    "error": null,
                    "at": laravel::now().strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
                } })
            }),
            ..base
        },
        &[],
    )
    .await?;

    if provider.is_some() {
        queue::dispatch(SubscribeToNewsletter {
            submission_id: submission.id,
        })
        .await?;
    }

    Ok(None)
}

async fn contact(
    context: &Context<'_>,
    input: &FormSubmission,
    content: &Value,
    settings: &SiteSettings,
    base: NewSubmission,
) -> laravel::Result<Option<Redirect>> {
    let fields = site_forms::ordered_fields(content).await;
    let errors = validate_contact(&fields, input).await;
    if !errors.is_empty() {
        return Ok(Some(context.invalid(errors)));
    }

    let present = |key: &str| fields.iter().any(|field| field.kind == "builtin" && field.key == key);
    let value = |key: &str, raw: Option<&String>| {
        let value = trimmed(raw);
        (present(key) && !value.is_empty()).then_some(value)
    };
    let form_name = content
        .get("formName")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .map(str::to_owned);

    submissions::create(
        NewSubmission {
            r#type: Submission::CONTACT,
            form_name,
            name: value("name", input.name.as_ref()),
            email: value("email", input.email.as_ref()),
            phone: value("phone", input.phone.as_ref()),
            subject: value("subject", input.subject.as_ref()),
            message: value("message", input.message.as_ref()),
            metadata: Some(site_forms::custom_metadata(&fields, &input.custom)),
            ..base
        },
        &site_forms::recipients(content, settings),
    )
    .await?;

    Ok(None)
}

async fn validate_contact(fields: &[FormField], input: &FormSubmission) -> InvalidInput {
    let mut errors = InvalidInput::new();

    for field in fields {
        let raw = if field.kind == "builtin" {
            match field.key.as_str() {
                "name" => input.name.clone(),
                "email" => input.email.clone(),
                "phone" => input.phone.clone(),
                "subject" => input.subject.clone(),
                _ => input.message.clone(),
            }
            .map(Value::String)
        } else {
            input.custom.get(&field.key).cloned()
        };

        if let Some(message) = field_error(field, raw.as_ref()).await {
            errors.add(field.error_key.clone(), message);
        }
    }

    errors
}

async fn field_error(field: &FormField, raw: Option<&Value>) -> Option<String> {
    let attribute = field.aria.as_str();

    if field.r#type == "checkbox" {
        if field.required && !raw.is_some_and(truthy) {
            return Some(
                localization::t_with("The :attribute field must be accepted.", &[("attribute", attribute)]).await,
            );
        }
        return None;
    }

    let value = match raw {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    };

    if value.is_empty() {
        return if field.required {
            Some(required(attribute).await)
        } else {
            None
        };
    }

    let max = match field.r#type.as_str() {
        "textarea" => Some(5000),
        "text" | "tel" => Some(255),
        "email" if field.kind == "builtin" => Some(255),
        _ => None,
    };

    match field.r#type.as_str() {
        "email" if !site_forms::is_email(&value) => return Some(not_email(attribute).await),
        "number" if value.parse::<f64>().is_err() => {
            return Some(
                localization::t_with("The :attribute field must be a number.", &[("attribute", attribute)]).await,
            );
        }
        "select" if !field.options.contains(&value) => {
            return Some(
                localization::t_with("The selected :attribute is invalid.", &[("attribute", attribute)]).await,
            );
        }
        _ => {}
    }

    match max {
        Some(max) if value.chars().count() > max => Some(too_long(attribute, max).await),
        _ => None,
    }
}

async fn required(attribute: &str) -> String {
    localization::t_with("The :attribute field is required.", &[("attribute", attribute)]).await
}

async fn not_email(attribute: &str) -> String {
    localization::t_with(
        "The :attribute field must be a valid email address.",
        &[("attribute", attribute)],
    )
    .await
}

async fn too_long(attribute: &str, max: usize) -> String {
    localization::t_with(
        "The :attribute field must not be greater than :max characters.",
        &[("attribute", attribute), ("max", &max.to_string())],
    )
    .await
}
