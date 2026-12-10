Totals: covered 284, missing-test 149, missing-feature 9, n/a 121, unsure 0

### Feature/Admin/AccessTokensTest.php (8 cases) — Rust: tests/access_tokens.rs, tests/admin_account.rs, tests/activity_log.rs
- Covered: 4
- "shows MCP tokens on the security screen only when remote MCP is on and the role allows it" — missing-test: `admin_account::security` in src/http/handlers/admin_account.rs gates `tokens` on `remote_mcp_enabled` and `mcp.use`. Tests check only the owner with the feature off (`staff_open_each_account_page`) and on (`tokens_show_once_remote_mcp_is_on`). No test checks that an editor gets null tokens while the feature is on.
- "explains what is missing when creating a token" — missing-test: `access_tokens::store` returns all four PHP messages. `staff_with_the_mcp_ability_make_tokens_with_their_password` checks only the invalid keys for access, days and password. It never sends a blank name and never asserts the message text.
- "refuses to create a token while signed in as someone else" — missing-test: `access_tokens::store` returns 403 when `impersonation::active`. No test posts to /admin/account/tokens while impersonating. The only check is `tokens.impersonating == false`.
- "lists tokens with their access and expiry" — missing-test: `admin_account::security` builds `tokens.list` with access_label, expired and last_used_at, for the user's own tokens only. Every test asserts an empty list.

### Feature/Admin/AccountAppearanceTest.php (11 cases) — Rust: tests/admin_account.rs, tests/admin_routes.rs
- Covered: 8
- "persists the appearance preference to user metadata" — missing-test: `admin_account::update_appearance` merges into the existing metadata map, but no test checks that other metadata keys (such as `phone`) survive.
- "does not seed local storage when no appearance preference is stored" — n/a: Flux localStorage bootstrap. Rust always shares `admin.user.appearance` (default "system", asserted on the appearance page) and resources/js/lib/appearance.ts applies it.
- "leaves the admin appearance to the visitor system preference by default" — n/a: Flux `<html>` and boot-script markup. The "system" default is covered by `staff_open_each_account_page`.

### Feature/Admin/AccountPasswordTest.php (6 cases) — Rust: tests/admin_account.rs, tests/account.rs, tests/admin_routes.rs
- Covered: 5
- "requires matching password confirmation to update password" — missing-test: `account::update_password` (src/http/handlers/account.rs) validates `confirmed`, but no test sends a mismatched `password_confirmation`.

### Feature/Admin/AccountProfileTest.php (20 cases) — Rust: tests/admin_account.rs, tests/account.rs, tests/admin_routes.rs
- Covered: 9
- "keeps the open account tab selected while Livewire updates the page" — n/a: Livewire request-path mechanics. The Vue AccountLayout reads the Inertia URL.
- "requires name and email when updating profile information" — missing-test: the `Profile` input in src/http/handlers/admin_account.rs has `required` on both fields, but no test sends them empty.
- "will not resend email verification if email already verified" — missing-feature: PHP shows the toast "Your email address is already verified.". Rust `account::send_verification` returns a bare `Redirect::back()` with no message, and the string is not in src or resources/js.
- "can resend email verification" — missing-test: `account::send_verification` sends the link and sets VERIFICATION_SENT, but no test posts to /account/verification.
- "stores a profile photo under its real image type, whatever it was named" — missing-test: `update_profile` names the file with `UploadedFile::extension()`, which is sniffed from the bytes. The only upload test uses a correctly named me.png.
- "can replace an existing profile photo" — missing-test: `update_profile` deletes the old photo when a new one arrives. No test uploads over an existing photo.
- "validates photo file size" — missing-test: the 10 MB `max_kilobytes(10240)` rule is untested.
- "validates photo mime types" — missing-test: the `image` rule is untested with a non-image file.
- "can remove temporary uploaded photo before saving" — n/a: Livewire temporary upload state.
- "does not affect existing photo when updating profile without new photo" — missing-test: `update_profile` keeps the photo unless a new one is uploaded or `remove_photo` is set. No test saves name-only over an existing photo.
- "handles delete current photo when no photo exists" — missing-test: `remove_photo` with no stored photo is a no-op in `update_profile`, but this is untested.

### Feature/Admin/ActivityScreenTest.php (7 cases) — Rust: tests/activity_log.rs, tests/admin_routes.rs
- Covered: 3
- "links each item that still exists to where it is managed" — missing-feature: `subject_url` in src/services/activity_log.rs links only users, categories, bookings, orders, roles and redirects. Pages, records, content types and inbox submissions get no link, though PHP links all of them. The ROADMAP deferred these to "those admin pages", which now exist.
- "spells out the details of each kind of change" — missing-test: `activity_log::details` implements invite, refund, redirect import and failed backup (with and without a reason). Only settings keys and a role change with no "to" are asserted.
- "names people, deleted accounts, the assistant, agents and the system" — missing-test: the actor rules in `activity_log` cover "Deleted user", "Someone", "AI agent" and `via_assistant`. Tests assert only "System" and a named user.
- "says when nothing has been logged yet" — n/a: the empty-state text is rendered by Settings/Activity.vue. The server only returns an empty list.

### Feature/Admin/AnalyticsTest.php (8 cases) — Rust: tests/analytics.rs, tests/admin_routes.rs
- Covered: 7
- "shows the empty state when the period has no data" — missing-test: the reports with no rows reach Analytics.vue's "No data for this period." state, but no test fakes an empty `rows` response.

### Feature/Admin/AuthorizationTest.php (10 cases) — Rust: tests/roles.rs, tests/admin_routes.rs, tests/dashboard.rs
- Covered: 9
- "gives every admin role access to the dashboard" — missing-test: `User::can_access_admin` comes from the role. Dashboard tests open /admin only as owner, editor and developer. The admin and author presets are never asserted to reach it.

### Feature/Admin/BackupsScreenTest.php (14 cases) — Rust: tests/backups.rs, tests/offsite_backups.rs, tests/admin_routes.rs
- Covered: 9
- "queues a backup on request and refuses a second one while it runs" — missing-test: `backups::start` in src/http/handlers/backups.rs marks the backup pending and dispatches `RunBackup { user_id }` on the system queue. The test checks only the "already running" refusal and the finished result, not the queued job or the pending state.
- "shows the finished, failed and stalled states and lets them be dismissed" — missing-test: stalled detection (`backups::state` in src/services/backups.rs) and `backups::dismiss` are implemented. No test checks the failed or stalled state, or the DELETE /admin/settings/backups/state reset.
- "runs a queued backup and records the result" — missing-test: `failed` and `handle` in src/jobs/run_backup.rs (mark failed, log BackupFailed with the reason, skip unless pending) are untested. Rust has no PHP-style unique job id; only the `running()` guard prevents doubles.
- "shows off-site copies once storage is connected from the same screen" — n/a: the Livewire `integrations-updated` refresh. The `offsite.connected` prop and the listing are covered in offsite_backups.rs.
- "shows a failed off-site copy and copies it again on request" — missing-test: `retry_offsite` and `dismiss_offsite` are in src/http/handlers/backups.rs. A test covers the failed state and the retry, but not that dismissing clears the state or that a retry after dismissing does nothing.

### Feature/Admin/BlockSourcePickerTest.php (5 cases) — Rust: tests/block_builder.rs
- Covered: 1
- "lists pages and records that have blocks, grouped by where they live" — missing-test: `block_sources::search` (src/services/block_sources.rs) builds the record-type groups and applies `q`. The test checks only the Pages group, so record groups and search are not covered.
- "leaves out the record being edited and types the editor cannot see" — missing-test: `search` excludes the current record and the types the user lacks `records.{key}.view` for. Neither behaviour is tested.
- "says when a chosen record has no blocks left" — missing-test: no test asserts that GET /admin/block-sources/record/{id} returns an empty block list for a visible record.
- "falls back to the list for a source that is unknown or off limits" — missing-test: `block_sources::viewable` returns 404 for an unknown kind and when `pages.view` is missing. The only 404 tested is an admin-only record type.

### Feature/Admin/BookingSettingsTest.php (5 cases) — Rust: tests/admin_bookings.rs
- Covered: 5

### Feature/Admin/BookingsTest.php (16 cases) — Rust: tests/admin_bookings.rs, tests/admin_orders.rs, tests/dashboard.rs
- Covered: 10
- "shows the next confirmed bookings on the dashboard" — missing-test: `upcoming_bookings` in src/http/handlers/dashboard.rs filters to confirmed bookings that have not ended. The test has no cancelled or past booking to leave out.
- "says when no bookings are coming up on the dashboard" — missing-test: `shows_bookings` is implemented, but no test checks an empty list while bookings are open.
- "leaves the bookings card off the dashboard until bookings are in use" — missing-test: `shows_bookings` needs `bookings::is_open() || Booking::has_any()`. Only an editor without the ability is asserted to get null, never an owner on a site without bookings.
- "keeps an expired booking while its checkout could still be paid" — missing-feature: PHP `Booking::mayStillBePaid` also counts an EXPIRED booking whose order expires_at plus 10 minutes is still ahead. Rust `Booking::may_still_be_paid` (src/models/booking.rs) checks only PendingPayment, so such a booking can be deleted.
- "clears the clash once the booking is moved or cancelled" — missing-test: `reschedule` and `cancel` in src/services/booking_actions.rs reset `clashed`, but no test checks it.
- "will not move a booking that was cancelled in the meantime" — missing-test: the conditional update in `booking_actions::reschedule` (status plus sequence guard, "This booking can no longer be moved.") is never reached with a stale booking.

### Feature/Admin/CategoriesEditTest.php (6 cases) — Rust: tests/categories_admin.rs, tests/admin_routes.rs
- Covered: 6

### Feature/Admin/CategoriesIndexTest.php (9 cases) — Rust: tests/categories_admin.rs, tests/admin_routes.rs
- Covered: 8
- "can sort categories by name" — missing-test: the index handler in src/http/handlers/categories.rs sorts both ways, but only `direction=asc` is asserted.

### Feature/Admin/ContentEditorTest.php (95 cases) — Rust: tests/page_editor.rs, tests/block_builder.rs, tests/blocks.rs, tests/block_media.rs, tests/seo.rs, tests/behaviours.rs
- Covered: 25
- "offers the heading style picker in every rich-text toolbar" — n/a: toolbar markup only. Editor.vue's `defaultToolbar` includes `heading`.
- "puts the photo link type and its value on one row" — n/a: layout markup only.
- "renders each block type partial" — n/a: label markup only.
- "renders the contact form block editor" — n/a: label markup only.
- "renders the gallery block partial" — n/a: label markup only (Gallery.vue).
- "reorders the contact fields" — missing-test: ContactForm.vue's `order` setter implements it, and no test asserts the new fieldOrder. There is no JS test runner.
- "adds a missing built-in field through the picker" — missing-test: ContactForm.vue `addBuiltin`/`missingBuiltins` are untested.
- "removes a built-in field from the order" — missing-test: ContactForm.vue `remove` is untested.
- "adds a custom field to both the list and the field order, then removes it" — missing-test: ContactForm.vue `addCustom`/`remove` are untested.
- "interleaves custom fields with built-in fields in a single order" — missing-test: ContactForm.vue keeps a single token order, which is untested.
- "derives the text-image header title from the heading, not the body" — missing-test: `BlockType::editor_title` (src/blocks/types.rs) reads only the heading. `editor_titles_come_from_the_heading` has no body-only text-image case.
- "appends a block when adding" — missing-test: BlockBuilder.vue `addBlock`/`insert` are untested.
- "seeds gallery defaults when adding" — missing-test: `BlockType::default_content` Gallery is not asserted.
- "inserts a block at the chosen position and renumbers" — missing-test: BlockBuilder.vue `insertAt` splicing is untested.
- "shows the block picker options with descriptions and a search input" — missing-test: `block_editor::block_types` sends `description`, but this is not asserted.
- "keys blocks by id so nested bindings stay stable" — n/a: Livewire binding mechanics.
- "removes the selected block" — missing-test: BlockBuilder.vue's confirm-then-remove flow is untested.
- "reorders blocks and renumbers positions" — n/a: VueDraggable reorders the array. Saved positions are covered in block_builder.rs.
- "seeds a full default content structure for a hero block" — missing-test: types.rs Hero defaults are not asserted.
- "offers a background video option in the hero editor" — n/a: label markup only.
- "seeds a full default content structure for a text-image block" — missing-test: types.rs TextImage defaults are not asserted.
- "seeds a full default content structure for a location block" — missing-test: types.rs Location defaults are not asserted.
- "renders the location block editor fields" — n/a: label markup only.
- "seeds a full default content structure for an accordion block" — missing-test: types.rs Accordion defaults are not asserted.
- "renders the rich text, stats, team and pricing block partials" — n/a: label markup only.
- "adds, removes and reorders stats, team and pricing items" — missing-test: BlockItems.vue `add`/`remove` and the Pricing `default_item` are untested.
- "renders the buttons, audio and downloads block partials" — n/a: label markup only.
- "adds and removes buttons, capping at three" — missing-test: `max_items() == Some(3)` is asserted, but the cap in BlockItems.vue `add()` is untested.
- "reorders buttons by id" — n/a: library drag reorder.
- "adds and removes accordion items" — missing-test: BlockItems.vue is untested.
- "reorders accordion items by id" — n/a: library drag reorder.
- "renders the accordion block editor fields" — n/a: label markup only.
- "seeds a full default content structure for a testimonials block" — missing-test: types.rs Testimonials defaults are not asserted.
- "renders the testimonials block editor fields" — n/a: label markup only.
- "adds and removes testimonial items" — missing-test: BlockItems.vue is untested.
- "reorders testimonial items by id" — n/a: library drag reorder.
- "seeds the new testimonial item with the full field shape" — missing-test: `default_item` Testimonials is not asserted.
- "seeds a full default content structure for a video block" — missing-test: types.rs Video defaults are not asserted.
- "renders the video block editor fields" — n/a: label markup only.
- "seeds a full default content structure for a sponsors block" — missing-test: types.rs Sponsors defaults are not asserted.
- "renders the sponsors block editor fields" — n/a: label markup only.
- "adds and removes sponsor items" — missing-test: BlockItems.vue is untested.
- "reorders sponsor items by id" — n/a: library drag reorder.
- "seeds the new sponsor item with the full field shape" — missing-test: `default_item` Sponsors is not asserted.
- "syncs item media into the matching block item by id" — n/a: Livewire event plumbing. Media persistence is covered in block_media.rs.
- "ignores item media sync for an unknown block or item" — n/a: Livewire event plumbing.
- "renders the prev/next block editor fields" — n/a: label markup only.
- "renders the photo block editor fields" — n/a: label markup only.
- "renders the feature cards block editor fields" — n/a: label markup only.
- "renders the search block image shape and fit controls" — n/a: label markup only.
- "adds and removes feature card items" — missing-test: BlockItems.vue is untested.
- "reorders feature card items by id" — n/a: library drag reorder.
- "seeds the new feature card item with the full field shape" — missing-test: `default_item` FeatureCards is not asserted.
- "clears a cta link value when its link type changes" — missing-feature: PHP blanks `link.value` when `link.type` changes. resources/js/components/admin/blocks/BlockCta.vue binds `cta.link.type` with no reset, so a stale value survives.
- "clears a text-image cta link value when its link type changes" — missing-feature: same gap, since TextImage.vue uses BlockCta.vue.
- "renders the page layout options fieldset" — n/a: label markup only.
- "seeds default layout options on mount" — missing-test: `content_editor::apply_metadata` defaults are not asserted for a page without layout metadata.
- "shows the edit label when custom CSS is already set" — n/a: label markup only.
- "normalizes an empty background color to null when saving" — missing-test: `content_editor::layout_metadata` maps "" to null, but no test saves an empty value.
- "saves the draft as it hands out the share link, so the link matches the preview" — missing-test: Edit.vue saves on `@share`, but this is untested.
- "names the web address and description in plain words too" — missing-test: `check_slug` returns "The web address field is required.", but no test sends an empty slug on a live page.
- "duplicates a block directly below the one it copied" — missing-test: BlockBuilder.vue `duplicate` is untested.
- "gives the duplicated block and its items their own ids" — missing-test: lib/blocks.ts `duplicatedContent`/`withFreshIds` are untested.
- "repoints a duplicated contact form field order at its new fields" — missing-test: lib/blocks.ts `remapped` is untested.
- "ignores a duplicate request for a block that is not there" — n/a: Vue duplicates the rendered object, so no id lookup can miss.
- "copies a block from another page into the chosen spot" — missing-test: only the /admin/blocks/{id} fetch is tested. Inserting at `insertAt`, fresh ids and an untouched source are not.
- "adds a copied block at the end when no spot was chosen" — missing-test: appending when `insertAt` is null is untested.
- "shows the automatic reply wording once the contact form reply is switched on" — n/a: conditional markup only.
- "escapes block item ids inside the editor scripts" — n/a: Blade/Alpine inline-script escaping. Vue builds no inline scripts.
- "keeps a new block under the same id across later saves and leaves it open" — missing-test: Edit.vue reloads `props.blocks` and the BlockBuilder.vue watcher keeps the block open. No test asserts that a second save does not create a duplicate block.

### Feature/Admin/DashboardHealthTest.php (8 cases) — Rust: tests/dashboard.rs
- Covered: 3
- "warns when the scheduler has never run or stopped running" — missing-test: `health` in src/http/handlers/dashboard.rs exposes `scheduler_last_ran`. Only the never-ran null case is asserted, not a stopped scheduler's last heartbeat.
- "stays quiet while the scheduler is running, and on a local development copy" — missing-test: `shows_warnings: !env.is_local()` is not asserted.
- "warns when emails and webhooks have waited too long for a queue worker" — missing-test: `system_health::waiting_jobs` counts the database queue. Tests run on the sync queue and only ever see 0.
- "points developers to the errors when background tasks failed this week" — missing-test: the 7-day window in `failed_jobs_this_week` is not asserted against an older failure.
- "lets a developer dismiss failed tasks until another one fails" — missing-test: `dismiss_failed_jobs` stores a cutoff. No test shows a newer failure reappearing or the rows being kept.

### Feature/Admin/DashboardTest.php (21 cases) — Rust: tests/dashboard.rs, tests/admin_shell.rs, tests/inbox.rs, tests/admin_routes.rs
- Covered: 6
- "shows the installed version in the sidebar footer" — missing-test: src/services/admin_shell.rs shares `version`, but no test asserts `admin.version`.
- "omits the version from the sidebar footer when unknown" — n/a: Rust uses the binary's CARGO_PKG_VERSION, which is always known (ROADMAP Updates note).
- "shows content breakdown and recent activity" — missing-test: the `recent_edits` items for a viewer without `activity.view` are not asserted.
- "leaves messages off the dashboard and the sidebar while the site has no form" — missing-test: the sidebar is covered, but the dashboard `shows.messages` being false is not asserted.
- "shows messages on the dashboard and the sidebar once a page has a form" — missing-test: `Submission::inbox_in_use` handles newsletter blocks and the dashboard flags. Only the contact-form sidebar case is tested.
- "lists users who are currently online" — missing-test: `online_users` in dashboard.rs is never asserted.
- "shows who edited an item in recent activity when multiple staff exist" — missing-test: `editor_name`/`has_multiple_staff` are not asserted.
- "hides the editor in recent activity when only one staff user exists" — missing-test: a null `editor` is not asserted.
- "shows the latest activity to people who may see the log, leaving out sign-ins" — missing-test: `latest_activity` excludes SignIns, but the entries, their order and the exclusion are not asserted.
- "says when the activity log is still empty" — missing-test: the test checks only `activity.is_array()`, not that the log is empty.
- "reports no visitors online when sessions are not stored in the database" — missing-feature: PHP returns 0 unless session.driver is database (app/Services/VisitorCounter.php). Rust `visitor_counter::online_now` (src/services/visitor_counter.rs) reads the sessions table with no driver check, and SESSION_DRIVER is configurable.
- "adds users and visitors together in the online tile" — missing-test: `stats.online` is never asserted.
- "warns on the dashboard when no email provider can deliver" — missing-test: the `mail_missing` prop is not asserted. tests/mail.rs checks only `mail_configured()`.
- "drops the email warning once a provider is set up" — missing-test: the `has_fallback_transport()` path and `mail_missing` are not asserted.
- "drops the email warning when the site smtp settings are filled in" — missing-test: the dashboard `mail_missing` prop is not asserted after SMTP is saved.

### Feature/Admin/DesignTokensTest.php (14 cases) — Rust: tests/theme.rs
- Covered: 14

### Feature/Admin/DeveloperSettingsTest.php (7 cases) — Rust: tests/error_reports.rs, tests/admin_routes.rs, tests/admin_shell.rs
- Covered: 5
- "sends a test report to the saved destinations and says when one fails" — missing-test: `send_test` in src/http/handlers/error_reports.rs is implemented. The failure toast, the Slack post and "no ErrorLog row" are not asserted.
- "stops sending test reports after five a minute" — missing-test: the `error-report-test:{id}` limiter is not asserted.

### Feature/Admin/ErrorLogScreenTest.php (6 cases) — Rust: tests/error_reports.rs, tests/admin_routes.rs
- Covered: 3
- "opens only for developers, with the unresolved errors counted in the sidebar and its tab" — missing-feature: the developer-only gate is covered by admin_routes.rs. But the unresolved-error count on the Developer sidebar item and the Error log tab is absent: `ErrorLog::unresolved_count` (src/models/error_log.rs) is never called, and src/services/admin_shell.rs only badges Updates.
- "lists unresolved errors first by default, latest first, and filters and searches them" — missing-test: the status filter and search are covered, and `last_seen_at desc` ordering is implemented in src/http/handlers/error_reports.rs. No test has two unresolved errors to assert the order, or the "1,234" occurrences display.
- "offers the error as a ready-made AI prompt, leaving out who was signed in" — missing-test: `ErrorLog::prompt` (src/models/error_log.rs) builds the full prompt. The test checks only two substrings, not the "Request: Command line or queue" or occurrences lines, and not that the signed-in user's name is left out. The intro wording differs intentionally (Rust/Inertia stack).

### Feature/Admin/ExportImportTest.php (23 cases) — Rust: tests/export_import.rs, tests/site_bundle.rs, tests/admin_routes.rs
- Covered: 17
- "links the screen from the settings sidebar" — missing-test: src/services/admin_shell.rs adds "Export / Import", but no test asserts the tab.
- "streams a bundle download" — missing-test: the zip download is asserted, but not that `download` deletes the temporary file after sending.
- "does not leave the uploaded bundle on disk after staging it" — n/a: Livewire temporary-upload mechanics. Rust uploads are request-scoped.
- "shows the waiting message before the worker picks the import up" — missing-test: the screen's `transfer.status == "pending"` is not asserted.
- "shows the outcome of a finished import and dismisses it" — missing-test: dismissing is covered, but the finished state's bundle name and output are not.
- "clears a stale inspection when the state is refreshed" — missing-test: DELETE /admin/settings/export-import/inspection (`forget_inspection`) is never called in a test.

### Feature/Admin/HelpTest.php (6 cases) — Rust: tests/help.rs
- Covered: 3
- "filters faqs by topic" — missing-test: topic filtering is client-side in resources/js/pages/Help.vue (the `results` computed), and there is no JS test.
- "filters faqs by search across the question and answer" — missing-test: search is client-side in Help.vue `results`, and it is untested.
- "returns no results when nothing matches" — missing-test: the empty-results state in Help.vue is untested.

### Feature/Admin/InboxTest.php (19 cases) — Rust: tests/inbox.rs, tests/admin_routes.rs
- Covered: 18
- "exports the filtered messages with each extra form field as its own column" — missing-test: `inbox::export` applies the filters and fills the Page column. The test covers the custom-field columns and the `ids[]` selection, but not the status filter, the sort or the page title.

### Feature/Admin/Integrations/GoogleAnalyticsIntegrationTest.php (8 cases) — Rust: tests/analytics.rs
- Covered: 6
- "requires the analytics reports fields together" — missing-test: `valid_analytics` in src/http/handlers/app_integrations.rs handles both directions. Only a property id without credentials is tested.
- "rejects credentials that are not a valid service account key" — missing-test: only `{}` is tested. The not-JSON, missing private key and missing or empty client email cases of `google_analytics::credentials` are not.

### Feature/Admin/Integrations/GoogleMapsIntegrationTest.php (2 cases) — Rust: tests/app_integrations.rs
- Covered: 1
- "requires an api key to connect google maps" — missing-test: `connect_google_maps` returns "Enter your Google Maps API key.", but this is untested.

### Feature/Admin/Integrations/MailIntegrationTest.php (9 cases) — Rust: tests/mail.rs
- Covered: 6
- "rejects a syntactically valid from address on a non-routable domain" — missing-feature: PHP validates `email:rfc,dns` (app/Livewire/Forms/MailIntegrationForm.php). Rust `is_email` in src/http/handlers/integrations.rs does no DNS check.
- "sends the test email to the communication email when one is set" — missing-test: `test_recipient` picks the contact email, but the recipient is never asserted.
- "falls back to the logged-in admin for the test email" — missing-test: the fallback to the signed-in user and the `test_recipient` prop are untested.

### Feature/Admin/Integrations/PexelsIntegrationTest.php (3 cases) — Rust: tests/app_integrations.rs
- Covered: 3

### Feature/Admin/Integrations/SlackIntegrationTest.php (5 cases) — Rust: tests/app_integrations.rs
- Covered: 3
- "tests the typed slack webhook without saving it" — missing-test: `slack_test` is called directly. No test goes through POST /admin/settings/integrations/slack/test or asserts that nothing is saved.
- "validates the slack webhook before testing it" — missing-test: the `slack_url` validation on the test route is untested.

### Feature/Admin/ItemMediaTest.php (2 cases) — Rust: tests/block_media.rs
- Covered: 0
- "dispatches an update event keyed by block and item id when its value changes" — n/a: a Livewire inter-component event. Item media persistence is covered by `saving_blocks_stores_media_from_the_library`.
- "seeds the inner media selector with the provided value" — n/a: Livewire component seeding. BlockMedia.vue binds on the client.

### Feature/Admin/MediaLibraryTest.php (77 cases) — Rust: tests/media_library.rs, tests/media_uploads.rs, tests/remote_media.rs
- Covered: 24
- "initializes with correct default values" — n/a: Livewire component state.
- "shows the effective upload limit capped by the php configuration" — n/a: the php.ini cap is PHP-only.
- "hides the insert button when browsing as a gallery" — n/a: Vue markup.
- "shows the insert button when picking media for a field" — n/a: Vue markup.
- "handles select media event and opens library" — n/a: a Livewire event. Rust uses `selectMedia()` in lib/media.ts.
- "hydrates an array media payload into models when opening the library" — n/a: Livewire model hydration.
- "handles select media event without type specified" — n/a: Livewire event parameters. Listing without `types` is covered.
- "handles select media event with null type" — n/a: Livewire event parameters.
- "selects a single media item" — n/a: client selection state.
- "plays a selected video inline instead of showing a thumbnail" — n/a: Vue markup.
- "shows a play-preview control for a selected audio file" — n/a: Vue markup.
- "deselects media when clicking it again" — n/a: client selection state.
- "replaces selection when max is 1" — n/a: client selection state.
- "allows multiple selections up to max" — n/a: client selection state.
- "correctly identifies selected media" — n/a: a Livewire helper.
- "clears all selections" — n/a: client selection state.
- "inserts media and dispatches event" — n/a: a Livewire event. The client resolves the `selectMedia` promise.
- "opens edit modal when single media is selected" — n/a: modal state.
- "does not open edit modal when no media is selected" — n/a: modal state.
- "does not open edit modal when multiple media are selected" — n/a: modal state.
- "does not update when no media is selected" — n/a: a Livewire guard. Rust updates by id.
- "opens delete confirmation modal" — n/a: modal state.
- "does not delete when no media is selected" — n/a: a Livewire guard.
- "searches media by filename" — missing-test: `media::index` filters on filename with LIKE, but the test helper sets alt_text equal to the filename, so the filename match is never isolated.
- "searches media by alt text" — missing-test: the same problem applies to the alt_text clause.
- "reloads media when search is updated" — n/a: a Livewire reload hook.
- "reloads media when type filter is updated" — n/a: a Livewire reload hook.
- "narrows multi-type results with the type filter" — missing-test: `index` applies `types` and `type` together, but the combination is untested.
- "locks a single allowed type" — n/a: client filter state.
- "accepts an image upload under multiple allowed types" — missing-test: `store` parses `types` with `accepted_kinds`, but no upload sends `types=image,video`.
- "allows spreadsheet uploads to a document field" — missing-test: xlsx is on the media_store allow-list, but no upload test uses it.
- "allows large video uploads when video is permitted" — missing-test: `upload_cap_kilobytes` allows 300 MB for video, but no video upload is tested.
- "rejects uploads larger than the configured override limit" — missing-test: the `max_upload_kilobytes` override is untested.
- "rejects videos beyond the 300MB cap" — missing-test: the video cap refusal is untested.
- "converts an uploaded heic image to jpeg" — missing-feature: PHP converts HEIC in app/Actions/StoreMediaFileAction.php. Rust src/services/media_store.rs `store` returns `UploadError::Heic`, and the ROADMAP lists it as not done.
- "skips a heic upload that cannot be converted without crashing" — missing-test: media_store refuses every HEIC upload cleanly, but this is untested.
- "refuses an html upload when the library accepts every type" — missing-test: text/html is refused by `detected_mime`/`allows_mime`, but only an .exe refusal is tested.
- "refuses an html file renamed to svg when the library accepts every type" — missing-test: the sniffed text/html should be refused before the SVG fallback, but no upload test covers it.
- "auto-selects uploaded files up to max" — n/a: client selection after upload.
- "parses media with all attributes" — missing-test: `media_store::media_json` fields (filename, alt_text, mime_type, size, duration, width, height) are not asserted.
- "generates stack style string" — n/a: presentation only.
- "generates different stack styles for different indexes" — n/a: presentation only.
- "selects a range of media items" — n/a: client Shift-click selection.
- "selects a range of media items respecting max" — n/a: client Shift-click selection.
- "shows the pexels toggle when an api key is configured and images are allowed" — missing-test: `index` returns `pexels: pexels::configured()`, but the flag is not asserted.
- "hides the pexels toggle when no api key is configured" — missing-test: the flag is not asserted as false.
- "hides the pexels toggle for unsupported media types" — n/a: MediaLibrary.vue decides on the client.
- "previews a pexels result without importing it" — n/a: a client-only preview in PexelsBrowser.vue.
- "clears the preview when the search query changes" — n/a: client state.
- "keeps the library open and selects the import when picking multiple" — n/a: the client flow after import. The import itself is covered.
- "keeps the unused filter out of the picker and starts each opening without it" — n/a: client filter state.
- "filters the gallery from the Filter menu, shows each filter as a chip and clears them together" — n/a: Vue filter UI. The route filters are tested.
- "explains how to select files until something is selected" — n/a: client help text.

### Feature/Admin/MediaSelectorTest.php (28 cases) — Rust: tests/editor_media.rs, tests/block_media.rs
- Covered: 6
- "renders the attach media button when nothing is selected" — n/a: Vue markup.
- "replaces a selected media item when changing one slot in multiple mode" — n/a: client state.
- "removes a selected media item" — n/a: client state. The server saves the list it receives.
- "opens a confirmation modal before removing an item" — n/a: modal state.
- "removes the item only after confirmation" — n/a: modal and client state.
- "reorders selected media items" — n/a: client drag. The saved order is covered by `records_save_media_fields_in_order_with_captions`.
- "dispatches the library event when opening the selector" — n/a: a Livewire event.
- "defaults to a single default crop variant" — n/a: client config in MediaSelector.vue.
- "shows only the original size for an uncropped image, even when crop variants are configured" — n/a: Vue markup.
- "shows a crop dimension line only for variants that have been cropped" — n/a: Vue markup.
- "shows the duration for an audio or video item" — n/a: Vue markup.
- "does not show a duration line for an image" — n/a: Vue markup.
- "offers the crop control for a raster image" — n/a: Vue markup.
- "hides the crop control for an svg" — n/a: Vue markup.
- "ignores a crop for an unknown item index" — n/a: a Livewire action guard.
- "ignores a crop for an unknown variant" — n/a: a Livewire action guard. Note that the server's `clean_crop` does not filter variant names.
- "keeps crop data when reordering items" — n/a: client state.
- "commits multiple crop variants in one pass and skips unknown variants" — n/a: client `applyCrops`.
- "preserves existing crops when adding more media via the library" — n/a: client state.
- "shows an inline caption input only when captions are enabled" — n/a: Vue markup.
- "keeps the inline caption when more media is added" — n/a: client state.
- "ignores setCrops for an unknown item index" — n/a: a Livewire action guard.

### Feature/Admin/MonitoringSettingsTest.php (12 cases) — Rust: tests/monitoring.rs, tests/admin_routes.rs
- Covered: 5
- "opens only for developers, as a tab next to error reports" — missing-test: access is covered, but the Monitoring tab in the developer section is not asserted.
- "keeps the saved DSN when its field is left blank, clears the sample rate, and removes the DSN on request" — missing-test: clearing the traces sample rate in src/http/handlers/monitoring.rs is not asserted.
- "saves the Nightwatch token, agent address and sample rate, and never sends the saved token back" — n/a: Nightwatch is listed in ROADMAP "Deliberately not ported".
- "keeps the saved Nightwatch token when its field is left blank, and removes it on request" — n/a: Nightwatch is not ported.
- "checks the Nightwatch agent with its status command" — n/a: Nightwatch is not ported.
- "passes on why the Nightwatch agent did not answer" — n/a: Nightwatch is not ported.
- "stops running tests after five a minute" — missing-test: the Sentry test route uses `allows_another_test`, but the sixth attempt is never asserted.

### Feature/Admin/NewFieldTypesTest.php (6 cases) — Rust: tests/records_admin.rs, tests/records.rs
- Covered: 2
- "shows list values joined in the admin list, collection cards and markdown" — missing-test: the column join is covered. The list line in src/services/content_markdown.rs `field_line` (", " join) is not asserted.
- "filters records by one of several choices and never sorts by a list" — missing-test: the filter is covered, but `RecordType::sortable_field_keys` dropping list types is not.
- "never saves the new types as translatable from the content types screen" — missing-test: `FieldType::can_be_translated` gating in src/http/handlers/content_types.rs is untested.
- "lets agents create types and records with the new fields" — n/a: MCP tools are on hold (Phase 6).

### Feature/Admin/OffsiteBackupsSettingsTest.php (8 cases) — Rust: tests/offsite_backups.rs
- Covered: 4
- "shows the storage fields once off-site copies are switched on, suggesting the site’s domain and auto" — missing-test: the `offsite_props` defaults (site host folder, `auto` region, keep 14) are not asserted.
- "explains what is wrong with the storage details" — missing-test: a bucket or folder with spaces is untested. Two messages also differ from PHP: "Enter the access key ID." against "The access key ID field is required.", and "Keep between 1 and 100 copies." against PHP's max message.
- "passes on why the storage refused the test" — missing-test: the "The storage refused the test: :reason" message in src/services/offsite_backups.rs is not asserted.
- "stops testing after five attempts a minute" — missing-test: `allows_another_test` is tested only through App Integrations, not through the off-site test endpoint.

### Feature/Admin/OrdersTest.php (17 cases) — Rust: tests/admin_orders.rs, tests/dashboard.rs
- Covered: 12
- "shows an empty list" — n/a: the "No orders yet." text is rendered by Orders/Index.vue.
- "hides orders from the sidebar and dashboard until the shop is in use" — missing-test: the sidebar is covered. The dashboard `shows_orders` returning null for an owner without a shop is not.
- "labels and colours every order status" — missing-test: `OrderStatus::label`/`color` are exhaustive matches, but no test iterates `OrderStatus::ALL`.
- "shows the latest orders and this month’s takings on the dashboard" — missing-test: no test has an order from an earlier month to exclude from this month's takings.
- "shows the chosen status as a removable filter chip" — n/a: Flux filter-chip markup. The status filter is covered by `staff_list_filter_search_and_sort_orders`.

### Feature/Admin/PageBlockBuilderTest.php (11 cases) — Rust: tests/block_builder.rs, tests/blocks.rs
- Covered: 2
- "returns early when adding an item to a missing block" — n/a: Livewire component-state guard. Items are edited client-side.
- "returns early when removing an item from a missing block" — n/a: Livewire component-state guard.
- "adds nothing to a block type that has no items" — n/a: Livewire component-state guard.
- "adds and removes items for each block type" — n/a: client-side item editing. Saving the result is covered.
- "reorders items and ignores blocks without a matching item" — n/a: client-side reorder (wire:sort).
- "syncs media for a block item" — n/a: Livewire media-selector mechanics.
- "manages contact form built-in and custom fields" — n/a: Livewire state. Submissions using fieldOrder/customFields are covered in forms.rs.
- "reorders contact fields and ignores malformed input" — n/a: wire:sort token parsing.
- "reorders blocks and ignores an unknown block id" — n/a: client reorder. Saved order is covered.

### Feature/Admin/PagePreviewTest.php (6 cases) — Rust: tests/page_editor.rs, tests/admin_routes.rs
- Covered: 5
- "returns 404 when the token belongs to a different page" — missing-test: `previews.rs` keys drafts by page id, user and token. No test uses a token under another page's id.

### Feature/Admin/PagesEditTest.php (45 cases) — Rust: tests/page_editor.rs, tests/editor_media.rs, tests/behaviours.rs, tests/admin_routes.rs
- Covered: 27
- "populates form with page data on mount" — missing-test: `content_editor::form_json` status and published_at are not asserted for a published page.
- "rejects a title or web address longer than the database column" — missing-test: the 255-character checks in `check_title`/`check_slug` are untested.
- "does not require title or slug for languages that are not live" — missing-test: no test saves an empty title or slug in an active language that is not live.
- "requires title and slug for live languages" — missing-test: only the English title is asserted. The slug message and a second live locale are not.
- "initializes og_image with an empty array for each active locale when there is no media" — missing-test: this is asserted for records only, not for the page editor.
- "persists og_image caption metadata on update" — missing-test: `editor_media::clean_metadata` keeps caption and alt, but neither is asserted for og_image.
- "persists a single (non-list) og_image item from a single-select selector" — missing-test: wrapping a single object into a list in editor_media.rs is untested.
- "defaults published locales to empty for a page without metadata" — missing-test: `form.published_locales == []` is not asserted.
- "preserves existing metadata when updating published locales" — missing-test: `content_editor::metadata` merges into the existing map, but this is untested.
- "marks the page as the homepage in the editor" — missing-test: `page.is_home` being true is not asserted.
- "does not mark a non-homepage page as the homepage" — missing-test: `page.is_home` being false is not asserted.
- "hydrates the sidebar selection from metadata on mount" — missing-test: only dropping an unknown menu is tested, not keeping an existing one.
- "lists only custom menus as sidebar options, not the built-ins" — missing-test: `content_editor::menu_options` is not asserted.
- "ignores creating a category with a blank name" — missing-test: dropping a blank `new_categories` entry in `check_with` is untested.
- "cycles to the next active locale on change-locale" — n/a: a Livewire event. The ?locale editing is covered.
- "does not create a category when the locale changes" — n/a: Livewire `categorySearch` state.
- "switches to the locale that has a validation error on save" — n/a: client tab switching.
- "shows the sidebar menu picker with a link to the menus settings" — n/a: Flux markup.

