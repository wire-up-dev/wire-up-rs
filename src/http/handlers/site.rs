use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::prelude::*;

use crate::blocks;
use crate::localization;
use crate::models::behaviours::Content;
use crate::models::{HasPublishing, HasSlugs, HasTranslations, Page, User};
use crate::services::site_settings::SiteSettings;
use crate::services::site_view::{self, CurrentRequest};

async fn current_request(auth: &Auth<User>, request: &Request) -> laravel::Result<CurrentRequest> {
    let path = localization::url(request.path()).await;

    Ok(CurrentRequest {
        url: format!("{}{}", request.origin(), path),
        path,
        full_url: request.full_url(),
        signed_in: auth.check().await?,
    })
}

async fn render(page: Page, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let current = current_request(&auth, &request).await?;
    let site = site_view::build(page.resolved_layout(), &BTreeMap::new(), &current).await?;
    let title = page.translation("title").await?;
    let content = blocks::page_content(&page, "page").await?;

    Ok(view(
        "site.page",
        data! {
            site => site,
            title => title,
            description => page.translation("description").await?,
            content => content,
        },
    )
    .into_response())
}

pub async fn home(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let settings = SiteSettings::current().await?;
    let Some(home) = settings.home_page(true).await? else {
        return Err(laravel::abort(404));
    };
    let Some(page) = Page::query()
        .filter(Page::id.eq(home.id) & Page::published_in_locale(None).await?)
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    render(page, auth, request).await
}

pub async fn page(Params(slug): Params<String>, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let Some(page) = Page::query()
        .filter(Page::for_slug(&slug, None, "") & Page::published_in_locale(None).await?)
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    render(page, auth, request).await
}
