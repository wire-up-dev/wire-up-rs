use serde::Serialize;

use crate::localization;
use crate::models::{HasPublishing, HasSlugs, HasTranslations, Page, Record, RecordType};
use crate::services::site_settings::SiteSettings;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Crumb {
    pub label: String,
    pub url: Option<String>,
}

pub enum Crumbable<'a> {
    Page(&'a Page),
    Record(&'a Record),
}

pub async fn trail(content: Crumbable<'_>, with_home: bool, home_label: &str) -> laravel::Result<Vec<Crumb>> {
    if let Crumbable::Page(page) = content
        && SiteSettings::current().await?.home_page_id().await? == Some(page.id)
    {
        return Ok(Vec::new());
    }

    let mut crumbs = Vec::new();

    if with_home {
        crumbs.push(Crumb {
            label: if home_label.is_empty() {
                localization::t("Home").await
            } else {
                home_label.to_owned()
            },
            url: Some(localization::url("/").await),
        });
    }

    let title = match content {
        Crumbable::Page(page) => page.translation("title").await?,
        Crumbable::Record(record) => {
            crumbs.push(record_type_crumb(record).await?);
            record.translation("title").await?
        }
    };

    crumbs.push(Crumb {
        label: title,
        url: None,
    });

    Ok(crumbs)
}

async fn record_type_crumb(record: &Record) -> laravel::Result<Crumb> {
    let record_type = RecordType::query().find_or_fail(record.record_type_id).await?;
    let landing = Page::query()
        .filter(Page::for_slug(&record_type.slug_prefix, None, "") & Page::published_in_locale(None).await?)
        .first()
        .await?;

    if let Some(landing) = landing {
        let slug = landing.slug().await?;

        return Ok(Crumb {
            label: landing.translation("title").await?,
            url: Some(localization::url(&format!("/{slug}")).await),
        });
    }

    Ok(Crumb {
        label: record_type.display_name().await?,
        url: if record_type.has_index_page {
            Some(localization::url(&format!("/{}", record_type.slug_prefix)).await)
        } else {
            None
        },
    })
}
