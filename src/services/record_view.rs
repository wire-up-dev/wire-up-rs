use serde::Serialize;
use serde_json::{Value, json};

use crate::blocks::template::media_url;
use crate::localization;
use crate::models::behaviours::{strip_tags, truthy};
use crate::models::{
    DURATION_FIELD, Field, FieldPlacement, FieldType, HasTranslations, Mediable, PRICE_FIELD, Record, RecordType,
    field_key, field_type, is_numeric, is_translatable,
};
use crate::services::block_html_sanitizer;
use crate::services::bookings;
use crate::services::media_urls::{image_url, media_image_size, media_image_srcset, media_image_url};
use crate::services::record_field_text::{self, EMPTY, text_of};
use crate::services::shop;
use crate::services::site_settings::SiteSettings;
use crate::services::viewer_clock;

const PLACEHOLDER: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR4nGNgYAAAAAMAASsJTYQAAAAASUVORK5CYII=";

#[derive(Clone, Debug, Serialize)]
pub struct RecordCard {
    pub id: i64,
    pub url: Option<String>,
    pub heading: String,
    pub excerpt: String,
    pub image: Option<String>,
    pub srcset: Option<String>,
    pub badges: Vec<String>,
    pub meta: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RecordDetail {
    pub type_key: String,
    pub sr_heading: Option<String>,
    pub top_heading: Option<String>,
    pub description: Option<String>,
    pub has_sidebar: bool,
    pub main: Vec<Value>,
    pub sidebar: Vec<Value>,
    pub buy_box: Option<Value>,
    pub loose_buy_box: bool,
}

pub async fn cards(
    records: &[Record],
    show_image: bool,
    list: bool,
    field_keys: &[String],
) -> laravel::Result<(Vec<RecordCard>, Vec<Field>)> {
    let mut cards = Vec::new();
    let mut display_fields = None;
    let mut types: Vec<RecordType> = Vec::new();

    for record in records {
        let record_type = match types.iter().find(|record_type| record_type.id == record.record_type_id) {
            Some(record_type) => record_type.clone(),
            None => {
                let record_type = RecordType::query().find_or_fail(record.record_type_id).await?;
                types.push(record_type.clone());
                record_type
            }
        };
        let fields = display_fields
            .get_or_insert_with(|| record_type.pick_fields(field_keys))
            .clone();

        cards.push(card(record, &record_type, show_image, list, &fields).await?);
    }

    Ok((cards, display_fields.unwrap_or_default()))
}

pub async fn card(
    record: &Record,
    record_type: &RecordType,
    show_image: bool,
    list: bool,
    fields: &[Field],
) -> laravel::Result<RecordCard> {
    let image = if show_image {
        record.primary_image(record_type).await?
    } else {
        None
    };
    let mut badges = Vec::new();
    let mut meta = Vec::new();

    for field in fields {
        if field_type(field) == Some(FieldType::Boolean) {
            if record
                .field_value(&field_key(field), is_translatable(field))
                .as_ref()
                .is_some_and(truthy)
            {
                badges.push(record_type.field_label(field));
            }
            continue;
        }

        let value = record_field_text::column(record, record_type, field, true).await?;
        if !value.is_empty() && value != EMPTY {
            meta.push(value);
        }
    }

    Ok(RecordCard {
        id: record.id,
        url: if record_type.has_detail_page {
            Some(record.url(record_type).await?)
        } else {
            None
        },
        heading: record.display_heading().await?,
        excerpt: record.display_excerpt(160).await?,
        srcset: image
            .as_ref()
            .map(|item| media_image_srcset(item, if list { &[200, 400] } else { &[400, 600, 900] })),
        image: image
            .as_ref()
            .map(|item| media_image_url(item, if list { 400 } else { 900 })),
        badges,
        meta,
    })
}

pub async fn detail(record: &Record, record_type: &RecordType) -> laravel::Result<RecordDetail> {
    let mut main_fields = Vec::new();
    for field in record_type.fields_placed_in(FieldPlacement::Main) {
        if record.has_field_content(&field).await? {
            main_fields.push(field);
        }
    }
    let mut sidebar_fields = Vec::new();
    for field in record_type.fields_placed_in(FieldPlacement::Sidebar) {
        if record.has_field_content(&field).await? {
            sidebar_fields.push(field);
        }
    }

    let heading_field = record_type.field_by_key("heading");
    let description = record.translation("description").await?;
    let show_description = record_type.field_by_key("overview").is_none() && !description.trim().is_empty();

    if main_fields.is_empty() && heading_field.is_some() && !show_description {
        main_fields = std::mem::take(&mut sidebar_fields);
    }

    let heading = record.display_heading().await?;
    let mut main = Vec::new();
    for field in &main_fields {
        main.extend(field_view(record, record_type, field, false).await?);
    }
    let mut sidebar = Vec::new();
    for field in &sidebar_fields {
        sidebar.extend(field_view(record, record_type, field, true).await?);
    }

    let buy_box = buy_box(record, record_type).await?;
    let price_shown = record_type
        .field_by_key(PRICE_FIELD)
        .is_some_and(|field| record_type.placement_for(&field) != FieldPlacement::Hidden);

    Ok(RecordDetail {
        loose_buy_box: buy_box.is_some() && !price_shown,
        buy_box,
        type_key: record_type.key.clone(),
        sr_heading: heading_field
            .as_ref()
            .filter(|field| record_type.placement_for(field) == FieldPlacement::Hidden)
            .map(|_| heading.clone()),
        top_heading: heading_field.is_none().then(|| heading.clone()),
        description: show_description.then_some(description),
        has_sidebar: !sidebar_fields.is_empty(),
        main,
        sidebar,
    })
}

async fn buy_box(record: &Record, record_type: &RecordType) -> laravel::Result<Option<Value>> {
    if !shop::is_purchasable(record, record_type, &SiteSettings::current().await?).await? {
        return Ok(None);
    }
    let billing = shop::billing(record);

    Ok(Some(json!({
        "id": record.id,
        "subscription": shop::is_subscription(record),
        "billing_note": match billing {
            shop::MONTHLY => localization::t("Billed every month until you cancel.").await,
            shop::YEARLY => localization::t("Billed every year until you cancel.").await,
            _ => String::new(),
        },
        "subscribe_action": localization::url(&format!("/subscribe/{}", record.id)).await,
        "action": localization::url(&format!("/cart/add/{}", record.id)).await,
        "cart_url": localization::url("/cart").await,
        "max": shop::max_quantity(record),
    })))
}

async fn field_view(
    record: &Record,
    record_type: &RecordType,
    field: &Field,
    sidebar: bool,
) -> laravel::Result<Option<Value>> {
    let key = field_key(field);
    let kind = field_type(field).unwrap_or(FieldType::Text);
    let translatable = is_translatable(field);

    if key == "heading" {
        return Ok(Some(
            json!({ "kind": "heading", "key": key, "text": record.display_heading().await? }),
        ));
    }

    if key == PRICE_FIELD {
        return Ok(Some(price_view(record).await?));
    }

    match kind {
        FieldType::RichText | FieldType::Textarea => text_view(record, record_type, field).await,
        FieldType::Photo => {
            let Some(photo) = record
                .field_media(&key, translatable)
                .await?
                .into_iter()
                .find(|item| item.media.r#type == "image")
            else {
                return Ok(None);
            };

            Ok(Some(json!({
                "kind": "photo",
                "key": key,
                "sidebar": sidebar,
                "src": media_image_url(&photo, if sidebar { 900 } else { 1600 }),
                "srcset": media_image_srcset(&photo, if sidebar { &[480, 900] } else { &[480, 800, 1200, 1600] }),
                "size": media_image_size(&photo, if sidebar { 900 } else { 1600 }),
                "sizes": if sidebar { "(min-width: 1024px) 33vw, 100vw" } else { "(min-width: 1024px) 66vw, 100vw" },
                "alt": described(&photo, &record.display_heading().await?),
            })))
        }
        FieldType::MediaGallery => {
            let heading = record.display_heading().await?;
            let items: Vec<Value> = record
                .field_media(&key, translatable)
                .await?
                .iter()
                .map(|item| gallery_item(item, &heading))
                .collect();

            Ok((!items.is_empty()).then(|| json!({ "kind": "gallery", "key": key, "items": items })))
        }
        FieldType::Video | FieldType::Audio | FieldType::Document => {
            let items: Vec<Value> = record
                .field_media(&key, translatable)
                .await?
                .iter()
                .map(|item| {
                    json!({
                        "url": media_url(&item.media.source),
                        "poster": item.media.thumbnail.as_deref().map(|thumbnail| image_url("w=1200", thumbnail)),
                        "mime_type": item.media.mime_type,
                        "label": caption(item).filter(|caption| !caption.is_empty())
                            .or_else(|| item.media.filename.clone().filter(|filename| !filename.is_empty())),
                        "size": item.media.size.filter(|size| *size > 0),
                        "filename": item.media.filename.clone().filter(|filename| !filename.is_empty()),
                    })
                })
                .collect();

            Ok((!items.is_empty())
                .then(|| json!({ "kind": "media", "type": kind.value(), "key": key, "items": items })))
        }
        FieldType::Relationship => {
            let mut items = Vec::new();
            for linked in record.linked_records(field, true).await? {
                let linked_type = RecordType::query().find_or_fail(linked.record_type_id).await?;
                items.push(json!({
                    "title": linked.translation("title").await?,
                    "url": if linked_type.has_detail_page { Some(linked.url(&linked_type).await?) } else { None },
                }));
            }

            Ok((!items.is_empty()).then(
                || json!({ "kind": "links", "key": key, "label": record_type.field_label(field), "items": items }),
            ))
        }
        _ => value_view(record, record_type, field, kind).await,
    }
}

fn caption(item: &Mediable) -> Option<String> {
    item.metadata
        .as_ref()
        .and_then(|metadata| metadata.get("caption"))
        .map(text_of)
}

fn described(item: &Mediable, heading: &str) -> String {
    item.media
        .alt_text
        .clone()
        .filter(|alt| !alt.is_empty())
        .unwrap_or_else(|| heading.to_owned())
}

fn gallery_item(item: &Mediable, heading: &str) -> Value {
    let is_video = item.media.r#type == "video";
    let thumbnail = |width: &str| {
        item.media
            .thumbnail
            .as_deref()
            .map_or_else(|| PLACEHOLDER.to_owned(), |thumbnail| image_url(width, thumbnail))
    };

    json!({
        "type": if is_video { "video" } else { "image" },
        "poster": if is_video { thumbnail("w=900") } else { media_image_url(item, 900) },
        "full": if is_video { media_url(&item.media.source) } else { media_image_url(item, 1600) },
        "thumb": if is_video { thumbnail("w=200") } else { media_image_url(item, 200) },
        "alt": described(item, heading),
        "caption": caption(item).unwrap_or_default(),
    })
}

async fn price_view(record: &Record) -> laravel::Result<Value> {
    let settings = SiteSettings::current().await?;
    let is_sold = record.field_value("sold", false).as_ref().is_some_and(truthy) || record.stock == Some(0);
    let price = record.field_value(PRICE_FIELD, false).unwrap_or(Value::Null);
    let compare = record.field_value("regular_price", false).unwrap_or(Value::Null);
    let price_number = is_numeric(&price).then(|| number(&price));
    let compare_number = is_numeric(&compare).then(|| number(&compare));
    let discount = match (price_number, compare_number) {
        (Some(price), Some(compare)) if compare > price && price > 0.0 => {
            Some(((1.0 - price / compare) * 100.0).round() as i64)
        }
        _ => None,
    };

    Ok(json!({
        "kind": "price",
        "key": PRICE_FIELD,
        "price": if price_number.is_some() { Some(settings.local_money(&price).await?) } else { None },
        "discount": discount,
        "compare": if discount.is_some() { Some(settings.local_money(&compare).await?) } else { None },
        "sold": is_sold,
    }))
}

async fn text_view(record: &Record, record_type: &RecordType, field: &Field) -> laravel::Result<Option<Value>> {
    let key = field_key(field);
    let text = if key == "overview" && is_translatable(field) {
        record.field_text_or(&key, "description").await?.unwrap_or_default()
    } else {
        match record.field_value(&key, is_translatable(field)) {
            Some(Value::String(text)) => text,
            _ => String::new(),
        }
    };
    let rich = field_type(field) == Some(FieldType::RichText);
    let has_text = if rich {
        !strip_tags(&text).is_empty()
    } else {
        !text.trim().is_empty()
    };

    if has_text {
        return Ok(Some(json!({
            "kind": "text",
            "key": key,
            "label": if key == "overview" { String::new() } else { record_type.field_label(field) },
            "rich": rich,
            "text": if rich { block_html_sanitizer::value(&text) } else { text },
        })));
    }

    if key == "overview" {
        let description = record.translation("description").await?;
        if !description.trim().is_empty() {
            return Ok(Some(json!({ "kind": "description", "key": key, "text": description })));
        }
    }

    Ok(None)
}

async fn value_view(
    record: &Record,
    record_type: &RecordType,
    field: &Field,
    kind: FieldType,
) -> laravel::Result<Option<Value>> {
    let key = field_key(field);
    let value = record.field_value(&key, is_translatable(field)).unwrap_or(Value::Null);
    let mut text = match &value {
        Value::String(_) | Value::Number(_) | Value::Bool(_) => text_of(&value),
        _ => String::new(),
    };
    let mut items = Vec::new();
    let mut href = None;
    let mut swatch = None;

    match kind {
        FieldType::Tags | FieldType::MultiSelect => {
            let list: Vec<Value> = match &value {
                Value::Array(list) => list.clone(),
                Value::Object(map) => map.values().cloned().collect(),
                _ => Vec::new(),
            };
            items = list
                .into_iter()
                .filter_map(|item| item.as_str().filter(|item| !item.trim().is_empty()).map(str::to_owned))
                .collect();
        }
        FieldType::Boolean => {
            text = localization::t(if truthy(&value) { "Yes" } else { "No" }).await;
        }
        _ if key == DURATION_FIELD && record_type.bookable && is_numeric(&value) => {
            let minutes = number(&value).trunc().to_string();
            text = localization::t_with(":count min", &[("count", &minutes)]).await;
        }
        FieldType::Money => {
            text = if is_numeric(&value) {
                SiteSettings::current().await?.local_money(&value).await?
            } else {
                String::new()
            };
        }
        FieldType::Date => {
            text = match parse_date(&value) {
                Some(date) => date.long_date(&localization::current_locale()).await,
                None => String::new(),
            };
        }
        FieldType::Datetime => {
            let locale = localization::current_locale();
            let start = parse_date(&value);
            let end_field = if key == "starts_at" {
                record_type.field_by_key("ends_at")
            } else {
                None
            };
            let end = end_field
                .and_then(|end_field| record.field_value("ends_at", is_translatable(&end_field)))
                .as_ref()
                .and_then(parse_date);

            text = match (start, end) {
                (None, _) => String::new(),
                (Some(start), Some(end)) if start.same_day(&end) => {
                    format!(
                        "{} · {} – {}",
                        start.long_date(&locale).await,
                        start.time(&locale),
                        end.time(&locale)
                    )
                }
                (Some(start), Some(end)) => format!(
                    "{} · {} – {} · {}",
                    start.long_date(&locale).await,
                    start.time(&locale),
                    end.long_date(&locale).await,
                    end.time(&locale)
                ),
                (Some(start), None) => format!("{} · {}", start.long_date(&locale).await, start.time(&locale)),
            };
        }
        FieldType::Url if has_http_scheme(&text) => {
            href = Some(text.clone());
            let host = url_host(&text);
            let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
            if !host.is_empty() {
                text = host;
            }
        }
        FieldType::Email if is_email(&text) => {
            href = Some(format!("mailto:{text}"));
        }
        FieldType::Color if is_hex_color(&text) => {
            swatch = Some(text.clone());
        }
        _ => {}
    }

    if text.trim().is_empty() && items.is_empty() {
        return Ok(None);
    }

    Ok(Some(json!({
        "kind": "value",
        "key": key,
        "label": record_type.field_label(field),
        "text": text,
        "items": items,
        "href": href,
        "external": kind == FieldType::Url,
        "swatch": swatch,
    })))
}

fn number(value: &Value) -> f64 {
    match value {
        Value::String(text) => text.trim().parse().unwrap_or_default(),
        _ => value.as_f64().unwrap_or_default(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateTimeParts {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
}

impl DateTimeParts {
    pub fn atom(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:00+00:00",
            self.year, self.month, self.day, self.hour, self.minute
        )
    }

    pub async fn long_date(&self, locale: &str) -> String {
        bookings::long_date(self.year, self.month, self.day, locale).await
    }

    pub fn short_date(&self) -> String {
        viewer_clock::written_day(self.year, self.month, self.day)
    }

    pub fn time(&self, locale: &str) -> String {
        bookings::time_of_day(self.hour, self.minute, locale)
    }

    fn same_day(&self, other: &Self) -> bool {
        (self.year, self.month, self.day) == (other.year, other.month, other.day)
    }
}

pub fn parse_date(value: &Value) -> Option<DateTimeParts> {
    let text = value.as_str()?.trim();
    let digits = |part: &str| -> Option<u32> {
        (!part.is_empty() && part.chars().all(|character| character.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };

    let (date, time) = match text.split_once(['T', ' ']) {
        Some((date, time)) => (date, Some(time)),
        None => (text, None),
    };
    let mut parts = date.split('-');
    let year = i32::try_from(digits(parts.next()?)?).ok()?;
    let month = digits(parts.next()?)?;
    let day = digits(parts.next()?)?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=days_in_month(year, month)).contains(&day) {
        return None;
    }

    let (hour, minute) = match time {
        Some(time) => {
            let mut parts = time.split(':');
            let hour = digits(parts.next()?)?;
            let minute = digits(parts.next()?.get(..2)?)?;
            if hour > 23 || minute > 59 {
                return None;
            }
            (hour, minute)
        }
        None => (0, 0),
    };

    Some(DateTimeParts {
        year,
        month,
        day,
        hour,
        minute,
    })
}

const fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn has_http_scheme(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();

    lower.starts_with("http://") || lower.starts_with("https://")
}

pub fn url_host(url: &str) -> String {
    let after_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);

    if host.starts_with('[') {
        return host.split_once(']').map_or(host, |(ip, _)| ip).to_owned() + "]";
    }

    host.split(':').next().unwrap_or_default().to_owned()
}

pub fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.rsplit_once('@') else {
        return false;
    };
    let allowed_local =
        |character: char| character.is_ascii_alphanumeric() || "!#$%&'*+-/=?^_`{|}~.".contains(character);

    !local.is_empty()
        && local.len() <= 64
        && local.chars().all(allowed_local)
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && domain.contains('.')
        && domain.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-')
        })
}

pub fn is_hex_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| (3..=8).contains(&hex.len()) && hex.chars().all(|character| character.is_ascii_hexdigit()))
}
