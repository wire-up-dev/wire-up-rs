use laravel::str::Str;
use serde_json::Value;

use crate::blocks::markdown::BlockMarkdown;
use crate::blocks::{BlockView, scalar_string};
use crate::models::behaviours::{strip_tags, truthy};
use crate::models::{
    Field, FieldPlacement, FieldType, HasTranslations, Page, Record, RecordType, field_key, field_type, is_translatable,
};
use crate::services::html_markdown::{decode_entities, from_html};
use crate::services::site_settings::SiteSettings;

pub enum Subject<'a> {
    Page(&'a Page),
    Record(&'a Record, &'a RecordType),
}

pub async fn render(subject: Subject<'_>, blocks: &[BlockView], origin: &str) -> laravel::Result<String> {
    let mut sections = match subject {
        Subject::Page(page) => page_header(page).await?,
        Subject::Record(record, record_type) => record_header(record, record_type).await?,
    };

    let renderer = BlockMarkdown {
        origin,
        current: match subject {
            Subject::Record(record, _) => Some(record),
            Subject::Page(_) => None,
        },
    };

    for block in blocks {
        sections.push(renderer.render(block).await?);
    }

    Ok(sections
        .into_iter()
        .filter(|section| !section.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n")
}

async fn page_header(page: &Page) -> laravel::Result<Vec<String>> {
    let title = page.translation("title").await?;
    let title = if title.is_empty() {
        SiteSettings::current().await?.brand_name()
    } else {
        title
    };
    let mut sections = vec![format!("# {title}")];

    let description = page.translation("description").await?;
    if !description.trim().is_empty() {
        sections.push(format!("> {}", description.trim()));
    }

    Ok(sections)
}

fn hidden_by_owner(field: &Field) -> bool {
    field
        .get("placement")
        .and_then(Value::as_str)
        .and_then(FieldPlacement::from_value)
        == Some(FieldPlacement::Hidden)
}

async fn record_header(record: &Record, record_type: &RecordType) -> laravel::Result<Vec<String>> {
    let mut sections = vec![format!("# {}", record.display_heading().await?)];

    let overview_hidden = record_type
        .field_by_key("overview")
        .is_some_and(|field| hidden_by_owner(&field));
    let overview = if overview_hidden {
        String::new()
    } else {
        record
            .field_value("overview", true)
            .map(|overview| from_html(&scalar_string(&overview)))
            .unwrap_or_default()
    };
    let description = record.translation("description").await?;

    if !overview.is_empty() {
        sections.push(overview);
    } else if !description.trim().is_empty() {
        sections.push(description.trim().to_owned());
    }

    let mut lines = Vec::new();
    for field in record_type.field_list() {
        let key = field_key(&field);
        let is_media = field_type(&field).is_some_and(FieldType::is_media);

        if matches!(key.as_str(), "heading" | "overview") || is_media || hidden_by_owner(&field) {
            continue;
        }

        let line = field_line(record, record_type, &field).await?;
        if !line.is_empty() {
            lines.push(line);
        }
    }

    if !lines.is_empty() {
        sections.push(lines.join("\n"));
    }

    Ok(sections)
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(if *flag { "1".to_owned() } else { String::new() }),
        _ => None,
    }
}

async fn field_line(record: &Record, record_type: &RecordType, field: &Field) -> laravel::Result<String> {
    let kind = field_type(field);
    let value = if kind == Some(FieldType::Relationship) {
        let mut titles = Vec::new();
        for linked in record.linked_records(field, true).await? {
            titles.push(Value::from(linked.translation("title").await?));
        }
        Some(Value::Array(titles))
    } else {
        record.field_value(&field_key(field), is_translatable(field))
    };

    let value = match value {
        Some(Value::Array(items)) => Value::from(items.iter().filter_map(scalar).collect::<Vec<_>>().join(", ")),
        Some(Value::Object(_)) | Some(Value::Null) | None => return Ok(String::new()),
        Some(value) => value,
    };

    if value.as_str() == Some("") {
        return Ok(String::new());
    }

    let text = scalar(&value).unwrap_or_default();
    let formatted = match kind {
        Some(FieldType::Boolean) => {
            if truthy(&value) {
                crate::localization::t("Yes").await
            } else {
                crate::localization::t("No").await
            }
        }
        Some(FieldType::Money) => {
            let amount = if crate::models::is_numeric(&value) {
                value.clone()
            } else {
                Value::Null
            };
            SiteSettings::current().await?.format_money(&amount).await?
        }
        Some(FieldType::Date) => text.chars().take(10).collect(),
        Some(FieldType::Datetime) => text.replace('T', " ").chars().take(16).collect(),
        Some(FieldType::RichText) => decode_entities(&strip_tags(&text)).squish(),
        _ => text,
    };

    if formatted.trim().is_empty() {
        return Ok(String::new());
    }

    Ok(format!("- **{}:** {formatted}", record_type.field_label(field)))
}
