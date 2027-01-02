use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    access_tokens, account, admin, admin_account, admin_placeholders, admin_search, analytics, app_integrations, auth,
    backups, block_sources, booking_settings, booking_site, bookings_admin, categories, content_types, cookie_consent,
    dashboard, design, error_reports, export_import, forms, general_settings, help, identity, images, inbox,
    integrations, media, menus, monitoring, orders_admin, pages, passkeys, presence, record_library, records,
    redirects, roles, shop_settings, shop_site, site, social, stripe_integration, translations, ui, updates, users,
    visitor_stats, webhooks,
};
use crate::http::middleware::{
    SECURITY_PATH, cache_public_pages, only_admins, redirect_signed_in, require_readable_settings, require_two_factor,
};

pub fn routes(route: &mut Router) {
    route.get("/robots.txt", site::robots);
    route
        .get("/sitemap.xml", site::sitemap)
        .middleware(Throttle::per_minute(30));
    route
        .get("/{record_type}/feed.xml", site::feed)
        .middleware(Throttle::per_minute(30));
    route.get("/llms.txt", site::llms).middleware(Throttle::per_minute(30));
    route
        .get("/llms-full.txt", site::llms_full)
        .middleware(Throttle::per_minute(30));
    route.get("/", site::home).middleware(cache_public_pages);
    route.get("/ui", ui::show);
    route.get("/draft-preview/{kind}/{id}", site::draft);
    route.post("/forms/{block}", forms::submit);
    route
        .post("/pan/events", visitor_stats::store)
        .middleware(Throttle::per_minute(120));
    route
        .get("/booking/{block}/slots", booking_site::slots)
        .middleware(Throttle::per_minute(60));
    route.post("/booking/{block}", booking_site::book);
    route.get("/booking/manage/{token}", booking_site::manage);
    route
        .get("/booking/manage/{token}/slots", booking_site::manage_slots)
        .middleware(Throttle::per_minute(60));
    route.post("/booking/manage/{token}/move", booking_site::move_booking);
    route.post("/booking/manage/{token}/cancel", booking_site::cancel);
    route.get("/cart", shop_site::show);
    route.post("/cart/add/{record}", shop_site::add);
    route.post("/subscribe/{record}", shop_site::subscribe);
    route.post("/cart/{record}", shop_site::update);
    route.post("/cart/{record}/remove", shop_site::remove);
    route.post("/checkout", shop_site::checkout);
    route.get("/checkout/success", shop_site::success);

    route.middleware(redirect_signed_in).group(|route| {
        route.get("/register", auth::show_register);
        route
            .post("/register", auth::register)
            .middleware(auth::throttle_sign_ups);
        route.get("/login", auth::show_login);
        route.get("/two-factor-challenge", auth::show_two_factor_challenge);
        route.post("/two-factor-challenge", auth::two_factor_challenge);
        route.post("/login", auth::login);
        route.post("/passkeys/sign-in/options", passkeys::sign_in_options);
        route.post("/passkeys/sign-in", passkeys::sign_in);
        route.get("/forgot-password", auth::show_forgot_password);
        route.post("/forgot-password", auth::send_reset_link);
        route.get("/reset-password/{token}", auth::show_reset_password);
        route.post("/reset-password", auth::reset_password);
    });
    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);
        route.get(account::PATH, account::show);
        route.post("/account/details", account::update_details);
        route.post("/account/password", account::update_password).precognitive();
        route
            .post("/account/verification", account::send_verification)
            .middleware(Throttle::per_minute(6).bucket("verification-send"));
        route.post("/account/two-factor", account::enable_two_factor);
        route.post("/account/two-factor/confirm", account::confirm_two_factor);
        route.post("/account/two-factor/cancel", account::cancel_two_factor);
        route.post("/account/two-factor/disable", account::disable_two_factor);
        route.post("/account/two-factor/recovery-codes", account::show_recovery_codes);
        route.post(
            "/account/two-factor/recovery-codes/regenerate",
            account::regenerate_recovery_codes,
        );
        route.post("/account/billing", account::manage_billing);
        route.post("/account/delete", account::destroy);
        route.post("/impersonation/stop", auth::stop_impersonating);
        route.post("/user/passkeys/options", passkeys::registration_options);
        route.post("/user/passkeys", passkeys::store);
        route.delete("/user/passkeys/{passkey}", passkeys::destroy);
        route
            .get("/verify-email/{id}/{hash}", auth::verify_email)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));
    });

    route
        .middleware(only_admins)
        .middleware(require_two_factor)
        .middleware(require_readable_settings)
        .group(|route| {
            route.get("/admin", dashboard::show);
            route.post("/admin/dashboard/dismiss-failed-jobs", dashboard::dismiss_failed_jobs);
            route.get("/admin/search", admin_search::search);
            route.post("/admin/presence", presence::heartbeat);
            route.get("/admin/block-sources", block_sources::index);
            route.get("/admin/block-sources/{type}/{id}", block_sources::show);
            route.get("/admin/blocks/{block}", block_sources::copy);
            route
                .post("/admin/media", media::store)
                .middleware(LimitUploads::megabytes(301));
            route.get("/admin/media", media::index);
            route.get("/admin/media/lookup", media::lookup);
            route.get("/admin/media/pexels", media::pexels_search);
            route.post("/admin/media/pexels", media::pexels_import);
            route.get("/admin/media/download", media::download);
            route.post("/admin/media/usages", media::usages);
            route.post("/admin/media/delete", media::destroy);
            route.put("/admin/media/{media}", media::update);
            route.get("/admin/media/{media}/file", media::file);
            route.get("/admin/img/{options}/{*path}", images::preview);
            route.get("/admin/record-library", record_library::index);
            route.get("/admin/categories", categories::index);
            route.post("/admin/categories", categories::store);
            route.get("/admin/categories/{category}/edit", categories::edit);
            route.put("/admin/categories/{category}", categories::update);
            route.delete("/admin/categories/{category}", categories::destroy);
            route.get("/admin/settings/content-types", content_types::edit);
            route.put("/admin/settings/content-types", content_types::update);
            route.delete("/admin/settings/content-types/{content_type}", content_types::destroy);
            route.get("/admin/settings/translations", translations::edit);
            route.put("/admin/settings/translations", translations::update);
            route.get("/admin/settings/general", general_settings::edit);
            route.put("/admin/settings/general", general_settings::update);
            route.delete("/admin/settings/page-cache", general_settings::clear_page_cache);
            route.get("/admin/settings/identity", identity::edit);
            route.put("/admin/settings/identity", identity::update);
            route.get("/admin/settings/integrations", integrations::edit);
            route.put("/admin/settings/integrations/mail", integrations::update_mail);
            route.post("/admin/settings/integrations/mail/test", integrations::test_mail);
            route.delete("/admin/settings/integrations/mail", integrations::disconnect_mail);
            route.put("/admin/settings/integrations/stripe", stripe_integration::connect);
            route.delete("/admin/settings/integrations/stripe", stripe_integration::disconnect);
            route.put("/admin/settings/integrations/pexels", app_integrations::connect_pexels);
            route.put(
                "/admin/settings/integrations/google-analytics",
                app_integrations::connect_google_analytics,
            );
            route.post(
                "/admin/settings/integrations/google-analytics/test",
                app_integrations::test_google_analytics,
            );
            route.delete(
                "/admin/settings/integrations/google-analytics",
                app_integrations::disconnect_google_analytics,
            );
            route.put(
                "/admin/settings/integrations/google-maps",
                app_integrations::connect_google_maps,
            );
            route.put("/admin/settings/integrations/slack", app_integrations::connect_slack);
            route.post("/admin/settings/integrations/slack/test", app_integrations::test_slack);
            route.put(
                "/admin/settings/integrations/turnstile",
                app_integrations::connect_turnstile,
            );
            route.post(
                "/admin/settings/integrations/turnstile/test",
                app_integrations::test_turnstile,
            );
            route.put(
                "/admin/settings/integrations/newsletter",
                app_integrations::connect_newsletter,
            );
            route.post(
                "/admin/settings/integrations/newsletter/test",
                app_integrations::test_newsletter,
            );
            route.delete(
                "/admin/settings/integrations/pexels",
                app_integrations::disconnect_pexels,
            );
            route.delete(
                "/admin/settings/integrations/google-maps",
                app_integrations::disconnect_google_maps,
            );
            route.delete("/admin/settings/integrations/slack", app_integrations::disconnect_slack);
            route.delete(
                "/admin/settings/integrations/turnstile",
                app_integrations::disconnect_turnstile,
            );
            route.delete(
                "/admin/settings/integrations/newsletter",
                app_integrations::disconnect_newsletter,
            );
            route.put("/admin/settings/custom-code", app_integrations::update_custom_code);
            route.get("/admin/settings/social", social::edit);
            route.put("/admin/settings/social", social::update);
            route.get("/admin/settings/cookie-consent", cookie_consent::edit);
            route.put("/admin/settings/cookie-consent", cookie_consent::update);
            route.get("/admin/settings/design", design::edit);
            route.put("/admin/settings/design", design::update);
            route.post("/admin/settings/design/preview", design::preview);
            route.get("/admin/settings/design/preview/{shown}", design::show_preview);
            route.get("/admin/settings/menus", menus::edit);
            route.put("/admin/settings/menus", menus::update);
            route.get("/admin/bookings", bookings_admin::index);
            route.post("/admin/bookings", bookings_admin::store);
            route.get("/admin/bookings/taken", bookings_admin::taken);
            route.get("/admin/bookings/{booking}", bookings_admin::show);
            route.delete("/admin/bookings/{booking}", bookings_admin::destroy);
            route.post("/admin/bookings/{booking}/cancel", bookings_admin::cancel);
            route.post("/admin/bookings/{booking}/move", bookings_admin::reschedule);
            route.get("/admin/orders", orders_admin::index);
            route.get("/admin/orders/export", orders_admin::export);
            route.post("/admin/orders/bulk", orders_admin::bulk);
            route.get("/admin/orders/{order}", orders_admin::show);
            route.post("/admin/orders/{order}/fulfil", orders_admin::fulfil);
            route.post("/admin/orders/{order}/unfulfil", orders_admin::unfulfil);
            route.post("/admin/orders/{order}/cancel", orders_admin::cancel);
            route.post("/admin/orders/{order}/refund", orders_admin::refund);
            route.get("/admin/settings/shop", shop_settings::edit);
            route.put("/admin/settings/shop", shop_settings::update);
            route.get("/admin/settings/bookings", booking_settings::edit);
            route.put("/admin/settings/bookings", booking_settings::update);
            route.post("/admin/settings/bookings/feed", booking_settings::new_feed_link);
            route.get("/admin/inbox", inbox::index);
            route.get("/admin/inbox/export", inbox::export);
            route.post("/admin/inbox/bulk", inbox::bulk);
            route.get("/admin/inbox/{submission}", inbox::show);
            route.delete("/admin/inbox/{submission}", inbox::destroy);
            route.post("/admin/inbox/{submission}/read", inbox::toggle_read);
            route.post("/admin/inbox/{submission}/replied", inbox::toggle_replied);
            route.post("/admin/inbox/{submission}/newsletter", inbox::retry_newsletter);
            route.get("/admin/settings/updates", updates::show);
            route.post("/admin/settings/updates/check", updates::check);
            route.post("/admin/settings/updates/run", updates::start);
            route.delete("/admin/settings/updates/state", updates::dismiss);
            route.put("/admin/settings/updates/auto", updates::auto_update);
            route.get("/admin/settings/backups", backups::show);
            route.put("/admin/settings/backups", backups::update);
            route.post("/admin/settings/backups/run", backups::start);
            route.delete("/admin/settings/backups/state", backups::dismiss);
            route.put("/admin/settings/backups/offsite", backups::update_offsite);
            route.post("/admin/settings/backups/offsite/test", backups::test_offsite);
            route.post("/admin/settings/backups/offsite/retry", backups::retry_offsite);
            route.delete("/admin/settings/backups/offsite/state", backups::dismiss_offsite);
            route.get(
                "/admin/settings/backups/offsite/{file}/download",
                backups::download_offsite,
            );
            route.get("/admin/settings/backups/{file}/download", backups::download);
            route.delete("/admin/settings/backups/{file}", backups::destroy);
            route.get("/admin/settings/export-import", export_import::show);
            route.get("/admin/settings/export-import/download", export_import::download);
            route.post("/admin/settings/export-import/inspect", export_import::inspect);
            route.post("/admin/settings/export-import/import", export_import::start);
            route.delete(
                "/admin/settings/export-import/inspection",
                export_import::forget_inspection,
            );
            route.delete("/admin/settings/export-import/state", export_import::dismiss);
            route.get("/admin/settings/monitoring", monitoring::show);
            route.put("/admin/settings/monitoring/sentry", monitoring::update);
            route.delete("/admin/settings/monitoring/sentry", monitoring::remove);
            route.post("/admin/settings/monitoring/sentry/test", monitoring::test);
            route.get("/admin/settings/developer", error_reports::edit);
            route.put("/admin/settings/developer", error_reports::update);
            route.delete("/admin/settings/developer/slack", error_reports::remove_slack);
            route.post("/admin/settings/developer/test", error_reports::send_test);
            route.get("/admin/settings/errors", error_reports::index);
            route.post("/admin/settings/errors/bulk", error_reports::bulk);
            route.post("/admin/settings/errors/{error}/resolve", error_reports::resolve);
            route.post("/admin/settings/errors/{error}/reopen", error_reports::reopen);
            route.delete("/admin/settings/errors/{error}", error_reports::destroy);
            route.get("/admin/settings/webhooks", webhooks::index);
            route.post("/admin/settings/webhooks", webhooks::store);
            route.put("/admin/settings/webhooks/{webhook}", webhooks::update);
            route.delete("/admin/settings/webhooks/{webhook}", webhooks::destroy);
            route.post("/admin/settings/webhooks/{webhook}/toggle", webhooks::toggle);
            route.post("/admin/settings/webhooks/{webhook}/secret", webhooks::regenerate_secret);
            route.post("/admin/settings/webhooks/{webhook}/test", webhooks::test);
            route.get("/admin/settings/webhooks/{webhook}/deliveries", webhooks::deliveries);
            route.post(
                "/admin/settings/webhook-deliveries/{delivery}/redeliver",
                webhooks::redeliver,
            );
            route.get("/admin/help", help::show);
            route.get("/admin/analytics", analytics::show);
            route.get("/admin/redirects", redirects::index);
            route.post("/admin/redirects", redirects::store);
            route.post("/admin/redirects/import", redirects::import);
            route.put("/admin/redirects/{redirect}", redirects::update);
            route.delete("/admin/redirects/{redirect}", redirects::destroy);
            route.delete("/admin/redirects/not-found/{path}", redirects::dismiss);
            route.get("/admin/account", admin_account::profile);
            route
                .post("/admin/account", admin_account::update_profile)
                .precognitive();
            route.get("/admin/account/password", admin_account::password);
            route.get(SECURITY_PATH, admin_account::security);
            route.get("/admin/account/appearance", admin_account::show_appearance);
            route.put("/admin/account/appearance", admin_account::update_appearance);
            route.put("/admin/account/shortcuts", admin_account::update_shortcuts);
            route.get("/admin/users", users::index);
            route.post("/admin/users", users::store).precognitive();
            route.get("/admin/users/{user}/edit", users::edit);
            route.put("/admin/users/{user}", users::update).precognitive();
            route.post("/admin/users/{user}/toggle", users::toggle);
            route.post("/admin/users/{user}/invitation", users::send_invitation);
            route.post("/admin/users/{user}/two-factor/disable", users::turn_off_two_factor);
            route.post("/admin/users/{user}/impersonate", admin::impersonate);
            route.get("/admin/settings/activity", admin::activity);
            route.get("/admin/settings/roles", roles::show);
            route.put("/admin/settings/roles", roles::update);
            route.post("/admin/account/tokens", access_tokens::store);
            route.delete("/admin/account/tokens/{token}", access_tokens::destroy);
            route.get("/admin/pages", pages::index);
            route.post("/admin/pages", pages::store);
            route.post("/admin/pages/bulk", pages::bulk);
            route.get("/admin/pages/{page}/edit", pages::edit);
            route.post("/admin/pages/{page}/preview", pages::preview);
            route.get("/admin/pages/{page}/preview/{token}", pages::show_preview);
            route.post("/admin/pages/{page}/duplicate", pages::duplicate);
            route.get("/admin/pages/{page}/revisions", pages::revisions);
            route.put("/admin/pages/{page}", pages::update);
            route.put("/admin/pages/{page}/draft", pages::save_draft);
            route.delete("/admin/pages/{page}/draft", pages::discard_draft);
            route.put("/admin/pages/{page}/autosave", pages::keep_changes);
            route.delete("/admin/pages/{page}/autosave", pages::discard_changes);
            route.delete("/admin/pages/{page}", pages::destroy);
            route.get("/admin/settings", admin_placeholders::settings_home);
            route.get("/admin/records/{record_type}", records::index);
            route.post("/admin/records/{record_type}", records::store);
            route.post("/admin/records/{record_type}/bulk", records::bulk);
            route.get("/admin/records/{record_type}/export", records::export);
            route.get("/admin/records/{record_type}/{record}/edit", records::edit);
            route.get("/admin/records/{record_type}/{record}/revisions", records::revisions);
            route.put("/admin/records/{record_type}/{record}", records::update);
            route.put("/admin/records/{record_type}/{record}/draft", records::save_draft);
            route.delete("/admin/records/{record_type}/{record}/draft", records::discard_draft);
            route.put("/admin/records/{record_type}/{record}/autosave", records::keep_changes);
            route.delete(
                "/admin/records/{record_type}/{record}/autosave",
                records::discard_changes,
            );
            route.post("/admin/records/{record_type}/{record}/preview", records::preview);
            route.get(
                "/admin/records/{record_type}/{record}/preview/{token}",
                records::show_preview,
            );
            route.post("/admin/records/{record_type}/{record}/duplicate", records::duplicate);
            route.delete("/admin/records/{record_type}/{record}", records::destroy);
            route.post("/admin/records/{record_type}/{record}/restore", records::restore);
            route.delete("/admin/records/{record_type}/{record}/deleted", records::purge);
            for placeholder in admin_placeholders::PLACEHOLDERS {
                route.get(placeholder.path, admin_placeholders::show);
            }
        });
    route
        .get("/{record_type}/{slug}", site::record)
        .middleware(cache_public_pages);
    route.get("/{slug}", site::page).middleware(cache_public_pages);

    route.fallback(async || laravel::abort(404));
}
