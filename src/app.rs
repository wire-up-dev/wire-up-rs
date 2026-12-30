use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::services::Proxies;
use crate::http::middleware::{
    HandleInertiaRequests, block_bots, log_out_inactive_users, remember_activity_context, remember_error_address,
    serve_public_files, serve_redirects, set_locale, share_locale, themed_errors, trace_requests, track_user_access,
};
use crate::localization;
use crate::models::User;
use crate::routes;
use crate::services::viewer_clock;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, _| crate::services::mailer::configure(&mut config.mail))
        .with_services(|app| {
            crate::services::mailer::register(app.mail());

            let arguments = std::env::args().collect::<Vec<_>>();
            let watches = !matches!(
                app.config().app.env,
                laravel::config::app::Environment::Testing | laravel::config::app::Environment::Local
            );
            if watches && crate::services::updater::restarts_on_update(&arguments) {
                crate::services::updater::watch_binary();
            }
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .routes(routes::mcp::routes)
                .routes(routes::images::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_views(|views, config| {
            let app_name = config.app.name.clone();
            views.minijinja(move |environment| {
                environment.add_global("app_name", app_name.clone());
                environment.add_function("t", localization::template_t);
                environment.add_function("local_url", |path: String| localization::template_local_url(&path));
                environment.add_function("error_text", localization::template_error_text);
                environment.add_function("icon", crate::icons::template_icon);
                crate::blocks::template::register(environment);
            });
        })
        .with_errors(|errors, _| crate::services::error_reports::install(errors))
        .with_middleware(|middleware, config| {
            let proxies = config.section::<Proxies>().addresses();
            if let Err(error) = middleware.try_trust_proxies(&proxies) {
                tracing::warn!("TRUSTED_PROXIES is not a list of addresses or networks: {error}");
                middleware.trust_proxies(["127.0.0.1", "::1"]);
            }
            middleware.append(serve_public_files);
            middleware.append(remember_error_address);
            middleware.append(serve_redirects);
            middleware.append(block_bots);
            middleware.append(set_locale);
            middleware.replace(EncryptCookies::except([viewer_clock::COOKIE_NAME]));
            middleware.web(|web| {
                web.append(trace_requests)
                    .append(remember_activity_context)
                    .append(log_out_inactive_users)
                    .append(track_user_access)
                    .append(share_locale)
                    .append(themed_errors)
                    .append(inertia::middleware(HandleInertiaRequests));
            });
        })
}
