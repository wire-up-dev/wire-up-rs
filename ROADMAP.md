# Wire Up on Laravel Rust: port roadmap

Written 2026-12-02, updated 2026-12-08, against Wire Up v0.9.6 (PHP, Laravel 13, Livewire 4, Flux Pro) and the Laravel Rust first beta released 2026-12-01. The PHP app at `../wire-up` stays the product. This document is the brief for the Rust rewrite: what exists today, what the framework gives you, what you have to build, and in which order.

The port is two rewrites in one. The backend moves from PHP to Rust, and the admin moves from Livewire plus Flux to Inertia plus Vue. Nothing from Composer carries over. Treat the PHP codebase as the specification and the site bundle format as the compatibility contract.

## Fixed decisions

These were settled before writing this document. Change them only on purpose.

- Repo `wire-up-dev/wire-up-rs`, crate `wireup`, domain wireup.rs. The PHP repo keeps the bare `wire-up` name.
- Target version to port: v0.9.6. Features added to the PHP app after that date are out of scope until the port reaches parity with v0.9.6.
- App code is Rust on Laravel Rust. Admin is Inertia with Vue 3 and TypeScript (decided 2026-12-08; the framework ships React by default and its Inertia docs are React-only, but `@inertiajs/vue3` and `@inertiajs/vite` work unchanged). Public site is MiniJinja templates, not Inertia (see "Public site rendering" below).
- Admin components are our own Vue port of the Flux API in `resources/js/components/ui`, built on Reka UI headless primitives, Heroicons and Tailwind 4 (see "Admin component library" below). No third-party component kit; the look must match the PHP admin so owners can move between the two.
- Database: SQLite first (decided 2026-12-08; it is what most Wire Up installs run on and needs no server locally or in CI), PostgreSQL second, MySQL third. Both `database-sqlite` and `database-postgres` features are compiled in, so the driver is chosen by `DATABASE_URL`. Tests run on in-memory SQLite. The PHP app's CI tests MySQL 8.4 and PostgreSQL 17 on top of SQLite.
- Compatibility contract: the site bundle (`SiteBundle` format v1: `manifest.json` + `site.json` + media files) exported by the PHP app must import into the Rust app without conversion. That means identical table names, column names, JSON shapes for `blocks.content`, `record_types.fields`, `records.data`, `pages.metadata`, `settings.value` and `mediables.crop`. The bundle is also how a real site will move between the two apps, so it doubles as the end-to-end test.
- Secrets are not migrated. The PHP app encrypts secret settings with Laravel's `Crypt` (AES-256-CBC plus HMAC, base64 JSON envelope). Bundles exported without secrets are the import path, and owners re-enter API keys. Do not try to make the Rust decryptor byte-compatible.
- Signed image URLs (`/img/{options}/{path}`) do not need to stay byte-compatible with Laravel's signature. A ported site regenerates them on first render.
- No commits without an explicit go-ahead. One-line commit messages. No explanatory comments in code. Brand copy says "Wire Up" without a hyphen.

## What Wire Up is, in numbers

| Thing | Count in v0.9.6 |
| --- | --- |
| PHP and Blade source | ~75,000 lines (371 PHP files, 267 Blade views) |
| Migrations | 49 (frozen since v0.1.0, additive only, no `down()`) |
| Models | 26, no soft deletes anywhere |
| Enums | 16 (ContentStatus, BlockType, FieldType, ActivityEvent with 66 cases, ...) |
| Block types | 27 |
| Record field types | 20 |
| Admin routes | 104 |
| Settings tabs | 22 across 8 sections |
| Services | 75 classes in `app/Services` |
| Integrations | 15 (`app/Integrations`), 14 secret keys |
| MCP tools | 48, plus 1 resource and 1 prompt |
| Jobs | 7 |
| Notifications | 10 |
| Artisan commands | 20 |
| Test files | 361 (Pest), 100% line and type coverage enforced |

## What the framework gives you and what it does not

Verified against the Laravel Rust docs on 2026-12-02. "Documented" means the docs describe it; "missing" means the docs do not mention it or the page 404s. The framework is 0.x, so re-check each item when you reach it.

| Area | Status | Notes for the port |
| --- | --- | --- |
| Routing, route model binding, groups, domains, resource routes | Documented | `route!(handler)` instead of named routes. No runtime route registration, so the locale prefix must be a path parameter validated in middleware, not a per-locale route group as in PHP. |
| Middleware, trusted proxies, security headers, body limits | Documented | `LimitUploads` default 16 MB and 20 files; raise for media. |
| Validation, form requests, file uploads | Documented | No custom rule types; use `invalid!` for business checks. |
| Models, relationships, eager loading, JSON columns, events and hooks | Documented | Structs with `#[model]`, `create!`/`update!` macros, no `$fillable`, no cast system (types carry meaning), `Json<T>` for JSON columns, polymorphic relations exist. Bulk operations skip hooks. No soft deletes (not needed). |
| Migrations | Documented | Forward-only, no rollback, matches Wire Up's own policy. JSON column types are on a separate schema builder page, check it. |
| Database drivers | Documented | PostgreSQL, MySQL, MariaDB, SQLite via Cargo features. Raw SQL is not translated between engines. |
| Queues | Documented | database, redis, sqs, sync drivers; retries, backoff, delays, batching, debouncing, failed jobs. No unique-job feature; use a cache lock. |
| Scheduling | Documented | UTC only; `without_overlapping` and `on_one_runner` need database or redis cache. |
| Cache and atomic locks | Documented | memory, database, redis. No file store, no tags. Locks exist (needed for the update lock). |
| Sessions, cookies, CSRF | Partially documented | The sessions page 404s. `web` route group gives sessions and encrypted cookies. |
| Auth: login, registration, remember me, guards | Documented | Session guard plus custom request guards (use one for MCP bearer tokens). |
| Password reset, email verification | Documented | Both queued, tokens in cache, 60-minute expiry. |
| Authorization | Documented | Policies with `#[policy]`, `user.can(...)`, `before` hooks. No gate-by-string API, so Wire Up's `resource.action` ability strings become a custom `Authorizable` implementation. |
| Social login | Documented | Google, GitHub, Microsoft built in. Wire Up does not use social login; skip. |
| Two-factor TOTP, recovery codes | Missing | Build on a TOTP crate. Port Fortify's replay protection (cache the last accepted timestamp per code). |
| Passkeys / WebAuthn | Missing | Build on `webauthn-rs`. Keep the "passkey session satisfies the 2FA requirement" rule. |
| Rate limiting | Documented | Token bucket per user or IP, custom keys, manual `attempt`/`hit`/`clear`. Login throttling is hand-written (same as Wire Up today). |
| Hashing | Documented | Bcrypt only. PHP Wire Up also uses bcrypt, so imported users could keep passwords, but users are not in the bundle anyway. |
| Encryption | Documented | `Encrypted<T>` model fields, AES-256-CBC default, key rotation. Use it for secret settings and webhook secrets. |
| Signed and temporary signed URLs | Documented | Use for draft previews, image transforms, verification links. |
| Mail | Documented, with a gap | Resend and SES built in, failover, attachments, queued. No SMTP transport. Wire Up's mail card offers Gmail, SendGrid, Mailgun, Mandrill, Resend and custom SMTP, all over SMTP, so an SMTP `Transport` on `lettre` is required. No markdown mail. |
| Notifications | Documented | mail, SMS, Slack channels. No database channel (not used). Slack channel exists, Wire Up posts to incoming webhooks through an SSRF guard, keep that guard. |
| Events and listeners | Documented | Background listeners are in-memory and lost on crash; use queued listeners where PHP used `afterCommit` queued jobs. |
| HTTP client | Documented | Retries, streaming, SSE, multipart, fakes. Enough for Stripe webhooks verification, Pexels, GA4, newsletter providers, outgoing webhooks. |
| Filesystem | Documented | local, public, s3 disks; temporary URLs; `storage::fake`. 8 MiB limit on `get`, stream larger files. |
| Image processing | Missing | Build on the `image` crate plus a WebP encoder. HEIC needs libheif bindings; make it optional like Imagick is today. |
| Views | Documented | MiniJinja: extends, blocks, includes, macros as components, filters, fragments. No translation helper. Auto-escaped. |
| Inertia | Documented | React examples only; shared props, `useForm`, deferred and optional props, partial reloads, SSR, error pages. Vue and Svelte are mentioned but not documented. Vue verified working on 0.2.0 with the stock `vite` and `inertia_head` template helpers. |
| Localisation / translations | Built in the app | The framework has no i18n. `src/localization.rs`, the `set_locale` and `share_locale` middleware and the `t()` MiniJinja function cover it (Phase 1 step 4). |
| Logging and error handling | Documented | `tracing`, daily files, JSON format, Sentry via a tracing layer, custom error pages, `with_errors` hooks. |
| Console commands | Documented | `src/console`, `laravel <command>`. |
| Testing | Documented | `#[laravel::test]`, HTTP assertions, `assert_inertia`, `refresh_database` (PostgreSQL and MySQL), fakes for mail, queue, notifications, HTTP, storage, time travel. No browser testing; keep Playwright through Node for the few UI flows that need it. |
| Deployment | Documented | One release binary run from a folder with `public/`, `resources/views/`, `storage/`; migrations embedded; `SERVER_HOST`/`SERVER_PORT`; process manager plus one cron. |
| MCP server | Missing | Build on the official Rust MCP SDK (`rmcp`): stdio and streamable HTTP transports. |
| AI agent SDK | Missing | No equivalent of `laravel/ai`. Build a small agent loop over the provider HTTP APIs (Anthropic, OpenAI, Gemini, OpenRouter) with tool calling and streaming. |
| Stripe / billing | Missing | No Cashier. Build on `async-stripe` (checkout sessions, webhooks, refunds, billing portal, subscriptions). |
| Feature flags, workflows, "agent skills" per app | Documented | Not needed for the port. |

## Public site rendering

Decision: render the visitor site with MiniJinja on the server, with Alpine (or small vanilla scripts) for interactivity, exactly the split the PHP app has today between Blade and Alpine. Reasons: the guest page cache stores whole HTML responses, SEO needs server HTML without an SSR process, `Accept: text/markdown` and the `llms.txt` outputs are server-side, and the 27 block templates port almost line for line from Blade to Jinja.

The PHP site has five Livewire islands that need a replacement:

| Island | Replacement |
| --- | --- |
| `site.contact-form` | Plain form POST with server validation and a redirect back with errors and a success flash; progressive `fetch` enhancement optional. Keep honeypot, minimum fill time, rate limit, Turnstile. |
| `site.newsletter-signup` | Same pattern. |
| `site.record-collection` (load more) | Server-rendered pages; "load more" fetches a MiniJinja fragment (`fragment("results")`) and appends it. |
| `site.record-search` | GET form with `?q=`; fragment for live results. |
| `site.booking` (five-step wizard) | The one piece that justifies a Vue island. Mount a small Vue app into the block's container, talk to JSON endpoints for availability and submission. |

## Admin component library

The PHP admin uses Flux Pro. Nothing from it can be reused in Vue, so the admin gets a Vue component set with the same names, props and slots, so that the Blade admin views read as a specification for the Vue pages. Rules: one file per component in `resources/js/components/ui`, exported from its `index.ts`; Reka UI for anything with keyboard or focus behaviour; Heroicons through the generated `icons.ts` registry (`node scripts/generate-icons.mjs` after adding a name); `cn()` for class merging; theme tokens from `resources/css/app.css` (`accent`, `accent-foreground`, Inter, class-based dark mode). The `/ui` page is the gallery and the visual regression check.

Status against the Flux usage counted in the PHP admin on 2026-12-08:

| Flux component | Vue | Basis | Notes |
| --- | --- | --- | --- |
| button | done | native | variants outline, primary, filled, ghost, subtle, danger; sizes base, sm, xs; icon, loading, square, href via Inertia `Link`, tooltip |
| icon | done | Heroicons | outline, solid, mini, micro; 129 names registered |
| heading, subheading, text, link | done | native | |
| field, label, description, error | done | native | `badge` on label |
| input | done | native | viewable, clearable, copyable, icon, badge, error |
| textarea, select (native) | done | native | `SelectOption` renders a native `<option>` inside the default variant |
| checkbox, switch | done | Reka | boolean or array model; switch `align="left"` as used everywhere in the PHP admin |
| radio.group, radio | done | Reka | default and segmented variants (segmented is the PHP admin's default style) |
| badge | done | native | 18 colours, pill, sm, icon, `as="button"` |
| separator, spacer, card, callout, avatar | done | native | callout with heading, text, inline, actions slot |
| modal, modal.trigger, modal.close | done | Reka Dialog | name-based registry in `lib/modals.ts` mirrors `Flux::modal()->show()`; variants default, flyout (right, left, bottom), bare; `closable`, `dismissible` |
| dropdown, menu, menu.item, menu.separator, menu.radio.group, menu.radio, navmenu | done | Reka DropdownMenu | `#trigger` slot; danger variant; href items; `navmenu` is just `Menu` with `MenuItem` links |
| toast | done | own | `lib/toast.ts` store plus `ToastGroup`; also drains an Inertia shared `toast` prop, which replaces the 114 server-side `Flux::toast()` calls |
| tooltip | done | Reka Tooltip | |
| select (listbox, 61 uses), select.option, with search and multiple | done | Reka Combobox | `variant="listbox"` with `searchable`, `multiple`, `clearable`, `indicator="checkbox"`, option icons; the trigger label comes from a registry the options fill on mount, so the content stays mounted while closed |
| tabs, tab.group, tab.panel | done | Reka Tabs | default, segmented and pills variants, `scrollable`, icons; the first tab becomes active when the group has no model |
| table, table.columns, table.rows, sortable columns, pagination | done | native plus Inertia `Link` | sortable columns emit `sort`; `Pagination` takes the framework's paginator JSON as it is (`links`, `prev_page_url`, `next_page_url`) |
| sidebar, sidebar.header, sidebar.brand, sidebar.collapse, sidebar.toggle, sidebar.nav, sidebar.item, sidebar.group, header, navbar, navbar.item, main, profile | done | native | `lib/sidebar.ts` keeps the collapsed state in localStorage and the mobile drawer open state; `SidebarGroup` remembers its own open state under a `storage` key; `resources/js/layouts/AdminLayout.vue` composes the shell with a static navigation list until Phase 2 feeds it from shared props |
| breadcrumbs, breadcrumbs.item | done | native | chevron or slash separators, icons, Inertia links |
| command, command.input, command.items, command.item | done | Reka Listbox in a bare Modal | manual filtering, like the PHP `filter="manual"`; `components/admin/AdminSearch.vue` debounces the query and calls a `search` provider, which Phase 2 points at a JSON endpoint |
| editor (rich text) | done | Tiptap 3 (`@tiptap/vue-3`, starter-kit, text-align, `Placeholder` from `@tiptap/extensions`) | Flux toolbar string (`|` separator, `~` spacer), heading and align dropdowns, link, text colour (theme tokens or custom), the Wire Up `Badge` and `TextColor` marks ported from `editor.js`, paste cleaner, source view; `v-model` is the HTML string |
| pillbox (tags) | done | Reka TagsInput inside Combobox | `default` picks from options, `combobox` also creates a pill from typed text on Enter; pills show the option label, `max`, `empty` text; options share the select registry |
| date-picker, calendar | done | Reka DatePicker, DateRangePicker and Calendar with `@internationalized/date` | `mode="single"` or `"range"`, segmented field, the Flux preset names, `selectable-header` month and year selects, `with-today`, `clearable`, `months`, `min`/`max`; `v-model` is an ISO date string or `{ start, end }`; multi-month shows a joined heading |
| color picker | done | Reka Popover, native `<input type="color">` | hex text input with `#abc` expansion, the 24 Flux swatches by default or a custom list (`:swatches="false"` to hide), custom colour row, `clearable`, `copyable`, sizes base, sm, xs; `v-model` is a hex string or `null` |
| chart | done | own SVG | one `Chart` component instead of the Flux composable parts: `value`, `x`, `y`, `label`, `curve`, `area`, date formats; smooth line, area, y grid, x ticks, cursor and tooltip; colour and aspect come from `class`; the analytics page is the only user |
| accordion | done | Reka Accordion | `exclusive`, `transition` (keyframes on `--reka-accordion-content-height`), `variant="reverse"`; items take `expanded`, `disabled` and a `heading` shorthand |
| kanban, autocomplete, context menu | not needed | | the PHP admin does not use them |

## What ports and what does not

Ports as a specification, almost line for line:

- The schema: 49 migrations collapse into one forward-only migration set with identical table and column names, and the JSON column shapes stay byte-identical because the site bundle depends on them.
- Business rules in models, traits, actions and services: publishing, revisions, translations, redirects, media usage checks, the permission registry, the shop and booking state machines. Rewrite in Rust reading the PHP as the spec; the 361 PHP test files are the acceptance criteria.
- The 27 block templates and the public layouts, from Blade to MiniJinja; Alpine scripts move as they are.
- The site CSS theme tokens, `site.css` and the design presets.
- Mail templates, Markdown and `llms.txt` outputs, sitemap, feeds, structured data.

Ports with a rewrite of the UI layer only:

- Every admin page: the Livewire component becomes an Inertia handler plus a Vue page; form state moves to `useForm`; server toasts become the shared `toast` prop; `wire:sort` becomes a Vue drag-and-drop list; `@persist`ed modals become components mounted in the layout.
- The five Livewire islands on the public site, as the table above says.
- Queued jobs, scheduled commands and listeners, onto the framework's queue, scheduler and events.

Must be built because the framework has no equivalent:

- Two-factor auth, passkeys, image processing and the `/img` pipeline, SMTP mail, MCP server, the AI assistant loop, Stripe, localisation-aware 404s, session management pages. The crate table at the end lists the candidates.

Not ported, by decision:

- Flux Pro itself, Livewire-specific plumbing, Laravel `Crypt` and signed-URL byte compatibility, the PHP-only tooling. See "Deliberately not ported".

## Phases

Each phase has a gate. Do not start the next phase before the gate passes. Phases 1 and 2 are the foundation and are serial; after that, 3 to 5 touch different areas and could be parallel sessions if the schema is stable.

### Phase 0: project skeleton

- Done 2026-12-08: `laravel new --rust` scaffold switched to Vue 3 (`@inertiajs/vue3`, `@vitejs/plugin-vue`, vue-tsc), SQLite file in `storage/app`, served by Herd at https://wire-up-rs.test (Herd runs `laravel dev` itself for a parked Laravel for Rust app; Vite needs `detectTls` set to the site name), crate renamed to `wireup`, the first component batch and the `/ui` gallery, CI with fmt, clippy, tests on in-memory SQLite (no PostgreSQL job yet, despite what this line said until 2026-12-08), `types:check`, `check` and `build`.
- Crate layout: one application crate. Modules mirror the PHP app: `models`, `actions`, `services`, `http/handlers`, `http/middleware`, `jobs`, `console`, `mcp`, `ai`, `integrations`.
- CI on GitHub Actions: `cargo test` on in-memory SQLite now, PostgreSQL and MySQL service containers added once the schema exists (Phase 1); `cargo clippy -D warnings`; `cargo fmt --check`; `npm run build`; a coverage gate (`cargo-llvm-cov`) that starts at the real number and only moves up.
- Decide the ability-string authorization layer (see Phase 2) and the locale URL strategy (Phase 1) in code before writing handlers, since every handler depends on both.
- Gate: app boots, migrations run on all three databases, a smoke test passes in CI.

### Phase 1: content model and public site

Port in this order, each with tests:

1. Tables and models: `locales` (seed the 62 rows), `settings`, `users` and `roles` (minimal, for userstamps), `pages`, `record_types`, `records`, `blocks`, `translations`, `slugs`, `categories`, `categorizables`, `media`, `mediables`, `revisions`, `redirects`, `not_found_paths`. Keep every column name. Polymorphic `*_type` columns store the short aliases from `config/models.php` (`page`, `record`, `media`, ...), not type names.
   - Done 2026-12-08: 14 migrations in `database/migrations` collapse the PHP create and alter migrations for these tables (every column, index, unique and foreign key name as the PHP app has them after its last alter, including the restrict-on-delete locale and record type keys). `users` carries its full PHP column set already. The locales migration seeds the 62 rows itself, as the PHP one does, activating `APP_LOCALE` or `en`. The role presets wait for Phase 2. Models in `src/models` mirror the PHP ones (`Setting` for the `settings` table, `Mediable` for the pivot) with a factory each; `type` columns are `r#type` fields; the morph enums are `Blockable`, `Translatable`, `Sluggable`, `Revisionable`, `Categorizable` and `MediaOwner`, and `Categorizing` is the join row of `categorizables`. `ContentStatus` stores draft, published and private. JSON columns are `serde_json::Value` until step 2 gives them shapes. Checked on SQLite only so far (`tests/models.rs`); PostgreSQL and MySQL runs are still owed to the Phase 0 gate.
2. Model behaviours from the PHP traits: `HasTranslations` (translated attributes read and written through `translations` rows, with locale fallback), `HasSlugs` (per-locale slugs, `-N` suffixing, reserved slugs, unique retry), `HasBlocks` (ordered blocks, replace-list semantics, HTML sanitising on save), `HasMedia` (role, locale, crop, position on the pivot), `HasCategories`, `HasPublishing` (statuses draft, published, private; `scheduled` is never stored, it is `published` with a future `published_at`; `published_locales` in metadata), `HasRevisions` (key-sorted snapshot, sha256 dedupe, keep 50, baseline revision before first edit), `HasUserstamps`, `HasSeo` (noindex, members_only), `ClearsPageCache`.
   - Done 2026-12-08: the behaviours live in `src/models/behaviours` as traits (`HasTranslations`, `HasSlugs`, `HasPublishing`, `HasBlocks`, `HasMedia`, `HasCategories`, `HasRevisions`, `HasSeo`) over a shared `Content` trait that `Page` and `Record` implement; userstamps and the owned-row cascade run from `#[model(hooks)]` on both models, and `ClearsPageCache` is six model-event listeners that bump the `page-cache:version` counter (`src/services/page_cache.rs`, the rest of the cache is step 12). Translated texts are passed explicitly (`store_translations` on create writes every attribute for every active locale, `update_translations` only the given attributes), since Rust models have no `fill`. `BlockHtmlSanitizer` is ported on `lol_html` rather than `ammonia`: the PHP class is a deny-list that returns the input untouched when nothing is removed, and a streaming rewriter keeps those bytes while an allow-list sanitiser would re-serialise everything and change revision hashes. Interim pieces this step needed: `src/localization.rs` (current locale from a hidden context value, active locales from the `locales` table; step 4 grows it), the acting user for userstamps and revisions read from the hidden context key `auth.user_id` (Phase 2 auth sets it), `HasMedia::image` returns the source and the crop option string and the `/img` URL builder comes with the media work, `HasSeo::plain_text` strips tags from the block content strings until step 7 brings the per-type plain text, and the preview URL and OG image job of `HasPublishing` wait for their routes. Revision hashes are sha256 over serde_json's compact output, so they differ from the PHP app's for the same content and are only ever compared within one app. `order_by_translation` is a left join on a `select *` model query, which works because the model's columns come first. Tested in `tests/behaviours.rs` on SQLite.
3. Settings: one row per key, JSON value, loaded once and cached, `Encrypted<T>` for the 14 secret keys, the three kinds (secret, private, exported). Port `SettingsService` as a typed reader.
   - Done 2026-12-08: `src/services/settings.rs` is the store. It keeps the PHP rules: the `site-config` cache entry and the database both hold ciphertext, reads decrypt, an undecryptable secret reads as `""` and is reported, saving the same plaintext again counts as no change, `uncached` reads chosen keys without the cache, and every save flushes the cache entry and the page cache. The decrypted map is memoised per request with `#[laravel::once]` keyed by a version number in the hidden context that `set` and `flush` bump, so a save is visible later in the same request and queued jobs start fresh (this replaces PHP's refresh-before-each-job listener). Secrets use `crypt::encrypt_string` per key, not the `Encrypted<T>` column type, because one `value` column holds both secret and plain settings; the payload format is Laravel's, so values encrypted by the PHP app decrypt here under the same `APP_KEY`. `src/integrations` declares the 15 integrations' 42 settings with their kinds (14 secret); each integration's config mapping and admin hints come with that integration. `src/services/site_settings.rs` is the typed reader (`SiteSettings`): titles with locale fallback, brand name, contact email, flags and backup bounds, SMTP completeness, assistant guides, scripts and custom CSS, cookie consent text, social links in platform order and icon variant, the 35-currency table with region deduction and money formatting, menu normalising and grouping, the home page, interface translation locales, and logo, favicon, OG and auth images as transform requests. Left for their steps: theme colours, fonts, header heights, block spacing, auth layout and logos per surface (step 5), `menu` and `menuForDisplay` through `MenuResolver` (step 6), auth link options (Phase 2), `mailConfigured` and `mailLogo` (mail). The test environment pins an all-zero `APP_KEY` so encryption works in CI, which has no `.env`. Tested in `tests/settings.rs`.
4. Localisation: active and published locales, default locale unprefixed, other locales as the first path segment, RTL flag, `t()` MiniJinja function backed by `ui_translations`, the `UiStrings` catalogue (scan the Jinja templates instead of Blade).
   - Done 2026-12-08: `src/localization.rs` holds the PHP `LocalizationService` API. Active locales (code, name, endonym, regional, RTL) are cached under `site-locales` and memoised per request behind a hidden version counter; `Locale` create, update and delete flush them through `at_dispatch` listeners, and code that bulk-updates locales calls `flush_locales()` itself, as PHP's `UpdateActiveLocalesAction` does. A database error reads as no active locales, as in PHP. `localized_url` and `strip_default_locale` keep the query string and fragment. Routing differs from PHP's prefix group: a global middleware (`set_locale`) reads the first path segment before routing, sets the current locale and strips a non-default active locale from the URI, and answers a GET for the default locale's prefix with a 302 to the unprefixed URL and `Vary: Accept-Language`; it can't reflash the session the way `LocaleRedirect` does, because global middleware run before the session starts. The prefix is stripped for every route, so `/fr/admin` reaches the admin. A web middleware (`share_locale`) shares `locale`, `locale_dir` and the current locale's non-empty `ui_translations` lines with views. `t("key", name=value)` is a MiniJinja function that reads those shared lines, falls back to the key and applies Laravel's `:name`, `:Name`, `:NAME` replacements; Rust code calls `localization::t` and `t_with`. Mail views don't get request data, so mail renders will pass `ui_strings` themselves. `src/services/ui_strings.rs` scans `resources/views` for `t("...")` and `t('...')` into the PHP area groups (Account, Cart, Sign in, Site, Emails by view folder), de-duplicated in area order and sorted within a group, and memoises the scan for the life of the process since the templates ship with the release. The "Form messages" group is left out: Laravel for Rust's validation messages are English strings with no translation hook, so translating them waits for the visitor forms. The locale's `published` flag is unused, as in PHP. Tested in `tests/localization.rs` with fixture views in `tests/fixtures/views`.
5. Theme: `ThemeCss` (the `--wire-*` token CSS), the 10 presets, Google Fonts URL, dark-mode inline script with the `wireup-scheme` storage key, `site.css` with the `.wire-*` classes.
   - Done 2026-12-08: `src/theme` holds `config/theme.php` as typed constants (24 colour slots, the 10 presets with light and dark palettes, 50 fonts, the size, radius, border, container, spacing, layout tables and their defaults). `src/theme/data.rs` was generated from the PHP config by a one-off script so the values are verbatim; edit it by hand from now on. `src/services/theme_css.rs` ports `ThemeCss` (`css`, `google_fonts_url`, `for_style_tag`), and a test compares its output with the PHP class's for three settings sets, byte for byte. `SiteSettings` gains the theme readers step 3 left: `theme_colors`, `dark_theme_colors` (an unknown stored dark mode such as the old `midnight` key counts as on, as in PHP), `color`, `theme_toggle_enabled`, `font_for`, `pixel_setting`, `header_height`, `header_logo_height`, `block_space_top`, `block_spacing`, `auth_layout`, `logos_for_surface`. A custom palette comes out in key order, because `serde_json` maps are sorted, so custom colour declarations can be ordered differently from PHP's; the values are the same. `resources/views/site/theme.html` is the head partial (Google Fonts links, the token `<style>`, the `wireup-scheme` script, custom CSS), fed by `theme_css::head`; the layout in step 6 includes it. The script drops PHP's `livewire:navigated` listener. `resources/css/site.css` is a second Vite entry with the `.wire-*` classes, the marquee animation and the code-block styles, scanning only `resources/views/site`; `app.css` no longer scans that folder. Left out of `site.css`: the Flux import, the `.site-language-menu` and `.site-accordion` rules (they style Flux markup; the language picker comes in step 6 and the accordion block in step 7) and `[x-cloak]` (Alpine, which the Rust site doesn't use yet). Tested in `tests/theme.rs`, including the PHP preset checks (required slots, hex format, darker dark palettes, hero contrast).
6. Layout: header (4 layouts, sticky, transparent, theme toggle, language picker, cart icon, mobile menu), footer (4 layouts, social links, credit), sidebars from custom menus, `MenuResolver` (page, custom link, group heading, account item types; icons, badges), per-page layout options (hide header or footer, background, custom CSS, structured data).
   - Done 2026-12-08: `src/services/menu_resolver.rs` ports `MenuResolver`. It handles headings, custom links, pages (published in the current locale, linked by their localised slug), the `auth:login` and `auth:register` page options, and the account item (Account and Log out when signed in; Log in, and Sign up if registration is open, when signed out). It validates icons against the 68 menu icons and badge colours against the seven allowed ones, drops icon appearance without an SVG, and falls back to the default locale's items. `src/services/site_view.rs` builds what the layout renders: header, footer, sidebars, languages, body background and the theme head. `src/models/behaviours/layout.rs` normalises a page's `metadata.layout` (`resolved_layout` on `Content`). Templates in `resources/views/site` are `layout`, `page`, `header` (centered, split, minimal, default), `footer` (centered, columns, minimal, default), `head-scripts` and `components` (nav, navlist with scroll-spy, sidebar with collapse or toggle, language picker, theme toggle, social links, credit). Heroicons are a generated table in `src/icons/data.rs` (the 68 menu icons plus the few the layout uses), rendered by an `icon()` template function. The social icons are copied to `public/images/socials`. The site has no Alpine: `resources/js/site.ts` is a small script driven by data attributes. Drawers (mobile menu, sidebar toggle) are `<dialog>` elements, and the language picker is a `<details>` dropdown. `site::home` and `site::page` serve published pages at `/` and `/{slug}` and replace the scaffold's Welcome page. Differences from PHP: `<html>` carries `dir`. Image URLs are unsigned `/img/{options}/{source}` until Phase 4. Structured data is read but output with SEO in step 9, and hreflang alternates come in the same step. Left for later steps: the cart icon (Phase 7), the impersonation banner (Phase 2), and the cookie banner and its script (Phase 5); the footer's cookie settings link and the `<template data-consent>` wrappers are already in place. The account, login, register and logout links point at routes that Phase 2 builds. The record index route (step 8), staff previews and the unpublished notice (step 11) also come later. Tested in `tests/site_layout.rs`.
7. Blocks: all 27 block templates, `BlockType::defaultContent()` shapes verbatim, `BlockSchema` validation, `BlockHtmlSanitizer` allow-list, `BlockColor`, `BlockHeading`, `BlockMarkdown`. Media inside blocks is an inline snapshot (`MediaItem`), not a foreign key.
   - Done 2026-12-08: `src/blocks` holds `BlockType` (the 27 types with labels, icons, descriptions, anchors, the Buttons limit of 3, `default_content` and `default_item` as verbatim `json!` shapes with a fresh uuid per item, and `editor_title`), `color` (`BlockColor::safe` and `style`), `heading` (`BlockHeading`, on a small hand-written top-level HTML splitter, since no regex or DOM crate is in the tree) and `view`, which turns a page's blocks into what the templates read: wrapper spacing from the theme's block spacing (space-top on the first block, flush full-width heroes), anchors, and per block the page links, library alt texts and private sources it references, resolved before rendering because view data is plain JSON. `src/blocks/template.rs` registers the template functions that mirror the PHP views' helpers (`text` with locale fallback, `plain`, `field`, `items`, `image_url`, `image_srcset`, `image_alt`, `file_url`, `cta_url`, `heading`, `flag`, `number`, `whole_number`, `choice`, `video_player` for YouTube no-cookie, Vimeo and file sources, `location_map`, `team_socials`, `group_by`, `code_language`, and the `strip_tags` and `file_size` filters). Twenty of the 27 templates are in `resources/views/site/blocks`: spacer, divider, rich-text, text-image, hero, accordion, gallery, video, photo, buttons, audio, downloads, code, stats, pricing, team, location, testimonials, sponsors and feature-cards. The other seven wait for what they render: collection, search, breadcrumb and record-nav in step 8, contact-form and newsletter in Phase 5, booking in Phase 7. Until then they render an empty wrapper. Differences from PHP: the accordion is `<details>` with `name` for the one-open mode, without the open animation. The gallery lightbox, the carousels and code copy are plain scripts in `site.ts`. highlight.js (same languages and theme as PHP) is a separate `code.ts` entry that the layout loads only when a page has a code block. Team social links come out in a fixed order (email, website, then the platform order) because `serde_json` maps are sorted. File and image URLs are relative and unsigned until Phase 4. `BlockHtmlSanitizer` was done in step 2. `BlockSchema` (JSON-LD nodes from location, team, pricing, video, audio and gallery blocks) and `BlockMarkdown` move to step 9, where `SeoService` and `MarkdownForAgents` use them. Rendering reads the inline media snapshot; the `MediaItem` builder that writes it comes with the editors (Phase 3) and MCP (Phase 6). Template gotchas: the environment is semi-strict, so comparing a missing key fails the render; read raw values through `field()` or `choice()`. A `set` inside an included template leaks into the including one, so partials use their own variable names. Tested in `tests/blocks.rs`, including the PHP `BlockHeadingTest` cases and sweeps that render every type empty, with its defaults and with wrongly shaped content (lists where text is expected, maps instead of lists, keyless items).
8. Records on the public site: detail page with main and sidebar field placement, listing page at the type's prefix (12 per page), breadcrumbs, previous and next, the `collection` and `search` blocks with `RecordCollectionQuery` and `SiteSearchQuery`. The `breadcrumb`, `record-nav`, `collection` and `search` block templates come here (step 7 left them out).
   - Done 2026-12-08: `src/models/field_type.rs` holds the 20 field types and `FieldPlacement`. `RecordType` gains field lookup, placement (the stored choice, then relationships in main, then the PHP template table for product, event, project and team-member, then the default), labels with locale fallback, display and searchable fields and its translated display name. `src/models/record_fields.rs` ports the record field helpers: values, heading, excerpt, URL, field media, linked records in stored order, `has_field_content` and the primary image. Services: `RecordFieldText::column`, `Breadcrumbs`, `RecordNeighbourQuery` (published date then id, optionally within the record's categories), `RecordCollectionQuery` (latest, manual, category and related sources, admin-only types excluded), `SiteSearchQuery` (pages plus record types with a detail page, title, heading and searchable fields, members-only content hidden from guests), `media_urls` and `record_view`, which turns a record into its main and sidebar field views and a list of records into cards. `site::record` serves `/{prefix}/{slug}` for types with a detail page, and `/{slug}` falls back to the type's index (12 per page, newest first) when no page has that slug and the type has an index page. Block data for collection, search, breadcrumb and record-nav is resolved in Rust before rendering (`src/blocks/data.rs`), and their templates are in `resources/views/site/blocks`, with the record layout, field and card partials in `resources/views/site/records`. The gallery lightbox is now a shared include. Differences from PHP: the Livewire collection and search components are plain GET requests (`?page=`, `?search=`); infinite collections fetch the next page and append its cards from `site.ts`, and without JavaScript the "Load more" link just opens that page. Several paginated collections on one page share `page`, as in PHP. Pagination arrows read `t("Previous")` and `t("Next")`. Dates are formatted in English only, since Carbon's `translatedFormat` isn't ported. The email check for email fields is approximate (no validator crate). Numeric strings follow Rust parsing, so PHP `intval` quirks such as `"12abc"` reading as 12 are gone. Cards and field views query per record (no eager loading yet). Record gallery arrow keys work in the lightbox only. Staff previews, the unpublished notice and the members-only redirect are step 11; the buy box and purchasable state are Phase 7. The `Media` factory now makes `image` media, one of the PHP `MediaType` values, instead of `photo`. With the two-segment record route, a POST to `/en/probe` is a 405 rather than a 404. Tested in `tests/records.rs`, including a sweep that renders every field type in main and sidebar with wrongly shaped values.
9. SEO: `SeoService` (canonical, robots, description fallback, OG and Twitter tags, hreflang, JSON-LD graph with Organization, WebSite, WebPage, BreadcrumbList plus custom structured data), `sitemap.xml`, `robots.txt`, `llms.txt`, `llms-full.txt`, `MarkdownForAgents` middleware, and the `BlockSchema` and `BlockMarkdown` services they use (moved here from step 7).
   - Done 2026-12-08: `src/services/seo.rs` ports `SeoService`: robots (site noindex, page noindex, members-only, not live in the locale), canonical, description fallback (stored, then a 160-character excerpt, then the site description), the OG image (the content's `og_image` crop, then the default OG image), hreflang alternates with `x-default`, the JSON-LD graph (Organization, WebSite, WebPage, BreadcrumbList, the record and block nodes, then the owner's structured data), `sitemap.xml`, `llms.txt` and `llms-full.txt`. `resources/views/site/meta.html` is the head partial, and the header's language picker now gets the hreflang URLs. `RecordSchema`, `StructuredData`, `BlockSchema` (`src/blocks/schema.rs`), `BlockMarkdown` (`src/blocks/markdown.rs`) and `ContentMarkdown` are ported; `BlockReader` in `src/blocks/template.rs` gives Rust code the template helpers. `HasSeo::plain_text` now harvests only the prose fields in their PHP order, plus a record's overview, which step 2 had left reading every string. HTML to Markdown is a small hand-written converter (`src/services/html_markdown.rs`) instead of league/html-to-markdown, chosen over adding a crate; it gives the same output as the PHP library on a 26-case sample of editor HTML (escaping, emphasis, links and autolinks, nested and numbered lists, quotes, inline and fenced code, rules, line breaks), flattens tables to text, and decodes numeric and common named entities. Pages and records answer `Accept: text/markdown` from their handlers rather than a middleware, with `Vary: Accept` on both forms; members-only content is a 404 for guests, and the record index has no Markdown form, as in PHP. `robots.txt`, `sitemap.xml`, `llms.txt` and `llms-full.txt` are routes, the last three throttled to 30 a minute. Differences from PHP: generated OG cards are not ported, since `OgImageService` needs a headless browser, so pages without their own OG image use the default one. JSON-LD keys come out in alphabetical order because `serde_json` maps are sorted, and the prose harvest walks non-prose keys in that order too. The sitemap and hreflang home URL has a trailing slash (`https://site.test/`) while the canonical and JSON-LD ids use `https://site.test`. Event dates in JSON-LD parse `YYYY-MM-DD` with an optional time only. The Markdown labels (Phone, Email, Map, Watch video, Listen, Download, Website, Yes, No) go through `t()` but live in Rust code, so the UI strings scan doesn't list them for owners to translate yet. Image, file and link URLs in Markdown and JSON-LD are absolute. The sitemap and llms files aren't cached until the page cache lands in step 12. The block tests' `render` helper now reads only the `<body>`, since the head's description and JSON-LD repeat block text. Tested in `tests/seo.rs`.
10. Redirects: `ServeRedirects` global middleware with wildcards, hit counts, 404 logging, slug release on rename, `RedirectHomepageSlug`. `LocaleRedirect` is done in step 4, except for reflashing the session.
   - Done 2026-12-08: `src/services/redirects.rs` ports `RedirectService`, `SaveRedirectAction` and `RedirectMovedContentAction`: path, from, to and query normalization (sorted keys, RFC 3986), the public-path check with the same system segments, `localized_path`, matching (an exact `path?query` rule first, then the exact path carrying the visitor's query over unless the target has its own, then wildcards longest first with external rests encoded), hit counts, the 404 log, release and `release_prefix`, `save` and `problems` with the same English messages, and `live_paths`, `redirect_moved_content` and `redirect_moved_prefix` for the admin actions to call. Compiled rules are cached under `redirects` and forgotten after commit, by listeners on `Redirect` created, updated and deleted, and by `flush` after a mass delete. The global `serve_redirects` middleware runs before `set_locale`, so it sees the language prefix as PHP's global middleware does; it redirects GET and HEAD and logs GET responses with a 404 status. `upsert_slug` releases the slug's public path when a slug is created or its slug or base path changes, and `site::page` sends the home page's slug to the site root with a 301. Not-found paths unseen for 30 days are pruned by a daily scheduled callback rather than `model:prune`. Differences from PHP: the hit count and the 404 log are written before the response is sent rather than deferred. A 404 is logged by the response status, so any 404 counts, not only `NotFoundHttpException`. The 404 log increments first and inserts only when no row exists, retrying the increment on a unique violation, instead of one upsert. Repeated query keys keep the last value, and array keys such as `a[]` are not expanded as `http_build_query` would. The external URL check is a hand-written approximation of `FILTER_VALIDATE_URL` (ASCII host labels, optional port, printable ASCII after the host). `save` returns an `InvalidInput` error keyed `from` or `to`. Reflashing the session on the default-locale redirect is still open: `set_locale` runs before the session starts. Tested in `tests/redirects.rs`.
11. Themed error pages (403, 404, 500, 503) plus a static fallback, and the unpublished-content notice for staff and signed preview links; members-only content redirects guests to login.
   - Done 2026-12-08: the `themed_errors` web middleware re-renders HTML 403 and 404 responses as `resources/views/site/error.html`, which uses the site layout with the header only (no footer or sidebars) as the PHP `x-site.error-page` does. JSON and Inertia requests keep the framework's response, and so does any 404 the themed page fails to render. 500 and 503 are `resources/views/errors/{500,503}.html` over `errors/static.html`, a copy of the PHP static page that needs no database; the framework renders them itself, and the app name reaches them as the `app_name` template global. Staff (a role with `bypass` or any ability: `Role::can_access_admin`, `User::can_access_admin`) and requests with a valid signature see unpublished pages, the unpublished home page and unpublished records. They also see records of types without detail pages, with the amber notice from `x-site.unpublished-notice` ("This page is not published", "This record is not published", "This content type has no detail pages, so visitors cannot reach this"). `src/services/previews.rs` builds the 7-day signed preview links (`page_preview_url`, `record_preview_url`; the home page previews at `/`). Guests asking for members-only pages or records are redirected to `/login` with `url.intended` set to the full localized URL; Markdown requests for them are still a 404, and Markdown never shows unpublished content, even to staff. Differences from PHP: `set_locale` now rewrites the `OriginalUri` extension with the URI, so `request.path()` and `full_url()` no longer include the language prefix (the code that needs it re-adds it through `localization::url` and `localized_url`). A preview link is therefore signed over the unprefixed path, and a French link also opens the same slug in other languages. The error page titles and messages go through `t()` from Rust, so owners can override them, but the UI strings scan doesn't list them. `"Error"` is listed, as in PHP. The 404 page's header knows whether the visitor is signed in, so every web request reads the session user before running. `localization::split_url` now ends the origin at `?` or `#` too, which fixes `localized_url` for URLs such as `http://site.test?x=1`. The `eye-slash` mini icon joins `src/icons/data.rs`. `/login` itself comes with Phase 2. Tested in `tests/previews.rs`.
12. Guest page cache: same cacheability rules (GET, guest, only `page` query param, empty cart, no flash), version-counter invalidation, TTL shortened to the next scheduled publish, `X-Page-Cache` header.
   - Done 2026-12-08: `src/services/page_cache.rs` ports `PageCache`, and the `cache_public_pages` route middleware (`src/http/middleware/page_cache.rs`) wraps `/`, `/{slug}` and `/{record_type}/{slug}` as `CachePublicPages` does. A response is cached only when all of these hold: the `page_cache` setting is on, the request is a GET, the visitor is a guest, the only query parameter is `page` (1 to 50), and the session has no cart, flash data or errors. Signed preview links never qualify, since they carry `signature`. Entries are keyed by origin, localized path, page number and format (HTML or Markdown), and carry the cache version and a build stamp (crate version and the Vite manifest's modification time). They keep the body, `Content-Type` and `Vary`, and live for an hour, or until the next scheduled page or record publishes if that comes sooner. Only 200 responses are stored, and a page with a contact form, newsletter or booking block calls `page_cache::skip()` (from `page_content`), so it is never stored. Hits answer with `X-Page-Cache: hit`, and everything else that reaches the cache answers with `miss`, as in PHP. `remember_for_content` caches `sitemap.xml` (per locale), `llms.txt` and `llms-full.txt` for an hour under the current version, so any content or settings change refreshes them. The themed error page now keeps the original response's headers, apart from the content type and length, so a 404 keeps its `X-Page-Cache: miss`. Differences from PHP: the CSRF token swap (store a placeholder for the visitor's token and put the visitor's own token back on a hit) replaces Livewire's `forceAssetInjection`. Guest pages don't render a token today, so this only matters once forms land. `afterStockChange` waits for the shop in Phase 7, and the admin switch and clear button wait for Phase 3. Tested in `tests/page_cache.rs`.
13. Site bundle import (`SiteImporter`, `inspect` and `import`, re-sanitising HTML and SVG) and export (`SiteExporter`), bundle format v1 unchanged. Import runs as a queued job with a cache-backed state machine.

Gate: export wire-up.dev (or any of the six live sites) from the PHP app without secrets, import it into the Rust app, and compare the rendered HTML of every published page. Differences should be limited to asset hashes and signed URLs. Markdown output and sitemap must match exactly.

### Phase 2: authentication, roles, admin shell

- Login (email and password, remember me, 5 attempts per email and IP, lockout activity), registration behind `allow_registration`, forgot and reset password (two brokers: users at 60 minutes, invitations at 7 days), email verification (informational, no `verified` gate), logout redirect rule (staff to login, members to home), `LogOutInactiveUsers`, `TrackUserAccess`.
- Two-factor TOTP with confirm step, recovery codes (single use), replay protection, `require_two_factor` site setting, `RequireTwoFactor` middleware with the passkey-session exemption.
- Passkeys: registration (current password required), sign-in with 10 attempts per IP, `auth.passkey` session flag, activity entries.
- Roles: `roles` table with `key`, `abilities` JSON list, `bypass`, `is_protected`; the six presets (owner, admin, editor, author, member, developer); `PermissionRegistry` with dynamic `records.{type}.{action}` abilities; one global check (developer ability, bypass, `role.hasAbility`); `UserGuard` escalation rules (subset-of-own-abilities, last full-access user, developer-only management); impersonation of members with a session key and a banner.
- MCP access tokens: `wu_` prefix, sha256 hash, read/edit/full levels, expiry, last-used throttle. Build the request guard now, the server comes in Phase 6.
- Activity log: `activities` table, `ActivityEvent` enum (66 cases), `ActivityArea` filter, 180-day prune, and the activity settings tab (area, person and search filters).
- Users admin: index with active filter, enable and disable, invite modal that sends the invitation mail, edit page (photo, name, email, password, allow login, role, resend invite, log in as). Roles settings tab with the permission matrix from `PermissionRegistry`, custom roles, protected presets hidden or locked as today.
- Public member account page (`/account`): details, verify email, password, 2FA and passkeys, delete account, logout. Bookings and subscriptions sections are added in Phase 7.
- Admin shell in Inertia: layout with sidebar (badges for unread inbox, orders awaiting fulfilment, updates), header with the ⌘K command palette (pages, each record type, categories, bookings, users, go-to destinations), profile dropdown, settings navigation from `SettingsNavigation` (8 sections, conditional tabs), toasts, breadcrumbs, dirty-form warning on navigation, persisted media library and record library modals (empty shells at this phase), account pages (profile, password, security with 2FA, passkeys and tokens, appearance).
- Auth page layouts: simple, card, split, split-card, with side image.

Gate: a developer can sign in with 2FA or a passkey, invite a staff user, assign a role, and reach every settings tab as a placeholder page; abilities are enforced by tests on every admin route.

### Phase 3: admin editors

The largest frontend phase. Everything here is Vue on the component library above.

- Pages index and records index: search, status filter, dynamic filters and columns from field flags, sorting, pagination, bulk publish, unpublish, add to category, delete; duplicate modal; CSV export; filters kept in the URL.
- Block builder: ordered collapsible block cards with drag-and-drop (`vue-draggable-plus` on SortableJS), expand and collapse all, per-block menu (add above or below, duplicate, delete with confirm), anchor field with uniqueness, block picker with search and the "from another page" copy source, item lists with add, remove and reorder, per-item media, record picker for collection and booking blocks, contact form field builder with custom fields and reordering.
- Per-block settings forms for all 27 types, matching `components/admin/blocks/*`.
- Rich text: Tiptap through `@tiptap/vue-3` with the Wire Up marks (`Badge`, `TextColor` with theme tokens), heading, lists, alignment, links, paste cleaning, source view textarea.
- Translated fields: one editing locale at a time (`locale` URL param), locale badges, errors reveal the locale that has them.
- SEO panel (title, slug, description, OG image with desktop and mobile crops, noindex), layout panel, status and schedule, members-only, per-locale live switches, categories pillbox with inline create.
- Save model: explicit Update, concurrency check with a content hash (xxh128 over row, blocks, translations), revision on every save, history modal with restore-into-form and discard.
- Preview: cached snapshot rendered in the public layout inside an iframe with desktop, tablet and mobile widths; temporary signed draft links valid 7 days.
- Record fields: the 20 field types with `components/admin/fields/*` equivalents, main, sidebar and hidden placement, stock field for sellable types.
- Media library modal: upload with client-side analysis (dimensions, duration and thumbnail for audio and video, PDF first page via pdfjs, MD5 via spark-md5 for duplicate checks), drag-and-drop, private upload, search, type and usage filters, load more, shift-click range selection, select all shown, max selection, info panel, edit alt text and access, download, delete blocked while in use with usage labels, Pexels tab.
- Media selector field: attach, reorder, caption, crop modal (cropperjs 2, named variants with ratio, size, quality and format), remove.
- Record library modal and selector field.
- Redirects admin: redirects tab with wildcard rules, 301 or 302, hits and last used, add and edit modal, CSV import; not-found tab with one-click redirect creation.
- Categories, menus builder (per locale, drag-and-drop, four item types, appearance and badge options, custom-menu display options), content types builder (presets, reorderable types and fields, every field flag, "type in use" guard), translations tab with autosave on blur and progress, settings tabs: general, identity (with search and social previews), social, cookie consent (with preview), design (presets, 24 colour slots, fonts, sizes, header and footer options, logos, auth layout, custom CSS), developer-only structured data guard.

Gate: rebuild one of the six live sites from scratch through the Rust admin only, with no MCP, and export a bundle that imports cleanly into the PHP app.

### Phase 4: media pipeline

- Upload action: MD5 dedupe on `etag`, MIME allow-list per `MediaType`, extension from MIME, `media/{uuid}_{slug}.{ext}` naming, SVG sanitising (port the enshrined rule set on top of a Rust HTML sanitiser, there is no drop-in crate), HEIC to JPEG as an optional feature behind libheif, image dimensions, client thumbnails stored as files, private documents on the private disk, upload limit from a config cap.
- Disks: `media` (public or s3) and `private_media` (local), temporary URLs, private file route with `no-store`.
- Transforms: `/img/{options}/{path}` signed route, options `w`, `h` (cap 1920), `crop=W-H-X-Y`, `q`, `fm`; WebP default for raster sources; SVG passthrough with the sandbox CSP; GIF passthrough; disk cache keyed by sha256 of path and options with atomic writes and mtime-touch for LRU; 30-per-IP miss rate limit; 30-day immutable cache headers; `srcset()` helpers capped at crop or original width; prune command with a 512 MB cap.
- OG images: replace the Playwright screenshot with a pure-Rust renderer (`resvg` plus `fontdb` drawing the card as SVG) so servers need no Chromium. Same output path layout and the same serving rules (live in locale, not members-only, record has a detail page), fallback to a generated card when no image is uploaded.
- Usage guard: pivot rows, filename references inside `blocks.content`, `pages.metadata`, `records.metadata` and `settings.value`; delete refuses while in use and purges transform cache entries.
- Server import folder (`media_import_path`) for the `list-import-files` and `upload-media` tools and the `media:import` command, the only route for SVG, HEIC, video, audio and documents over MCP.
- Pexels search and import with attribution metadata. URL import through the SSRF guard (`PublicUrlGuard`: block private and reserved ranges, DNS pinning, byte cap, timeout).

Gate: the Phase 1 bundle import, now with media, renders every image through the transform route with crops applied, and the PHP app's `srcset` widths match.

### Phase 5: forms, inbox, mail and outbound integrations

- Mail: SMTP transport on `lettre` registered as a custom `Transport`, the mail integration card with its presets, test send; Resend over the built-in transport when chosen.
- Contact form and newsletter endpoints: submissions table, honeypot, minimum fill time, rate limits, Turnstile verification, notification to the block recipient or site contact (mail and Slack), auto-reply throttled per hour, newsletter push job to Mailchimp, Kit or Buttondown with double opt-in and retryable-failure logic. The `contact-form` and `newsletter` block templates come with them.
- Inbox admin: list with unread filter, CSV export, bulk read and delete, detail with newsletter retry.
- Outgoing webhooks: `webhooks` and `webhook_deliveries`, the 10 events, HMAC signature header set, 5 tries with the fixed backoff list, SSRF guard, admin CRUD with secret shown once, test ping, deliveries log and re-send.
- Error reports: `error_logs` upsert by fingerprint, reopen on recurrence, email and Slack with per-fingerprint and global hourly throttles, the developer-only error log UI with "copy for AI".
- Slack webhook channel, Turnstile, Google Maps key, Sentry via a tracing layer, the integrations page with cards and modals, `IntegrationTester` for each.
- Cookie consent banner with the `wireup-consent` storage key and consent-gated head and body scripts.

Gate: a contact form submission from the public site lands in the inbox, emails the owner, auto-replies, fires a signed webhook, and posts to Slack, all verified by tests with fakes and one real SMTP send.

### Phase 6: MCP server and AI assistant

This is the product's differentiator. Port it as thin adapters over the actions from Phases 1 to 5, exactly as the PHP tools are.

- Server on `rmcp`: stdio transport for local agents (`wireup mcp:start`), streamable HTTP at `/mcp` behind the token guard (feature toggle `remote_mcp_enabled`, HTTPS required in production, 20 auth failures per minute per IP, 120 requests per minute per token).
- The 48 tools, grouped: pages (9), content types (3), records (6), categories (2), media (6), Pexels (2), verification (`render-page`, `read-webpage`), redirects (3), settings (4), menus (3), translations (4), search and replace (2), orders (2, local only). Keep every tool name, argument name and error message; agents and the published docs depend on them.
- The `block-types` resource and the `replicate-site` prompt, and the server instructions text.
- Strict arguments: refuse unknown keys with the "takes: a (required), b" message. Hidden tools still resolve so callers get a clear refusal.
- Remote access levels (`read` for the 17 read tools, `full` for confirmable tools, `edit` otherwise), role-ability mapping per tool and argument, developer-only structured data, per-token tool list.
- `render-page` needs a headless browser; keep it optional and shell out to Playwright through Node when present, the same limitation as today.
- Revision source context (`agent`, `assistant`, `editor`, `system`).
- AI assistant: provider catalogue (Anthropic, OpenAI, Gemini, OpenRouter) with live model lists, a streaming agent loop with tool calling, the tool bridge (confirmation tools never execute and return `awaiting_confirmation`, draft-only tools strip `publish` and `status`, role-checked tools reuse the MCP ability mapping), built-in skills from `resources/skills/*/SKILL.md` plus owner-written guides (max 20), conversation storage in the two `agent_*` tables, SSE streaming to the Inertia chat panel with tool chips and approve or reject cards, 4,000-character prompt cap, 20 messages per minute.

Gate: Claude Code connected over stdio runs the `replicate-site` playbook against the Rust app end to end, and the same token-scoped tests the PHP app has (visible tool lists per level, refusals, strict args) pass.

### Phase 7: shop and bookings

- Stripe on `async-stripe`: integration card that creates the webhook endpoint through the API, checkout sessions with shipping countries and rates and Stripe Tax, webhook handling for the four checkout events, `charge.refunded`, and subscription and customer events, SCA payment page, billing portal link.
- Orders: `orders` and `order_items` in minor units, statuses, idempotent fulfil and reconcile, stock reservation and release, oversold flag, refund with optional restock, abandoned-order prune, reconcile command every 5 minutes, customer and owner notifications.
- Cart: session cart, quantity caps from stock, buy box with subscribe for recurring products.
- Admin: orders index with filters and CSV, order detail, fulfil, cancel, refund modal; shop settings tab.
- Bookings: availability engine (weekly hours, step, buffer, notice, cutoff, closed ranges), 5-minute claim cells with a unique `starts_at` to prevent double booking, paid bookings holding the slot while payment is pending, manage page by token with cancel and move, ICS for customers and the owner feed, reminders command, clash detection, admin index with add booking and blocked time, detail with move, bookings settings tab, owner and customer notifications.
- The booking Vue island on the public site, mounted by the `booking` block template.

Gate: a paid booking and a product order complete against Stripe test mode, webhooks reconcile them, refunds restock, and the PHP app's order and booking tests have Rust equivalents.

### Phase 8: operations

The deployment model changes here, and that is deliberate.

- Self-update: the PHP app pulls a signed git tag, runs Composer, installs prebuilt assets and migrates. The Rust app ships a release binary plus a `build.tar.gz` of frontend assets. Update flow: check GitHub releases for the newest tag, require a signed checksum (keep the `ssh-keygen -Y` signature scheme and `allowed_signers` so one release key serves both apps), download binary and assets, verify, snapshot the current binary and `public/build`, take a database dump, swap, run embedded migrations, restart under the process manager, write the version file, send the completion mail. Rollback on failure: restore the previous binary and assets, restore the dump. Same cache-backed state machine, same stalled detection, same server-wide `flock` so sites on one host update one at a time, same maintenance except-list for admin and Stripe paths. The update must run outside the request as a child process so it survives the binary swap.
- Installer: `wireup install` (locale, app key, SQLite file if chosen, migrate, storage link, assets, first admin), `wireup admin`.
- Backups: zip with database dump (`pg_dump`, `mysqldump`, SQLite `VACUUM INTO`), files, manifest; retention; before-update dumps; off-site copy to any S3-compatible bucket with path-style endpoints; fetch and restore commands; failure notifications; backups settings tab with polling.
- Scheduler: the same staggered minute (`crc32(base_path) % 60`), reconcile orders and booking reminders every 5 minutes, the daily prune set, backups at 03:MM, scheduler heartbeat for the health check. The `system` queue drained by the scheduler so long jobs need only a cron.
- Updates settings tab (check now, changelog, update now with progress polling, bring site back online, auto-update toggle), monitoring tab (Sentry, health: heartbeat, waiting jobs, failed jobs), developer tabs, export and import tab with queued import and polling.
- Bot blocking middleware equivalent to `laravel-bot-block` (probe patterns, IP and URI allow-lists, monitor key header).
- Visitor counter and the dashboard (health warnings, stat cards, panels).

Gate: install on a clean Ubuntu VM with systemd and nginx, update from one tagged release to the next with a deliberate migration failure that triggers rollback, restore a backup, and confirm the six-site cron pattern works with the server lock.

### Phase 9: parity audit and release

- Analytics tab on the GA4 Data API, help page, remaining settings.
- Walk the PHP test suite file by file (361 files) and confirm each behaviour has a Rust test or a written reason it does not apply.
- Coverage gate at 100% line coverage, matching the PHP project's rule.
- Release pipeline: tag, build binaries for Linux x86_64 and aarch64 and the assets tarball, draft release, local `release:sign` step, publish.
- Documentation on wireup.rs: install, update, differences from the PHP app.

## Known hard problems

Listed so the first session does not rediscover them.

- Locale-prefixed routing. PHP registers the route group with a runtime prefix from the request. Rust routes are static. Model the locale as an optional first segment, validate it against active locales in middleware, and give the default locale no prefix. Every `route!` call needs the locale injected.
- The ability-string gate. All authorization in Wire Up is `user.can("records.product.edit")` with dynamic keys, not typed policies. Implement `Authorizable` for `User` with a string-based method and keep policies for nothing else.
- MiniJinja has no translation function. `t()` must be registered as a function that reads the DB overrides layered on the English source, and `UiStrings` must scan `.html` templates for its catalogue.
- Blocks with HTML. `BlockHtmlSanitizer` allow-lists tags and attributes per field; port its rules exactly, since sanitised output is stored and compared by revision hash.
- SVG sanitising. No maintained Rust crate matches enshrined's rules. Write one on an HTML and XML sanitiser and test it against the PHP fixtures.
- HEIC conversion. Requires libheif. Keep it an optional Cargo feature and reject HEIC with a friendly message without it, like the PHP app does without Imagick.
- OG images and `render-page`. Both use headless Chromium today. OG cards can move to `resvg`. `render-page` cannot, keep it optional.
- SMTP. Not in the framework. `lettre` behind the `Transport` trait, with the six provider presets.
- Two-factor and passkeys. Both are packages in PHP. Budget real time for the WebAuthn flow, the fake authenticator for tests, and the options-in-session race the PHP app already fixed.
- No AI SDK. The assistant is an agent loop with streaming and tool calls over four provider APIs, plus skills loading. Scope it as a small library inside the crate.
- No Cashier. Subscriptions, customer sync and the billing portal are hand-built on `async-stripe`.
- Self-update becomes binary replacement. Simpler than git plus Composer, but it is a different operational story. The signing scheme can be shared with the PHP app.
- Unique jobs. The framework has no `ShouldBeUnique`; use cache locks with explicit release, and remember the stale-lock force-release the PHP app does with pid and host.
- `afterCommit` semantics. The PHP app dispatches jobs after commit everywhere that matters (OG generation, webhooks, newsletter). The Rust queue docs mention transactional dispatch; verify it covers nested transactions before relying on it.
- The page cache TTL depends on the next scheduled publish, and invalidation is a version counter so old entries are orphaned, not deleted. Keep both.
- Revisions hash a recursively key-sorted JSON snapshot. Serialise with sorted keys or the hashes will never match the PHP app's.
- Postgres sequences after import (`DatabaseSequences`) and the SQLite versus MySQL JSON `LIKE` case-folding in record search.
- Bundle import re-sanitises every block's HTML and every SVG. Do the same, since bundles come from outside.

## Deliberately not ported

- Anything Livewire- or Flux-specific: temp upload cleanup (`wireup:clean-temp`), `forceAssetInjection` in the page cache, `wire:navigate` rules, `@persist`.
- Route caching concerns. The PHP app runs `optimize --except=routes` because of the locale prefix. Not relevant.
- Nightwatch (PHP-only agent), Laravel Boost, Debugbar, Blaze, Rector, Pint. Rust equivalents are clippy, rustfmt and the Sentry tracing layer.
- Social login, even though the framework ships it. Wire Up has never offered it.
- Laravel's `Crypt` envelope compatibility and signed URL compatibility, per the fixed decisions.

## Crates to evaluate first

Candidates only. Check each on crates.io for maintenance and licence before depending on it.

| Need | Candidate |
| --- | --- |
| MCP server (stdio and HTTP) | `rmcp` (official Rust SDK) |
| Stripe | `async-stripe` |
| WebAuthn | `webauthn-rs` |
| TOTP | `totp-rs` |
| Image decoding and resizing | `image`, `fast_image_resize` |
| WebP encoding | `webp` or `image`'s encoder |
| HEIC (optional) | `libheif-rs` |
| SVG rendering for OG cards | `resvg`, `usvg`, `fontdb` |
| HTML sanitising | `lol_html` for the block deny-list (in use since 2026-12-08), a custom SVG rule set still to write |
| HTML to Markdown | `htmd` or `html2md` |
| SMTP | `lettre` |
| Zip and tar for bundles, backups and assets | `zip`, `tar`, `flate2` |
| Hashing for revisions and tokens | `sha2` (in use), `xxhash-rust`, `hmac` |
| Money | `rust_decimal` (minor-unit integers in the DB as today) |
| ICS files | `icalendar` |
| CSV export | `csv` |
| Markdown rendering (help, assistant output) | `pulldown-cmark` |
| S3 off-site backups | the framework's `s3` feature |

## How to use this document in the first session

1. Read the fixed decisions and Phase 0, then open the PHP repo read-only for the specification: `database/migrations`, `app/Models`, `app/Traits`, `app/Enums/BlockType.php`, `app/Services/SiteBundle.php`, `resources/views/components/site/blocks`.
2. Do Phase 0 and the first four items of Phase 1 before any frontend work.
3. Export a bundle from the PHP app early (`php artisan wireup:export`) and keep it as a fixture. It is the gate for Phase 1 and the regression test for everything after.
4. When the framework docs and this document disagree, the docs win; when the PHP code and this document disagree, the code wins. Update this file when that happens.
