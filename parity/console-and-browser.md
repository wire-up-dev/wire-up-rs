Totals: covered 62, missing-test 82, missing-feature 6, n/a 55, unsure 1

Note: wire-up-rs has no browser or Vue component tests (no Playwright, no vitest). A browser case is missing-test when the Vue or site JS implements it. It is covered only where a Rust HTTP test asserts the same server-side outcome.

### Browser/AccordionBlockTest.php (2 cases) — Rust: tests/blocks.rs
- Covered: 0
- "expands accordion items and hides the chevron in plus-minus mode" — missing-test: accordion.html renders `data-icon` and opens the first item, and site.css hides the chevron in plus-minus mode. `interactive_blocks_render_their_data_hooks` asserts only the `name` attribute and the `<details>` count.
- "keeps the chevron visible and themed when an item is open" — missing-test: the chevron CSS in site.css is untested.

### Browser/AdminSidebarTest.php (2 cases) — Rust: none
- Covered: 0
- "keeps the settings group open across admin navigations once it is expanded" — missing-test: `SidebarGroup.vue` remembers open or closed in localStorage; no test.
- "leaves the settings group closed across navigations once it is collapsed" — missing-test: same code, untested.

### Browser/BookingTest.php (1) — Rust: tests/booking_site.rs — Covered: 1
### Browser/BulkActionsTest.php (2) — Rust: tests/pages_admin.rs
- Covered: 1
- "selects a row and deselects it again by double-clicking it" — missing-test: `@dblclick` toggleRow in `Pages/Index.vue`.
### Browser/ContactFormTest.php (1) — Rust: tests/forms.rs — Covered: 1

### Browser/CookieConsentTest.php (3) — Rust: tests/site_layout.rs
- Covered: 0
- "runs the custom code only once the visitor accepts, and remembers it" — missing-test: the server holding code in `<template data-consent>` is tested. Running it on Accept and remembering the choice (`consent.ts`) is not.
- "keeps the custom code out when the visitor declines" — missing-test: the decline path in `consent.ts`.
- "reopens the banner from the footer so the visitor can change their mind" — missing-test: only the `data-cookie-settings` markup is asserted; the reopen handler is not.

### Browser/DashboardTest.php (2) — Rust: tests/dashboard.rs
- Covered: 1
- "keeps dark mode colours steady while moving to another admin screen" — n/a: the flash came from wire:navigate swapping the document; the Inertia shell stays mounted.
### Browser/ErrorLogTest.php (1) — Rust: tests/error_reports.rs (asserts `viewing.prompt`) — Covered: 1
### Browser/ImpersonationTest.php (1) — Rust: tests/impersonation.rs — Covered: 1
### Browser/InboxTest.php (1) — Rust: tests/inbox.rs — Covered: 1

### Browser/NavigationStylesTest.php (2) — Rust: none
- "opens the admin without the site styles after signing in" — n/a: wire:navigate head-merging bug; the Rust admin is a separate Inertia document.
- "drops a page's own styles when leaving it through the logo" — n/a: wire:navigate bug; Rust site links are full page loads.
### Browser/NewsletterSignupTest.php (1) — Rust: tests/forms.rs — Covered: 1

### Browser/PageCacheTest.php (1) — Rust: tests/page_cache.rs
- "keeps livewire working on a page served from the saved copy" — missing-test: the Livewire part is n/a. The equivalent risk is a form on a cached page posting a stale CSRF token. The `CSRF_PLACEHOLDER` swap in `src/services/page_cache.rs` handles it, but no test asserts it.

### Browser/PagesEditTest.php (19) — Rust: tests/page_editor.rs, tests/block_media.rs, tests/revision_history.rs
- Covered: 2 (per-item media saved; history restore)
- "shows the homepage badge and makes the slug readonly in the editor" — missing-test: `Pages/Edit.vue`.
- "derives the text-image block header title from the heading, not the body" — missing-test: `lib/blocks.ts`.
- "derives the location block header title from the heading" — missing-test: `lib/blocks.ts`.
- "toggles a raw HTML source view on rich text editors and round-trips edits" — missing-test: `ui/Editor.vue`.
- "registers an inline badge mark and applies chosen colours in the editor" — missing-test: `editor/marks.ts`.
- "gives every editor the same toolbar with links and badges" — missing-test: `Editor.vue`.
- "strips formatting from pasted content but keeps paragraphs, lists and links" — missing-test: `editor/paste.ts`.
- "reorders testimonial items with saved avatars then saves without errors" — n/a: wire:sort and morph crash bug; Vue uses vue-draggable-plus.
- "reorders feature cards with saved images then saves without errors" — n/a: same reason.
- "reorders sponsors with saved logos then saves without errors" — n/a: same reason.
- "renders and toggles collapsible accordion items in the editor" — missing-test: `BlockItems.vue`.
- "keeps block items collapsed on load and opens only a newly added one" — missing-test: `BlockItems.vue`.
- "locks page scroll while the preview overlay is open" — missing-test: `PreviewFrame.vue` toggles `overflow-hidden`.
- "propagates the admin dark appearance to the preview iframe" — missing-test: `?_scheme=` in `Edit.vue` and `site/theme.html`.
- "opens a rich-text block without a javascript error" — missing-test.
- "shows the rich-text alignment choice only for a narrow block" — missing-test: `blocks/RichText.vue`.
- "keeps a theme-token text colour through an editor round-trip" — missing-test: `data-color-token` in `marks.ts`.

### Browser/PasskeysTest.php (3) — Rust: tests/passkeys.rs — Covered: 3
### Browser/RecordFieldsTest.php (1) — Rust: tests/records_admin.rs — Covered: 1

### Browser/SettingsDesignTest.php (7) — Rust: tests/site_settings_admin.rs, tests/theme.rs
- Covered: 0
- "renders the cropped header logo in the live preview" — missing-test: `Settings/Design.vue` headerLogo.
- "preloads the preview web fonts so selections render" — missing-test: `fontLink('design-preview-fonts')`.
- "updates the preview live from a deferred property change without a server round-trip" — missing-test.
- "confines preview font selection to the preview and leaves the admin chrome untouched" — missing-test.
- "keeps exactly one header and footer variant visible when other fields change" — n/a: Livewire morph duplication bug.
- "previews the dark palette via the scheme toggle" — missing-test: `previewDark`.
- "hides the scheme toggle when dark mode is off" — missing-test: `v-if="form.theme_dark"`.

### Browser/SettingsGeneralTest.php (2) — Rust: tests/site_settings_admin.rs
- Covered: 1
- "lets the languages pillbox select multiple locales (appends rather than replaces)" — n/a: Flux pillbox bug. Saving several languages is covered on the server.

### Browser/SettingsIdentityTest.php (2) — Rust: tests/site_settings_admin.rs
- Covered: 1
- "switches to the failing locale and shows the error when a hidden locale title is missing" — missing-test: `revealErrors` in `Identity.vue`. Only the `title.en` error is tested.

### Browser/SettingsIntegrationsTest.php (3) — Rust: tests/app_integrations.rs
- Covered: 1 (Pexels)
- "saves a model name typed into the assistant model box" — n/a: Phase 6.
- "does not warn about unsaved custom code after closing an integration window without saving" — missing-test: `warnWhenDirty` applies only to the code form in `Integrations.vue`.

### Browser/SettingsMenusTest.php (10) — Rust: tests/menus_admin.rs
- Covered: 1 (custom menu saved with builtin false)
- "renders the menus screen and reactively shows an added item with no js errors" — missing-test: `addItem` in `Menus.vue`.
- "shows the page-picker placeholder for a new item instead of a phantom first page" — missing-test: `page_id: null` and the "Choose a page..." placeholder.
- "updates the item title live as the label is typed, before saving" — missing-test.
- "stays clean when only the edit-in locale is switched, but dirties on a real change" — missing-test: the locale is kept outside the form, plus `warnWhenDirty`.
- "opens a confirmation modal before removing a menu item" — missing-test.
- "reveals a hidden error by switching to its locale and expanding the item" — missing-test: `revealErrors`. The server error keys are covered.
- "keeps the menus sidebar item current after the editing locale changes" — n/a: Livewire re-render; in Vue the locale is a local ref.
- "keeps each item's field values matched to its row after a drag reorder" — n/a: wire:sort morph bug.
- "reorders header items through the wire:sort handler the way a real drag does" — n/a: wire:sort mechanics.

### Browser/SettingsShopTest.php (1) — Rust: tests/admin_orders.rs — Covered: 1

### Browser/SettingsSocialTest.php (3) — Rust: tests/site_settings_admin.rs
- Covered: 0
- "renders the social settings screen with all platform fields and no js errors" — missing-test: the platform labels exist only in `Social.vue`.
- "enables the open-in-a-new-tab arrow on a url that was already saved" — missing-test: `ui/Input.vue`.
- "keeps the open-in-a-new-tab arrow disabled until a url field holds a url" — missing-test: `ui/Input.vue`.

### Browser/SettingsUpdatesTest.php (6) — Rust: tests/updates.rs
- Covered: 2 (finished state shown; pending state right after Update now)
- "shows a note instead of an error box when the admin stops answering during an update" — unsure: `Updates.vue` has no such note, and I didn't verify how a restart gap appears during `usePoll`.
- "refreshes only the progress while an update runs, so settings the new version has not migrated yet are left alone" — missing-test: `usePoll` with `only` is untested.
- "shows the first lines of long release notes so Update now stays in view" — missing-test: `max-h-40` and "Show all changes".
- "shows short release notes in full, without a link" — missing-test: `v-if="overflowing"`.

### Browser/SiteChromeTest.php (3) — Rust: tests/site_layout.rs, tests/auth.rs
- Covered: 2
- "keeps the dark class across wire:navigate when the system prefers dark" — n/a: wire:navigate.
### Browser/SiteSidebarTest.php (1) — Rust: tests/site_layout.rs — Covered: 1
### Browser/TwoFactorTest.php (3) — Rust: tests/two_factor.rs, tests/admin_account.rs — Covered: 3

### Browser/WelcomeTest.php (1) — Rust: tests/welcome.rs
- "shows the welcome landing page without javascript errors" — missing-feature: PHP `database/migrations/2026_07_05_000000_seed_default_content.php` seeds the Welcome page as the homepage. Rust `database/seeders/mod.rs` seeds no pages, so `site::home` returns 404.

### Console/BackupDatabaseCommandTest.php (9) — Rust: tests/updater.rs, tests/backups.rs
- Covered: 0
- "prunes old backups beyond the retention limit" — missing-feature: `updater::install` writes a before-update dump each run and nothing prunes `db-backup-*` (`backups::prune` only removes automatic zips).
- The other 8 cases — n/a: `wireup:backup --name` is not ported (ROADMAP: the updater dumps the database itself), and the Rust build has no MySQL.

### Console/CheckForUpdatesCommandTest.php (9) — Rust: tests/updates.rs
- Covered: 2 (queues when enabled; nothing when disabled)
- "reports an available update" — missing-test: the command output is not asserted.
- "reports being up to date" — missing-test.
- "warns when no release tags exist" — missing-feature: Rust prints "Up to date."; there is no "No release tags found." warning.
- "queues an automatic update even when an earlier update job left its lock behind" — n/a: Laravel UniqueLock.
- "does not queue an automatic update while a manual update holds the lock" — missing-test: the `may_start` flock check.
- "does not queue an automatic update when up to date" — missing-test.
- "does not queue an automatic update while one is pending or failed" — missing-test: the `may_start` state check.

### Console/CleanTempUploadsCommandTest.php (11) — n/a ×11: `wireup:clean-temp` is listed as deliberately not ported.

### Console/CompleteUpdateCommandTest.php (4) — n/a ×4: `wireup:update:complete`, maintenance mode and the route cache are not ported (ROADMAP).

### Console/CreateAdminUserCommandTest.php (5) — Rust: tests/install.rs
- Covered: 2
- "creates an admin user holding the developer role on a fresh install" — missing-test: the interactive path.
- "retries the password if confirmation does not match" — missing-test.
- "prompts only for the details that were not passed as options" — missing-test.

### Console/ExportSiteCommandTest.php (8) — Rust: tests/site_bundle.rs
- Covered: 1
- "exports to a dated file in the transfer directory by default" — missing-test.
- "reports whether secrets are included" — missing-test.
- "warns about media files missing from disk" — missing-test.
- "reports media size in human units" — missing-test.
- "reports a bundle with no media as zero bytes" — missing-test.
- "reports kilobyte-sized media" — missing-test.
- "treats a blank path option as absent" — missing-test.
- All seven are implemented in `src/console/export_site.rs` (default path, secrets line, missing-media warning, `human_bytes`, blank-path filter); no test asserts the output.

### Console/ImportMediaCommandTest.php (7) — Rust: tests/media_import.rs
- Covered: 5
- "keeps importing the remaining files after one fails" — missing-test: the Rust test puts the missing file last, so it doesn't prove the loop continues.
- "reports a file it cannot convert without aborting the run" — missing-test.

### Console/ImportSiteCommandTest.php (9) — Rust: tests/site_bundle.rs
- Covered: 4
- "asks before replacing the site and stops when declined" — missing-test.
- "imports when the confirmation is accepted" — missing-test.
- "credits imported content to the given owner" — missing-test: `--owner` on the command (only the service is tested).
- "falls back to the first user when no owner is given" — missing-test.
- "shows the exported version as unknown when the bundle has none" — missing-test.

### Console/InstallCommandTest.php (13) — Rust: tests/install.rs
- Covered: 4 (decline outside production; writing, appending and rejecting the locale through the unit test)
- missing-test ×8, all implemented in `src/console/install.rs` but untested:
  - "runs every install step in order"
  - "installs the prebuilt frontend assets when the checkout is a release" (Rust skips npm when the manifest exists)
  - "generates the application key when it is missing"
  - "aborts when key generation fails"
  - "aborts when a step fails"
  - "creates the first admin user when none exists"
  - "skips the language prompt when running non-interactively"
  - "creates the sqlite database file when it is missing" (Rust creates the folder)
- "builds the frontend assets itself when GitHub cannot be reached during an install" — n/a: the Rust installer never downloads assets.

### Console/MakeActionCommandTest.php (3) — n/a ×3: PHP scaffolding tooling.
### Console/PruneAbandonedOrdersCommandTest.php (1) — Rust: tests/shop.rs — Covered: 1
### Console/PruneImageCacheCommandTest.php (2) — Rust: tests/images.rs — Covered: 2
### Console/PruneStaleDataCommandTest.php (3) — n/a ×3: not ported per ROADMAP (assistant is Phase 6; the framework prunes cache rows). Failed-job pruning is covered in tests/schedule.rs.
### Console/ReconcileOrdersCommandTest.php (3) — Rust: tests/shop.rs — Covered: 3

### Console/RestoreDatabaseBackupCommandTest.php (6) — Rust: tests/backups.rs
- Covered: 3
- "clears the database before loading a mysql or postgres backup into it" — missing-test: the PostgreSQL drop-and-load in `backups::load_database`; ROADMAP says it's untested.
- "leaves the database alone when the database client is missing" — missing-test: the psql-missing error.
- "does not load the backup when the database cannot be cleared" — n/a: Rust clears and loads in one `psql --single-transaction` run.

### Console/UpdateCommandTest.php (28) — Rust: tests/updater.rs, tests/updates.rs
- Covered: 8
- "updates to the latest release" — missing-test: the no-`--tag` path.
- "reruns the update on the same version when forced" — missing-test: `--force`.
- "fails when no release tag exists" — missing-feature: Rust exits 0 with "Already up to date.", even when GitHub can't be reached.
- "brings the site back up without touching the code when the database backup fails" — missing-test: the dump-failure path.
- "stops before maintenance mode when the prebuilt assets fail verification" — missing-test: the checksum mismatch.
- "refuses a trusted tag that was signed for another release" — missing-test: the tag is part of `signed_message`, but no test signs one tag and installs another.
- "does not call a long update stalled while it still holds the lock" — missing-feature: `updates::state` marks a running update stalled after 30 minutes regardless of the lock.
- "stops before maintenance mode when the server is nearly out of disk space" — missing-test: the 500 MB check.
- "rolls back when a step runs out of time instead of stopping half way" — missing-feature: `run_quiet` (migrate) has no timeout.
- "stops before maintenance mode when GitHub cannot be reached to check the release files" — missing-test.
- n/a ×10, because the Rust updater swaps a binary with no maintenance mode, git, composer, Node build, version file or child-process dump, and uses a kernel flock:
  - "clears the cached configuration before the new files arrive, so the admin never mixes them"
  - "records the failure when the new version cannot finish the update"
  - "keeps the failure the new version recorded while finishing the update"
  - "leaves the site in maintenance mode when rolling back fails"
  - "does not start when the current commit cannot be read"
  - "stops before maintenance mode when the release has to be built and Node.js is missing"
  - "finds composer and git in the usual places when started by cron"
  - "rolls back when the new version cannot be recorded, instead of offering the same update every day"
  - "gives backing up and restoring the database long enough to finish"
  - "takes over the lock from an update that was killed part way"
