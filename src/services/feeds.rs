use laravel::time::Timestamp;

use crate::localization;
use crate::models::behaviours::{Content, HasSeo};
use crate::models::{HasCategories, HasPublishing, HasTranslations, Record, RecordType};
use crate::services::breadcrumbs::Crumbable;
use crate::services::categories;
use crate::services::record_schema::RecordSchema;
use crate::services::seo::{Seo, xml};

pub const ITEMS: u64 = 20;
const SUMMARY_LENGTH: usize = 300;

pub fn path(record_type: &RecordType) -> Option<String> {
    let prefix = record_type.slug_prefix.trim_matches('/');

    (record_type.has_detail_page && !record_type.admin_only && !prefix.is_empty())
        .then(|| format!("/{prefix}/feed.xml"))
}

fn mail_date(at: Timestamp) -> String {
    at.strftime("%a, %d %b %Y %H:%M:%S +0000").to_string()
}

async fn records(record_type: &RecordType) -> laravel::Result<Vec<Record>> {
    let hidden = || Record::metadata_column().path("noindex");
    let query = Record::query()
        .filter(Record::record_type_id.eq(record_type.id) & Record::published_in_locale(None).await?)
        .filter(hidden().is_null() | hidden().eq(false));

    Record::visible_to_visitor(query, true)
        .order_by(Record::published_at.desc())
        .order_by(Record::id.desc())
        .limit(ITEMS)
        .get()
        .await
}

pub async fn render(seo: &Seo, record_type: &RecordType) -> laravel::Result<Option<String>> {
    let Some(feed) = seo.feed(record_type).await? else {
        return Ok(None);
    };
    let locale = localization::current_locale();
    let mut description = seo.description(None, "").await?;
    if description.is_empty() {
        description.clone_from(&feed.title);
    }
    let mut items = String::new();

    for record in records(record_type).await? {
        items.push_str(&item(seo, &record).await?);
    }

    Ok(Some(format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            "\n",
            r#"<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom" xmlns:media="http://search.yahoo.com/mrss/">"#,
            "<channel><title>{title}</title><link>{link}</link><description>{description}</description>",
            r#"<language>{locale}</language><atom:link href="{href}" rel="self" type="application/rss+xml"/>"#,
            "{items}</channel></rss>\n",
        ),
        title = xml(&feed.title),
        link = xml(&seo.home_url().await),
        description = xml(&description),
        locale = xml(&locale),
        href = xml(&feed.href),
        items = items,
    )))
}

async fn item(seo: &Seo, record: &Record) -> laravel::Result<String> {
    let content = Crumbable::Record(record);
    let link = seo.primary_url(content).await?;
    let mut summary = record.translation("description").await?.trim().to_owned();
    if summary.is_empty() {
        summary = record.text_excerpt(SUMMARY_LENGTH, None).await?;
    }
    let own_image = seo.own_image_url(content).await?;
    let images = RecordSchema {
        org_id: "",
        fallback_image: own_image.as_deref(),
        origin: seo.origin(),
    }
    .images(record)
    .await?;

    let mut body = format!(
        r#"<item><title>{}</title><link>{}</link><guid isPermaLink="false">{}#record-{}</guid>"#,
        xml(&record.translation("title").await?),
        xml(&link),
        xml(seo.origin()),
        record.id,
    );
    if let Some(published) = record.published_at {
        body.push_str(&format!("<pubDate>{}</pubDate>", mail_date(published)));
    }
    for id in record.category_ids().await? {
        body.push_str(&format!("<category>{}</category>", xml(&categories::name(id).await?)));
    }
    if !summary.is_empty() {
        body.push_str(&format!("<description>{}</description>", xml(&summary)));
    }
    if let Some(image) = images.first() {
        body.push_str(&format!(r#"<media:content url="{}" medium="image"/>"#, xml(image)));
    }
    body.push_str("</item>");

    Ok(body)
}
