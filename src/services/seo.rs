use std::collections::HashMap;

use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::blocks::schema::BlockSchema;
use crate::blocks::{self, BlockOwner, BlockView, SiteRequest};
use crate::localization;
use crate::models::behaviours::{Content, HasMedia, HasSeo};
use crate::models::{HasPublishing, HasSlugs, HasTranslations, Page, Record, RecordType};
use crate::services::breadcrumbs::{self, Crumbable};
use crate::services::content_markdown::{self, Subject};
use crate::services::feeds;
use crate::services::record_schema::RecordSchema;
use crate::services::share_images;
use crate::services::site_settings::SiteSettings;
use crate::services::structured_data;

macro_rules! with_content {
    ($content:expr, $item:ident => $body:expr) => {
        match $content {
            Crumbable::Page($item) => $body,
            Crumbable::Record($item) => $body,
        }
    };
}

pub fn atom(timestamp: Timestamp) -> String {
    timestamp.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}

#[derive(Clone, Debug, Serialize)]
pub struct Alternate {
    pub code: String,
    pub href: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Feed {
    pub title: String,
    pub href: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SeoHead {
    pub robots: &'static str,
    pub canonical: String,
    pub description: String,
    pub og_title: String,
    pub og_locale: String,
    pub og_image: Option<String>,
    pub alternates: Vec<Alternate>,
    pub feed: Option<Feed>,
    pub theme_color: Option<String>,
    pub dark_theme_color: Option<String>,
    pub json_ld: String,
}

pub struct Seo {
    origin: String,
    settings: SiteSettings,
    home_id: Option<i64>,
    active_codes: Vec<String>,
    default_locale: String,
}

impl Seo {
    pub async fn new(origin: &str) -> laravel::Result<Self> {
        let settings = SiteSettings::current().await?;

        Ok(Self {
            origin: origin.trim_end_matches('/').to_owned(),
            home_id: settings.home_page_id().await?,
            settings,
            active_codes: localization::active_locale_codes().await?,
            default_locale: localization::default_locale(),
        })
    }

    pub fn site_name(&self) -> String {
        self.settings.brand_name()
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub async fn home_url(&self) -> String {
        localization::localized_url(&self.home(), &localization::current_locale()).await
    }

    pub async fn feed(&self, record_type: &RecordType) -> laravel::Result<Option<Feed>> {
        let Some(path) = feeds::path(record_type).filter(|_| !self.settings.noindex()) else {
            return Ok(None);
        };

        Ok(Some(Feed {
            title: format!("{} – {}", record_type.display_name().await?, self.site_name()),
            href: self.absolute(localization::url(&path).await),
        }))
    }

    async fn feed_for(&self, content: Option<Crumbable<'_>>) -> laravel::Result<Option<Feed>> {
        let matching = match content {
            Some(Crumbable::Record(record)) => RecordType::id.eq(record.record_type_id),
            Some(Crumbable::Page(page)) => {
                RecordType::slug_prefix.eq(page.slug_in(&localization::current_locale()).await?)
            }
            None => return Ok(None),
        };

        match RecordType::query().filter(matching).first().await? {
            Some(record_type) => self.feed(&record_type).await,
            None => Ok(None),
        }
    }

    fn home(&self) -> String {
        self.origin.clone()
    }

    fn absolute(&self, url: String) -> String {
        format!("{}{url}", self.origin)
    }

    fn is_multilocale(&self) -> bool {
        self.active_codes.len() > 1
    }

    fn is_home(&self, content: Crumbable<'_>) -> bool {
        matches!(content, Crumbable::Page(page) if Some(page.id) == self.home_id)
    }

    pub async fn description(&self, content: Option<Crumbable<'_>>, stored: &str) -> laravel::Result<String> {
        let stored = stored.trim();

        if !stored.is_empty() {
            return Ok(stored.to_owned());
        }

        if let Some(content) = content {
            let excerpt = with_content!(content, item => item.text_excerpt(160, None).await?);

            if !excerpt.is_empty() {
                return Ok(excerpt);
            }
        }

        Ok(self.settings.description())
    }

    pub async fn robots(&self, content: Option<Crumbable<'_>>) -> laravel::Result<&'static str> {
        let hidden = match content {
            Some(content) => with_content!(content, item => {
                item.is_noindex() || item.is_members_only() || !item.is_live_in_locale(None).await?
            }),
            None => false,
        };

        Ok(if self.settings.noindex() || hidden {
            "noindex, nofollow"
        } else {
            "index, follow, max-image-preview:large"
        })
    }

    pub async fn own_image_url(&self, content: Crumbable<'_>) -> laravel::Result<Option<String>> {
        let params = json!({ "w": 1200, "h": 630 }).as_object().cloned().unwrap_or_default();
        let image = with_content!(content, item => item.image("og_image", "desktop", &params).await?);

        if let Some(image) = image {
            return Ok(Some(self.absolute(image.url())));
        }

        Ok(share_images::url(content, &localization::current_locale())
            .await?
            .map(|generated| self.absolute(generated)))
    }

    pub async fn og_image_url(&self, content: Option<Crumbable<'_>>) -> laravel::Result<Option<String>> {
        if let Some(content) = content
            && let Some(image) = self.own_image_url(content).await?
        {
            return Ok(Some(image));
        }

        Ok(self
            .settings
            .default_og_image_url("default")
            .map(|image| self.absolute(image.url())))
    }

    async fn locales_for(&self, content: Crumbable<'_>) -> Vec<String> {
        if !self.is_multilocale() {
            return vec![self.default_locale.clone()];
        }

        let published = with_content!(content, item => item.published_locales());

        self.active_codes
            .iter()
            .filter(|code| published.contains(code))
            .cloned()
            .collect()
    }

    async fn path_in(&self, content: Crumbable<'_>, locale: &str) -> laravel::Result<Option<String>> {
        let (base, slug) = with_content!(content, item => (item.slug_base_path().await?, item.slug_in(locale).await?));

        if slug.is_empty() {
            return Ok(None);
        }

        Ok(Some(if base.is_empty() {
            format!("/{slug}")
        } else {
            format!("/{}/{slug}", base.trim_matches('/'))
        }))
    }

    async fn locale_urls(&self, content: Crumbable<'_>) -> laravel::Result<Vec<(String, String)>> {
        let mut urls = Vec::new();

        for locale in self.locales_for(content).await {
            let url = if self.is_home(content) {
                localization::localized_url(&self.home(), &locale).await
            } else {
                match self.path_in(content, &locale).await? {
                    Some(path) => localization::localized_url(&format!("{}{path}", self.origin), &locale).await,
                    None => continue,
                }
            };

            urls.push((locale, url));
        }

        Ok(urls)
    }

    fn with_default(&self, mut alternates: Vec<(String, String)>) -> Vec<(String, String)> {
        let fallback = alternates
            .iter()
            .find(|(code, _)| *code == self.default_locale)
            .or_else(|| alternates.first())
            .map(|(_, href)| href.clone());

        if let Some(fallback) = fallback {
            alternates.push(("x-default".to_owned(), fallback));
        }

        alternates
    }

    pub async fn hreflang_alternates(&self, content: Option<Crumbable<'_>>) -> laravel::Result<Vec<(String, String)>> {
        match content {
            Some(content) if self.is_multilocale() => Ok(self.with_default(self.locale_urls(content).await?)),
            _ => Ok(Vec::new()),
        }
    }

    pub async fn json_ld(
        &self,
        content: Option<Crumbable<'_>>,
        canonical: &str,
        blocks: &[BlockView],
    ) -> laravel::Result<Value> {
        let home = self.home();
        let name = self.site_name();
        let organization_id = format!("{home}#organization");

        let mut organization = Map::from_iter([
            ("@type".to_owned(), Value::from("Organization")),
            ("@id".to_owned(), organization_id.clone().into()),
            ("name".to_owned(), name.clone().into()),
            ("url".to_owned(), home.clone().into()),
        ]);

        if let Some(logo) = self.settings.logo_url("logo_header", "default", 320) {
            organization.insert("logo".into(), self.absolute(logo.url()).into());
        }

        let social: Vec<Value> = self
            .settings
            .social_links()
            .into_iter()
            .map(|(_, url)| Value::from(url))
            .collect();
        if !social.is_empty() {
            organization.insert("sameAs".into(), social.into());
        }

        let mut graph = vec![
            Value::Object(organization),
            json!({
                "@type": "WebSite",
                "@id": format!("{home}#website"),
                "name": name,
                "url": home,
                "publisher": { "@id": organization_id },
            }),
        ];

        if let Some(content) = content {
            let (title, stored, updated_at) = with_content!(content, item => (
                item.translation("title").await?,
                item.translation("description").await?,
                item.updated_at(),
            ));
            let description = self.description(Some(content), &stored).await?;
            let image = self.og_image_url(Some(content)).await?;

            let mut webpage = Map::from_iter([
                ("@type".to_owned(), Value::from("WebPage")),
                ("@id".to_owned(), format!("{canonical}#webpage").into()),
                ("url".to_owned(), canonical.into()),
                ("name".to_owned(), title.clone().into()),
                ("inLanguage".to_owned(), localization::current_locale().into()),
                ("isPartOf".to_owned(), json!({ "@id": format!("{home}#website") })),
                ("dateModified".to_owned(), atom(updated_at).into()),
            ]);
            if !description.is_empty() {
                webpage.insert("description".into(), description.clone().into());
            }
            if let Some(image) = &image {
                webpage.insert("primaryImageOfPage".into(), image.clone().into());
            }
            graph.push(Value::Object(webpage));

            let crumbs = breadcrumbs::schema_items(content, canonical, &self.origin).await?;
            if !crumbs.is_empty() {
                graph.push(json!({ "@type": "BreadcrumbList", "itemListElement": crumbs }));
            }

            if let Crumbable::Record(record) = content
                && let Some(record_type) = RecordType::query()
                    .filter(RecordType::id.eq(record.record_type_id))
                    .first()
                    .await?
            {
                let schema = RecordSchema {
                    org_id: &organization_id,
                    fallback_image: image.as_deref(),
                    origin: &self.origin,
                };
                graph.extend(schema.nodes(record, &record_type, canonical, &description).await?);
            }

            let page_name = if title.is_empty() { name.clone() } else { title };
            let currency = self.settings.currency().await?;
            let schema = BlockSchema {
                page_name: &page_name,
                org_id: &organization_id,
                fallback_image: image.as_deref(),
                origin: &self.origin,
                currency: &currency,
            };
            for block in blocks {
                graph.extend(schema.nodes(block));
            }

            let custom = with_content!(content, item => item.resolved_layout().structured_data);
            graph.extend(
                structured_data::nodes(&custom)
                    .unwrap_or_default()
                    .into_iter()
                    .map(Value::Object),
            );
        }

        Ok(json!({ "@context": "https://schema.org", "@graph": graph }))
    }

    pub async fn head(
        &self,
        content: Option<Crumbable<'_>>,
        canonical: &str,
        title: &str,
        description: &str,
        blocks: &[BlockView],
    ) -> laravel::Result<SeoHead> {
        let json_ld = serde_json::to_string(&self.json_ld(content, canonical, blocks).await?)?
            .replace('<', "\\u003C")
            .replace('>', "\\u003E");
        let dark_theme_color = self
            .settings
            .dark_theme_colors()
            .into_iter()
            .find(|(slot, _)| slot == "background")
            .map(|(_, color)| color);

        Ok(SeoHead {
            robots: self.robots(content).await?,
            canonical: canonical.to_owned(),
            description: self.description(content, description).await?,
            og_title: if title.is_empty() {
                self.site_name()
            } else {
                title.to_owned()
            },
            og_locale: localization::current_locale().replace('-', "_"),
            og_image: self.og_image_url(content).await?,
            alternates: self
                .hreflang_alternates(content)
                .await?
                .into_iter()
                .map(|(code, href)| Alternate { code, href })
                .collect(),
            feed: self.feed_for(content).await?,
            theme_color: self.settings.color("background"),
            dark_theme_color,
            json_ld,
        })
    }

    async fn published_pages(&self, in_default_locale: bool) -> laravel::Result<Vec<Page>> {
        let condition = if in_default_locale {
            Page::published_in_locale(Some(&self.default_locale)).await?
        } else {
            Page::published()
        };

        Ok(Page::query()
            .filter(condition)
            .order_by(Page::id.asc())
            .get()
            .await?
            .into_iter()
            .filter(|page| !page.is_noindex() && !page.is_members_only())
            .collect())
    }

    async fn published_records(&self, in_default_locale: bool) -> laravel::Result<Vec<(Record, RecordType)>> {
        let condition = if in_default_locale {
            Record::published_in_locale(Some(&self.default_locale)).await?
        } else {
            Record::published()
        };
        let types: HashMap<i64, RecordType> = RecordType::query()
            .get()
            .await?
            .into_iter()
            .map(|record_type| (record_type.id, record_type))
            .collect();

        Ok(Record::query()
            .filter(condition)
            .order_by(Record::id.asc())
            .get()
            .await?
            .into_iter()
            .filter(|record| !record.is_noindex() && !record.is_members_only())
            .filter_map(|record| {
                let record_type = types.get(&record.record_type_id)?;
                record_type.has_detail_page.then(|| (record, record_type.clone()))
            })
            .collect())
    }

    pub async fn primary_url(&self, content: Crumbable<'_>) -> laravel::Result<String> {
        if self.is_home(content) {
            return Ok(self.home());
        }

        Ok(match self.path_in(content, &localization::current_locale()).await? {
            Some(path) => format!("{}{}", self.origin, localization::url(&path).await),
            None => String::new(),
        })
    }

    pub async fn sitemap_xml(&self) -> laravel::Result<String> {
        if self.settings.noindex() {
            return Ok(wrap_urlset(""));
        }

        let mut body = String::new();
        let pages = self.published_pages(false).await?;
        let records = self.published_records(false).await?;
        let contents = pages.iter().map(|page| (Crumbable::Page(page), page.updated_at)).chain(
            records
                .iter()
                .map(|(record, _)| (Crumbable::Record(record), record.updated_at)),
        );

        for (content, updated_at) in contents {
            let alternates = self.locale_urls(content).await?;
            let lastmod = atom(updated_at);
            let links = if self.is_multilocale() {
                self.with_default(alternates.clone())
                    .iter()
                    .map(|(code, href)| {
                        format!(
                            r#"<xhtml:link rel="alternate" hreflang="{}" href="{}"/>"#,
                            xml(code),
                            xml(href)
                        )
                    })
                    .collect::<String>()
            } else {
                String::new()
            };

            for (_, url) in &alternates {
                body.push_str(&format!(
                    "<url><loc>{}</loc><lastmod>{lastmod}</lastmod>{links}</url>",
                    xml(url)
                ));
            }
        }

        Ok(wrap_urlset(&body))
    }

    fn llms_header(&self) -> Vec<String> {
        let mut lines = vec![format!("# {}", self.site_name()), String::new()];
        let tagline = self.settings.description();

        if !tagline.is_empty() {
            lines.push(format!("> {tagline}"));
            lines.push(String::new());
        }

        lines
    }

    pub async fn llms_txt(&self) -> laravel::Result<String> {
        let mut lines = self.llms_header();

        if !self.settings.noindex() {
            lines.push("## Pages".to_owned());
            lines.push(String::new());

            for page in self.published_pages(true).await? {
                let url = self.primary_url(Crumbable::Page(&page)).await?;
                if url.is_empty() {
                    continue;
                }

                let title = page.translation("title").await?;
                let title = if title.is_empty() { self.site_name() } else { title };
                let description = self
                    .description(Some(Crumbable::Page(&page)), &page.translation("description").await?)
                    .await?;
                lines.push(link_line(&title, &url, &description));
            }

            let mut groups: Vec<(String, Vec<String>)> = Vec::new();
            for (record, record_type) in self.published_records(true).await? {
                let url = self.primary_url(Crumbable::Record(&record)).await?;
                let line = if url.is_empty() {
                    None
                } else {
                    let description = self
                        .description(
                            Some(Crumbable::Record(&record)),
                            &record.translation("description").await?,
                        )
                        .await?;
                    Some(link_line(&record.translation("title").await?, &url, &description))
                };

                let position = match groups.iter().position(|(name, _)| *name == record_type.name) {
                    Some(position) => position,
                    None => {
                        groups.push((record_type.name.clone(), Vec::new()));
                        groups.len() - 1
                    }
                };
                groups[position].1.extend(line);
            }

            for (name, records) in groups {
                lines.push(String::new());
                lines.push(format!("## {name}"));
                lines.push(String::new());
                lines.extend(records);
            }
        }

        Ok(lines.join("\n") + "\n")
    }

    pub async fn llms_full_txt(&self) -> laravel::Result<String> {
        let mut lines = self.llms_header();

        if !self.settings.noindex() {
            let visitor = SiteRequest {
                is_guest: true,
                ..SiteRequest::default()
            };
            let pages = self.published_pages(true).await?;
            let records = self.published_records(true).await?;
            let contents = pages
                .iter()
                .map(|page| (Crumbable::Page(page), BlockOwner::Page(page), Subject::Page(page)))
                .chain(records.iter().map(|(record, record_type)| {
                    (
                        Crumbable::Record(record),
                        BlockOwner::Record(record),
                        Subject::Record(record, record_type),
                    )
                }));

            for (content, owner, subject) in contents {
                let url = self.primary_url(content).await?;
                if url.is_empty() {
                    continue;
                }

                let blocks = blocks::page_content(owner, &visitor).await?.blocks;
                let markdown = content_markdown::render(subject, &blocks, &self.origin).await?;
                let (title, text) = markdown.split_once('\n').unwrap_or((&markdown, ""));
                lines.push(title.to_owned());
                lines.push(url);
                lines.push(text.to_owned());
                lines.push("---".to_owned());
                lines.push(String::new());
            }
        }

        Ok(lines.join("\n") + "\n")
    }
}

fn link_line(title: &str, url: &str, description: &str) -> String {
    if description.is_empty() {
        format!("- [{title}]({url})")
    } else {
        format!("- [{title}]({url}): {description}")
    }
}

fn wrap_urlset(body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">{body}</urlset>\n"
    )
}

pub fn xml(value: &str) -> String {
    value
        .replace(
            |character: char| character.is_control() && !matches!(character, '\n' | '\t'),
            "",
        )
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
