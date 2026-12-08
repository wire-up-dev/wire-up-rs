use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, example_middleware, serve_redirects, set_locale, share_locale};
use crate::localization;
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_views(|views, _| {
            views.minijinja(|environment| {
                environment.add_function("t", localization::template_t);
                environment.add_function("icon", crate::icons::template_icon);
                crate::blocks::template::register(environment);
            });
        })
        .with_middleware(|middleware, _| {
            middleware.append(serve_redirects);
            middleware.append(set_locale);
            middleware.web(|web| {
                web.append(share_locale)
                    .append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
