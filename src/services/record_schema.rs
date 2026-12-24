use serde_json::{Map, Value, json};

use crate::models::{HasPublishing, HasTranslations, Record, RecordType, is_numeric, is_translatable};
use crate::services::media_urls;
use crate::services::record_view::parse_date;
use crate::services::seo::atom;
use crate::services::site_settings::SiteSettings;

pub struct RecordSchema<'a> {
    pub org_id: &'a str,
    pub fallback_image: Option<&'a str>,
    pub origin: &'a str,
}

impl RecordSchema<'_> {
    pub async fn nodes(
        &self,
        record: &Record,
        record_type: &RecordType,
        url: &str,
        description: &str,
    ) -> laravel::Result<Vec<Value>> {
        let value = |key: &str| {
            record_type
                .field_by_key(key)
                .and_then(|field| record.field_value(key, is_translatable(&field)))
        };
        let text = |key: &str| {
            value(key)
                .and_then(|value| value.as_str().map(str::to_owned))
                .filter(|text| !text.is_empty())
        };
        let date = |key: &str| value(key).as_ref().and_then(parse_date).map(|date| date.atom());
        let title = record.translation("title").await?;
        let organization = json!({ "@id": self.org_id });

        let mut node = match record_type.key.as_str() {
            "product" => {
                let mut node = typed("Product");
                if let Some(sku) = text("sku") {
                    node.insert("sku".into(), sku.into());
                }
                let price = value("current_price")
                    .and_then(|price| php_float(&price))
                    .or_else(|| value("regular_price").and_then(|price| php_float(&price)));
                if let Some(price) = price {
                    let sold = value("sold").is_some_and(|sold| crate::models::behaviours::truthy(&sold));
                    let availability = if record.stock == Some(0) || sold {
                        "https://schema.org/OutOfStock"
                    } else {
                        "https://schema.org/InStock"
                    };
                    node.insert(
                        "offers".into(),
                        json!({
                            "@type": "Offer",
                            "price": price,
                            "priceCurrency": SiteSettings::current().await?.currency().await?,
                            "availability": availability,
                            "url": url,
                        }),
                    );
                }
                node
            }
            "post" => {
                let mut node = typed("Article");
                node.insert("headline".into(), title.clone().into());
                node.insert("mainEntityOfPage".into(), url.into());
                node.insert("dateModified".into(), atom(record.updated_at).into());
                node.insert("author".into(), organization.clone());
                node.insert("publisher".into(), organization);
                if let Some(published) = record.published_at {
                    node.insert("datePublished".into(), atom(published).into());
                }
                node
            }
            "event" => {
                let mut node = typed("Event");
                node.insert("organizer".into(), organization);
                if let Some(start) = date("starts_at") {
                    node.insert("startDate".into(), start.into());
                }
                if let Some(end) = date("ends_at") {
                    node.insert("endDate".into(), end.into());
                }
                if let Some(location) = text("location") {
                    node.insert("location".into(), json!({ "@type": "Place", "name": location }));
                }
                node
            }
            "team-member" => {
                let mut node = typed("Person");
                node.insert("worksFor".into(), organization);
                if let Some(role) = text("role") {
                    node.insert("jobTitle".into(), role.into());
                }
                node
            }
            "project" => {
                let mut node = typed("CreativeWork");
                node.insert("creator".into(), organization);
                if let Some(link) = text("link").filter(|link| link.starts_with("http")) {
                    node.insert("url".into(), link.into());
                }
                node
            }
            "service" => {
                let mut node = typed("Service");
                node.insert("provider".into(), organization);
                node
            }
            "job" => {
                let mut node = typed("JobPosting");
                node.insert("title".into(), title.clone().into());
                node.insert("hiringOrganization".into(), organization);
                if let Some(published) = record.published_at {
                    node.insert("datePosted".into(), atom(published).into());
                }
                if let Some(closes) = record.unpublish_at() {
                    node.insert("validThrough".into(), atom(closes).into());
                }
                if let Some(employment) = text("employment_type") {
                    node.insert("employmentType".into(), employment.into());
                }
                if let Some(location) = text("location") {
                    node.insert("jobLocation".into(), json!({ "@type": "Place", "address": location }));
                }
                node
            }
            _ => return Ok(Vec::new()),
        };

        node.insert("@id".into(), format!("{url}#{}", record_type.key).into());
        node.entry("name").or_insert_with(|| title.into());
        if !description.is_empty() {
            node.entry("description").or_insert_with(|| description.into());
        }

        let images = self.images(record).await?;
        if !images.is_empty() {
            node.insert("image".into(), images.into());
        }

        Ok(vec![Value::Object(node)])
    }

    pub async fn images(&self, record: &Record) -> laravel::Result<Vec<String>> {
        let mut items = record.field_media("photo", false).await?;
        items.extend(record.field_media("gallery", false).await?);

        let mut urls: Vec<String> = items
            .iter()
            .filter(|item| item.media.r#type != "video")
            .map(|item| {
                let crop = item
                    .crop
                    .as_ref()
                    .and_then(|crop| crop.get("default"))
                    .filter(|crop| crop.is_object());
                let dimension = |key: &str| {
                    crop.and_then(|crop| crop.get(key))
                        .and_then(Value::as_i64)
                        .unwrap_or_default()
                };
                let mut options = vec!["w=1600".to_owned()];
                if dimension("crop_w") > 0 && dimension("crop_h") > 0 {
                    options.push(format!(
                        "crop={}-{}-{}-{}",
                        dimension("crop_w"),
                        dimension("crop_h"),
                        dimension("crop_x"),
                        dimension("crop_y")
                    ));
                }
                format!(
                    "{}{}",
                    self.origin,
                    media_urls::image_url(&options.join(","), &item.media.source)
                )
            })
            .collect();

        if urls.is_empty()
            && let Some(fallback) = self.fallback_image
        {
            urls.push(fallback.to_owned());
        }

        Ok(urls)
    }
}

fn typed(kind: &str) -> Map<String, Value> {
    Map::from_iter([("@type".to_owned(), Value::from(kind))])
}

fn php_float(value: &Value) -> Option<String> {
    let number = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) if is_numeric(value) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };

    Some(if number.fract() == 0.0 && number.abs() < 1e15 {
        format!("{number:.0}")
    } else {
        number.to_string()
    })
}
