Totals: covered 194, missing-test 82, missing-feature 9, n/a 39, unsure 1

### Feature/AccountTest.php (18 cases) — Rust: tests/account.rs, tests/site_layout.rs, tests/auth.rs
- Covered: 12
- "keeps verification when the email is unchanged" — missing-test: src/http/handlers/account.rs update_details only clears email_verified_at when email_changed; no test keeps it.
- "resends the verification email when unverified" — missing-test: account::send_verification (POST /account/verification) exists; no test.
- "does not resend when already verified" — missing-test: send_verification returns early when verified; no test.
- "renders a logout menu item as a csrf-protected post form" — missing-test: components.html logout_form emits csrf_field(); site_layout.rs account_items_follow_the_visitor_and_registration asserts action="/logout" only, not the token or the navlist variant.
- "renders ordinary menu items as plain links, never as forms" — missing-test: no Rust test asserts plain menu items render without a form.
- "lists the member's upcoming bookings with a link to change them" — missing-test: account::upcoming_bookings filters confirmed future bookings with manage URL; no test hits /account with bookings.

### Feature/ActivityAbilityBackfillTest.php (3 cases) — Rust: none
- Covered: 0
- "lets existing administrators see the activity log" — n/a: migration backfill for old PHP installs.
- "leaves an administrator role that can already see the log" — n/a: migration backfill.
- "does nothing on a site without an administrator role" — n/a: migration backfill.

### Feature/ActivityLogTest.php (19 cases) — Rust: tests/activity_log.rs, pages_admin.rs, records_admin.rs, users.rs, roles_admin.rs, inbox.rs, categories_admin.rs
- Covered: 8
- "never lets a failed log write stop the change it records" — missing-test: src/services/activity_log.rs Entry::record swallows save errors via tracing::error; no test.
- "tells the system, the assistant and outside agents apart from people" — n/a: system source is asserted in activity_log.rs sign_ins_failures_lockouts_and_sign_outs_are_recorded; agent/assistant sources are Phase 6 (on hold).
- "keeps a readable name for each kind of item" — missing-test: Rust passes subject labels explicitly at each call site; only user/submission labels are asserted, not page/record/file/role/type/category/order/redirect labels.
- "falls back to the id for any other kind of item" — n/a: Rust has no morph-map based label resolver; labels are always passed explicitly.
- "names what a save did to a page: published, scheduled, unpublished or just edited" — missing-test: src/services/content_actions.rs maps Change::Scheduled to page.scheduled and skips no-op saves; no test asserts page.scheduled or no entry for an unchanged save.
- "logs publishing a record" — missing-test: content_actions.rs emits record.published; no test asserts it.
- "logs changes to content types and categories, but not saves that change nothing" — missing-test: categories covered in categories_admin.rs, but record_type.updated/deleted and the no-op skip (record_types.rs) are not asserted.
- "logs uploading, hiding, sharing and deleting files" — missing-test: media_store::set_privacy emits media.made_private/public; no test asserts those events.
- "logs which settings changed, never their values" — missing-test: settings::update records {"keys": changed} only when something changed; site_settings_admin.rs only checks the event exists, not the keys property, absence of values, or no-op skip.
- "logs redirects saved, imported and deleted" — missing-test: handlers/redirects.rs records redirect.imported with counts; no test asserts the event or its added/updated properties.
- "logs a queued backup that fails for whoever asked for it" — missing-test: src/jobs/run_backup.rs failed() records system.backup_failed by user_id with reason; backups.rs only asserts the scheduled command path.

### Feature/AdminOnlyContentTypesTest.php (9 cases) — Rust: tests/content_types_admin.rs, editor_media.rs, records_admin.rs, records.rs
- Covered: 3
- "makes the documents already attached to a type private when it becomes admin-only" — missing-test: src/services/record_types.rs update() handles becomes_admin_only by privatising documents; no test flips an existing type to admin-only.
- "saves the admin-only switch and drops selling for admin-only types" — missing-test: record_types.rs Attributes::settled clears sellable; content_types_admin.rs editors_save_content_types_with_friendly_errors asserts admin_only/breadcrumbs/has_detail_page but not that sellable is dropped.
- "hides the filter menu when an admin-only type has nothing to filter by" — n/a: Livewire markup; the Vue page decides from the filterable-fields prop.
- "edits an admin-only record without publishing, SEO or page options" — n/a: Livewire markup; Rust passes record_type.admin_only to Records/Edit and drops og_image server-side (editor_media.rs admin_only_types_keep_attached_documents_private).
- "never lists admin-only records in collections or linked records" — missing-test: collections covered by records.rs collection_blocks_list_records_by_source, but src/models/record_fields.rs linked_records(published_only) excluding admin-only types is not tested.
- "creates and updates admin-only types over MCP" — n/a: Phase 6 (MCP) on hold.

### Feature/BackupsTest.php (35 cases) — Rust: tests/backups.rs, tests/offsite_backups.rs
- Covered: 13
- "leaves the uploaded files out when that is switched off or they are not on a local disk" — missing-test: backups.rs write_archive honours include_files and local_disk(); no test inspects an archive without files.
- "backs up private documents and restores them to the private disk" — missing-test: write_archive/restore_files handle private-files/ on the private media disk; no test.
- "leaves private documents out when the private disk is not local" — missing-test: local_disk() check exists; untested.
- "refuses to start when the disk has no room for another backup" — missing-test: backups::ensure_room (1.2x rule) untested.
- "leaves no half-made archive behind when the database cannot be dumped" — missing-test: backups::create removes the archive on failure; untested (MySQL variant n/a, Rust has SQLite/PostgreSQL only).
- "stops with what the dump tool says when the dump fails" — missing-test: dump_postgres returns pg_dump's stderr; untested.
- "fails clearly when the archive cannot be created" — missing-test: tests/backups.rs failing_app breaks the folder, not archive creation, and no message is asserted.
- "deletes a half-written dump when the dump tool fails, but never a file that was already there" — missing-feature: src/services/backups.rs dump_postgres removes the target on failure unconditionally, with no check that the file pre-existed. PHP: app/Services/DatabaseDumper.php.
- "reports a sqlite backup that cannot be opened" — missing-test: load_sqlite error path untested.
- "reports what the database tool says when loading fails" — missing-test: load_postgres returns psql stderr; untested (MySQL n/a).
- "makes a manual backup from the command line" — missing-test: console/create_backup.rs logs system.backup_created and prints "Backed up to"; only --scheduled runs are tested.
- "tells the owner by email and Slack when an automatic backup fails" — missing-test: email asserted in a_failed_scheduled_backup_is_logged_and_reported; the Slack post in backups::notify_failure is not.
- "sends no alert for a failed manual backup or when nobody can be told" — missing-test: create_backup only notifies when scheduled and notify_failure skips empty recipients; untested.
- "reports an alert that cannot be delivered instead of failing again" — missing-test: notify_failure logs a Slack failure with tracing::warn; untested.
- "schedules the automatic backup during the three o'clock hour, at a minute of its own for each site" — missing-test: console/mod.rs schedules wireup:backup:create --scheduled at 03:MM with a lock; schedule.rs tests only the stagger minute and failed-job prune.
- "asks before replacing anything" — missing-test: restore_backup.rs confirm prompt; only restore-database's prompt is tested.
- "clears a mysql or postgres database before loading the backup, and stays in maintenance mode when loading and putting back both fail" — n/a: ROADMAP backups note: MySQL is gone and restores run in one transaction with no maintenance mode.
- "puts the database back as it was and brings the site up when loading the backup fails" — missing-test: restore_backup.rs reloads the safety dump on load failure; untested.
- "changes nothing when the current database cannot be saved first" — missing-test: restore_backup.rs aborts when dump_database(safety) fails; untested.
- "leaves the site alone when the database in the backup is empty or cannot be unpacked" — missing-test: backups::extract_database errors ("is empty or cannot be read", "damaged"); untested.
- "copies a scheduled backup off-site and says where it went" — missing-test: create_backup prints "Copied off-site to …"; offsite_backups.rs covers the admin path and the failed scheduled copy only.
- "sends no alert when the off-site copy of a manual command-line backup fails" — missing-test: create_backup only notifies when scheduled; untested.

### Feature/BlockHtmlSanitizerTest.php (11 cases) — Rust: tests/behaviours.rs
- Covered: 6
- "leaves content that carries no dangerous markup byte-identical" — missing-test: behaviours.rs block_html_is_cleaned_without_touching_safe_markup checks plain text and one paragraph only; unquoted attributes, self-closed br, uppercase tags, ordinary links, inline images and harmless svg animate are not asserted.
- "removes markup that can execute" — missing-test: Rust asserts script, on* handlers, x-data/wire:, JavaScript: href and svg animate href; iframe/object/embed/form/meta/base/noscript/template, entity-encoded and tab-split schemes, glued handlers and escaping wrappers are not asserted (src/services/block_html_sanitizer.rs).
- "is idempotent, so repeated saves do not keep rewriting content" — missing-test: no idempotence assertion.
- "still sanitizes the heading and intro of a code block, which render raw" — missing-test: for_block only keeps "code" verbatim; no test checks other code-block fields are cleaned.
- "treats a link padded with a non-breaking space as a script link" — missing-test: is_dangerous_url trims NBSP/BOM; untested.

### Feature/BookingAbilitiesBackfillTest.php (3 cases) — Rust: none
- Covered: 0
- "lets existing administrators view and manage bookings" — n/a: migration backfill for old PHP installs.
- "leaves an administrator role whose booking access was already chosen" — n/a: migration backfill.
- "does nothing on a site without an administrator role" — n/a: migration backfill.

### Feature/BookingConcurrencyTest.php (3 cases) — Rust: tests/bookings.rs
- Covered: 3

### Feature/BookingFeedTest.php (2 cases) — Rust: tests/admin_bookings.rs
- Covered: 2

### Feature/BookingManagePageTest.php (8 cases) — Rust: tests/booking_site.rs, booking_payments.rs, bookings.rs, admin_bookings.rs
- Covered: 8

### Feature/BookingMessagesTest.php (3 cases) — Rust: tests/bookings.rs, tests/admin_bookings.rs
- Covered: 3

### Feature/BookingPaymentTest.php (8 cases) — Rust: tests/booking_payments.rs
- Covered: 8

### Feature/BookingRemindersTest.php (6 cases) — Rust: tests/bookings.rs
- Covered: 6

### Feature/BookingServiceTest.php (10 cases) — Rust: tests/bookings.rs
- Covered: 9
- "shows a service length in minutes in the admin list and on its page" — missing-test: src/services/record_field_text.rs renders ":count min" for bookable durations; no test asserts "45 min" in the admin list or on the record page.

### Feature/BreadcrumbTest.php (14 cases) — Rust: tests/seo.rs, tests/records.rs
- Covered: 5
- "links the record type landing page in the middle of a record trail" — missing-test: src/services/breadcrumbs.rs record_type_crumb links a published landing page; no record trail is tested.
- "falls back to the record type name when no landing page exists" — missing-test: record_type_crumb falls back to display_name; untested.
- "links the automatic listing when the content type has one and no landing page exists" — missing-test: has_index_page link in record_type_crumb; untested.
- "skips a landing page that is not published in the current language" — missing-test: landing lookup filters published_in_locale; untested.
- "gives an unlinked middle crumb no address in the structured data" — missing-test: breadcrumbs::schema_items omits item for url-less crumbs; only a page trail is asserted in seo.rs.
- "renders nothing for a breadcrumb block on the home page" — missing-test: trail() returns empty for the home page; no block-on-home test.
- "shows breadcrumbs on a record page when the content type opts in" — missing-test: handlers/site.rs builds the record trail when record_type.breadcrumbs; no test asserts it on a record page.
- "hides breadcrumbs on a record page when the content type opts out" — missing-test: same code path, untested.
- "carries the visible trail into the breadcrumb structured data" — missing-test: record-page BreadcrumbList with three positions is not asserted.

### Feature/CartTest.php (27 cases) — Rust: tests/shop.rs
- Covered: 20
- "adds an item and merges repeat additions" — missing-test: src/services/shop.rs add() sums with the stored quantity; shop.rs tests add once only and never assert the subtotal of merged adds.
- "ignores changes to items that are not in the cart" — missing-test: shop::update returns early when the record is not in the cart; untested.
- "drops an item that stopped being for sale when its quantity changes" — missing-test: shop::update removes a line that no longer accepts; untested.
- "lists an item without a detail page as plain text" — missing-test: handlers/shop_site.rs show() sets url only when has_detail_page; untested.
- "lists the cart wording among the editable interface strings" — missing-test: ui_strings maps a "Cart" group to site/cart; localization.rs tests the scanner on fixtures only.
- "leaves someone else's order alone when its reference is in the cart address" — missing-test: orders::release_unpaid only acts on the session's LAST_ORDER_KEY, ignoring ?cancelled; no test proves a foreign reference is left alone.
- "still shows the cart when stripe cannot be reached to cancel" — missing-test: release_unpaid reports Stripe errors and continues; untested.

### Feature/CheckoutSuccessTest.php (5 cases) — Rust: tests/shop.rs
- Covered: 4
- "thanks a visitor who arrives without a checkout" — missing-test: /checkout/success without session_id is not tested (no "Your order has been received." or no-Stripe-call assertion for that case).

### Feature/CheckoutTest.php (9 cases) — Rust: tests/shop.rs
- Covered: 9

### Feature/ContentTypeAbilitiesBackfillTest.php (2 cases) — Rust: none
- Covered: 0
- "grants preset roles access to content types created before the fix" — n/a: migration backfill for old PHP installs.
- "keeps the abilities an owner already chose for a content type" — n/a: migration backfill.

### Feature/DefaultTranslationsTest.php (6 cases) — Rust: tests/categories_admin.rs, tests/localization.rs
- Covered: 2
- "resolves the framework line groups rather than returning raw keys" — n/a: Laravel lang-file loader; Rust validation messages are literal strings, asserted as sentences throughout (e.g. categories_admin.rs, booking_site.rs).
- "keeps the framework lang directory in the loader paths" — n/a: PHP translation loader internals.
- "shows a real sentence when a console prompt rule fails" — n/a: Laravel Validator in prompts; Rust console checks use literal messages (console/create_admin.rs email_problem, tested in tests/install.rs).
- "shows a real sentence when an mcp tool argument fails validation" — n/a: Phase 6 (MCP) on hold.

### Feature/DeveloperRoleMigrationTest.php (3 cases) — Rust: none
- Covered: 0
- "adds the developer role to an existing site and makes the first owner its developer" — n/a: migration backfill for old PHP installs.
- "leaves everyone alone when a developer already exists" — n/a: migration backfill.
- "only adds the role on a site without owners" — n/a: migration backfill.

### Feature/DeveloperRoleTest.php (6 cases) — Rust: tests/roles.rs, tests/users.rs, tests/roles_admin.rs
- Covered: 5
- "never offers the developer role in the admin, but lets a developer keep it when saving" — missing-test: roles.rs asserts owners cannot assign the developer role and users.rs hides it from the edit roles; no test that a developer saving their own account keeps role_id, or that submitting the developer role id for someone else is refused.

### Feature/EmailVerificationControllerTest.php (4 cases) — Rust: tests/auth.rs
- Covered: 1
- "redirects to dashboard if admin and already verified" — missing-test: handlers/auth.rs verify_email falls back to /admin?verified=1 for admin users; only the member path is tested.
- "redirects to home if already verified" — missing-test: the already-verified path is untested.
- "requires valid signature" — missing-test: no test hits /verify-email with a tampered or unsigned link.

### Feature/EncryptSecretSettingsMigrationTest.php (2 cases) — Rust: none
- Covered: 0
- "encrypts the secrets an existing site saved in plain text" — n/a: migration backfill for old PHP installs; ROADMAP fixed decisions say secrets are not migrated.
- "leaves secrets that are already encrypted alone" — n/a: same migration backfill.

### Feature/ErrorLogTest.php (4 cases) — Rust: tests/error_reports.rs
- Covered: 3
- "still reports an error when the log cannot be written" — missing-feature: src/services/error_reports.rs record() writes the error_logs row with `?` before mailing/posting, so a failed write sends no report. PHP: app/Services/ErrorReporter (reports with an unsaved ErrorLog and no action link).

### Feature/ErrorPagesTest.php (4 cases) — Rust: tests/previews.rs
- Covered: 3
- "renders the branded 403 page with the site header" — missing-test: previews.rs error_pages_have_themed_and_static_forms only checks the 403 status, not "Access denied" or the site header.

### Feature/ErrorReportingTest.php (12 cases) — Rust: tests/error_reports.rs
- Covered: 3
- "describes an error from the command line or a queue" — missing-test: error_reports::details renders "Command line or queue" for no address; no test asserts it or the "Signed in: No" line.
- "keeps errors in the log but sends no reports while an update is running" — missing-feature: src/services/error_reports.rs record() delivers whenever routes exist and the hourly throttle allows; nothing checks a running update. PHP: app/Services/ErrorReporter checks UpdateService::isRunning.
- "reports nothing until somewhere to send reports is saved" — missing-test: record() skips delivery when routes are empty; no test asserts nothing is sent without settings.
- "never reports a visitor asking for a page that does not exist" — missing-test: ROADMAP says the framework hands the reporter only 5xx failures; no test that a 404 creates no ErrorLog or report.
- "never reports a scripted file upload sent to a part of the site that takes no files" — n/a: Livewire upload mechanics.
- "still messages Slack when email fails, and never reports its own failures" — missing-test: deliver() collects the mail failure and still posts to Slack; untested.
- "ignores an error raised while it is already sending a report" — unsure: no explicit re-entrancy guard in error_reports.rs; the reporter returns early without a request Context and delivery runs in a background task, which probably drops nested reports, but nothing verifies it.
- "still logs an error raised before the app has finished starting up" — n/a: Eloquent mass-assignment guard (Model::reguard) during boot; no Rust equivalent.
- "never lets a failure while reporting break the page or command that raised the error" — missing-test: install() runs record() in a background task and only logs failures; untested.

### Feature/HasMediaImageTest.php (2 cases) — Rust: tests/behaviours.rs, tests/images.rs
- Covered: 2

### Feature/HomePageTest.php (7 cases) — Rust: tests/welcome.rs, tests/redirects.rs, tests/site_layout.rs, tests/settings.rs
- Covered: 4
- "renders the seeded welcome page at the site root on a fresh install" — missing-feature: Rust seeds no default content (database/seeders/mod.rs only seeds roles and a test user; no migration like PHP database/migrations/2026_07_05_000000_seed_default_content.php), so a fresh install has no welcome page.
- "seeds the starter pages as drafts with only the welcome page published" — missing-feature: same; no starter Welcome/Home/About/Contact pages or home_page_id are seeded.
- "redirects the configured homepage slug, and leaves the old one reachable" — missing-test: handlers/site.rs page() 301s the configured home page's slug; redirects.rs only tests the default "home" slug, not a configured page or that another page stays reachable.

### Feature/ImageControllerTest.php (18 cases) — Rust: tests/images.rs
- Covered: 18

### Feature/ImpersonationTest.php (13 cases) — Rust: tests/impersonation.rs, tests/account.rs, tests/activity_log.rs
- Covered: 9
- "shows no banner to a member who signed in themselves" — missing-test: no test asserts the banner is absent for a normal member session.
- "takes the admin back to the member's profile without touching the member's own sign-ins" — missing-feature: src/services/impersonation.rs returns "/admin/users/{id}", which has only a PUT route (src/routes/web.rs); PHP returns to /admin/users/{id}/edit. tests/impersonation.rs asserts the wrong path, and the member's remember_token being untouched is not checked.
- "turns signing out into going back to the admin" — missing-feature: same wrong redirect target on /logout while impersonating (logging_out_while_impersonating_returns_to_the_admin asserts /admin/users/{id}).
- "refuses account changes, billing and checkout while viewing as a member" — missing-test: account::refused guards details, password, billing etc. and shop_site guards checkout and subscribe; only /account/delete is tested (account.rs changes_are_refused_while_viewing_as_someone_else).

### Feature/IntegrationConfigTest.php (17 cases) — Rust: tests/remote_media.rs, forms.rs, analytics.rs, mail.rs, monitoring.rs, app_integrations.rs
- Covered: 6
- "falls back to the env pexels key when none is saved" — missing-test: src/services/pexels.rs api_key() falls back to PEXELS_API_KEY; untested.
- "falls back to the env slack webhook when none is saved" — missing-test: submissions::slack_webhook_url falls back to SLACK_WEBHOOK_URL; untested.
- "falls back to the env analytics credentials when none are saved" — missing-feature: src/services/google_analytics.rs reads only the saved google_analytics_property_id/credentials; no GOOGLE_ANALYTICS_PROPERTY_ID/GOOGLE_ANALYTICS_CREDENTIALS env section exists. PHP: config/services.php + app/Services/IntegrationSettings.php.
- "bridges the saved gemini key into the ai config at boot" — n/a: AI assistant (Phase 6) on hold.
- "bridges the saved AI provider key into the ai config at boot" — n/a: Phase 6.
- "does not touch the ai config when no assistant key is saved" — n/a: Phase 6.
- "uses the smtps scheme for ssl and falls back to the app name for the from name" — missing-test: mailer::Smtp::from_settings maps "ssl" to a TLS wrapper and an empty from name to the app name; untested.
- "turns a disconnected integration off even when the configuration is cached" — n/a: PHP config-cache bridging; Rust reads saved settings on each use (disconnect is covered by app_integrations.rs keys_are_required_kept_when_blank_and_cleared_on_disconnect).
- "falls back to the environment when nothing is saved and keeps Nightwatch off without a token" — missing-test: the SENTRY_DSN env fallback in services/sentry.rs is untested (Nightwatch part is n/a, not ported).
- "applies saved changes on top of a cached configuration" — n/a: PHP config cache.
- "keeps saved settings and keys out of the config cache" — n/a: PHP config:cache/optimize.

### Feature/IntegrationRegistryTest.php (6 cases) — Rust: tests/settings.rs, tests/app_integrations.rs, stripe.rs, monitoring.rs, analytics.rs
- Covered: 4
- "needs a known newsletter service before counting it as connected" — missing-test: newsletter::provider() only accepts the three known services; no test saves an unknown provider and checks the card is not connected.
- "finds the integrations shown as cards by their key" — n/a: PHP IntegrationRegistry::find class lookup; the Rust cards are fixed props of the integrations page.

### Feature/IntegrationTesterTest.php (10 cases) — Rust: tests/app_integrations.rs, tests/mail.rs
- Covered: 4
- "sends a branded test email through the given smtp credentials" — missing-test: mail.rs test_sends_report_failures_and_are_rate_limited only covers failures; the successful test email (subject, from, "Your email settings work") is not asserted.
- "uses an implicit tls scheme on ssl and falls back to the brand for a blank from name" — missing-test: Smtp ssl mapping and from-name fallback untested.
- "prompts the configured provider to verify the assistant credentials" — n/a: Phase 6 (AI assistant).
- "reports an assistant provider that answers with nothing" — n/a: Phase 6.
- "reports an assistant provider that rejects the key" — n/a: Phase 6.
- "asks the connection check agent for a single word" — n/a: Phase 6.

### Feature/IntegrityIndexesMigrationTest.php (1 case) — Rust: none
- Covered: 0
- "keeps the oldest slug when one page holds several for a language, then forbids it" — n/a: dedupe backfill for old PHP installs; the Rust slugs migration declares slugs_sluggable_locale_unique from the start (no test asserts that index, though).

### Feature/InterfaceTranslationTest.php (12 cases) — Rust: tests/localization.rs, tests/translations_admin.rs, tests/settings.rs
- Covered: 8
- "does not affect grouped translation lookups" — n/a: Laravel grouped trans() keys; Rust has no lang groups.
- "scans the visitor-facing views into a grouped, de-duplicated catalog" — missing-feature: src/services/ui_strings.rs AREAS scans only templates (Account, Cart, Sign in, Site, Emails); there is no "Form messages" group of validation lines, and strings from code such as the booking errors ("That time was just taken…") and ":count min" are not in the catalogue. PHP: app/Services/UiStrings.php areas() + frameworkLines(). localization.rs only tests the scanner on fixtures.
- "filters out and counts already-translated strings" — n/a: Livewire component state (hideTranslated, counts); the Vue page filters the catalog prop client-side.
- "offers the translations tab on every site, with or without sign-ups" — missing-test: services/admin_shell.rs always lists the Translations tab under Content; admin_shell.rs checks section keys but not that tab.

### Feature/LogOutInactiveUsersTest.php (3 cases) — Rust: tests/auth.rs
- Covered: 3
