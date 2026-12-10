Totals: covered 254, missing-test 189, missing-feature 6, n/a 48, unsure 1

### Feature/Admin/PagesIndexTest.php (24 cases) — Rust: tests/pages_admin.rs, tests/admin_routes.rs
- Covered: 14
- "can sort pages by updated_at" — missing-test: `pages::index` handles `sort=updated_at`, but no test uses that sort.
- "validates title when adding new page" — missing-test: `NewPage` has `max_length(255)`, but the test only checks an empty title.
- "hides translations column when only one locale is active" — missing-test: `content_list::locale_options` returns `[]`, but no test asserts the `locales` prop.
- "shows languages column when multiple locales are configured" — missing-test: `locale_options` builds the list, but no test asserts it.
- "lists the active locales as badges in the languages column" — missing-test: neither `published_locales` nor `locales` is asserted.
- "flags the homepage in the pages list" — missing-test: `is_home` is sent but not asserted (only `deletable` is).
- "returns to the first page when the search or status changes" — n/a: handled client-side in Pages/Index.vue `visit()`.
- "unpublishes the selected pages, scheduled ones included" — missing-test: no test covers a scheduled page or checks that `published_at` is cleared.
- "adds the selected pages to a category without touching their status" — missing-test: the existing test does not assert that the status is unchanged.
- "clears the selection when the search, the filter or the page changes" — n/a: Vue state in `useSelection`.

### Feature/Admin/RecordLibraryTest.php (7 cases) — Rust: tests/record_library.rs
- Covered: 4
- "filters records by title and searchable fields" — missing-test: the test only searches a field value, never a title.
- "toggles selection and respects the maximum" — n/a: client-side in RecordLibrary.vue.
- "dispatches the ordered selection as strings on insert and closes" — n/a: client-side. String ids and the ordered lookup are asserted.

### Feature/Admin/RecordPickerTest.php (4 cases) — Rust: none
- Covered: 0
- "normalizes its initial value to strings" — n/a: Livewire glue between components. Collection.vue binds `recordIds` directly.
- "dispatches a block-records-updated event keyed by block when its value changes" — n/a: Livewire event. Vue uses v-model.
- "writes selected record ids into the matching block content" — n/a: Livewire `syncBlockRecords`. Collection.vue writes `content.recordIds` itself.
- "ignores a records update for an unknown block" — n/a: Livewire event routing.

### Feature/Admin/RecordSelectorTest.php (9 cases) — Rust: tests/record_library.rs
- Covered: 1
- "normalizes ids to a unique list of strings on mount" — n/a: component state.
- "opens the library with its own target and current selection" — n/a: Vue `selectRecords()`.
- "accepts a selection addressed to its own target only" — n/a: Livewire event targeting.
- "caps an incoming selection at its maximum" — n/a: Vue `slice(0, max)`.
- "removes a record from the selection" — n/a: Vue `remove()`.
- "reorders records within the selection" — n/a: VueDraggable.
- "shows the select-type call to action when nothing is picked" — n/a: Vue `buttonLabel`. The type name in the JSON is asserted.
- "ignores records that belong to a different type" — missing-test: the `ids=` lookup filters by `record_type_id`, but the test never passes a record of another type.

### Feature/Admin/RecordTypesTest.php (23 cases) — Rust: tests/content_types_admin.rs, tests/admin_routes.rs
- Covered: 12
- "adds preset and custom rows in memory without persisting" — n/a: Vue editor state. The `presets` prop is asserted.
- "rejects reserved and duplicate URL prefixes on update" — missing-test: the duplicate check against a saved type's prefix is untested.
- "adds, removes and reorders fields" — n/a: Vue editor state.
- "persists reordered positions on update" — missing-test: no test reorders existing types.
- "allows a URL prefix that matches an existing page slug" — missing-test: `check()` ignores page slugs, but no test checks it.
- "starts the product preset as sellable and a custom type as not" — missing-test: `presets.0.sellable` is not asserted.
- "shows where each field sits on the record page and saves a new placement" — missing-test: saving a changed placement is not asserted.
- "rejects a placement that is not main, sidebar or hidden" — missing-test: `check()` has the error, but nothing tests it.
- "starts preset fields where the preset puts them" — missing-test: preset placements are not asserted.
- "adds the booking fields when a type takes bookings, and keeps selling and booking apart" — missing-test: `with_bookable_fields` and the bookable-over-sellable rule are untested.
- "never lets a type be bookable and sellable, or bookable while kept off the site" — missing-test: `Attributes::settled` and the handler enforce it, but nothing tests it.

### Feature/Admin/RecordsEditTest.php (36 cases) — Rust: tests/records_admin.rs, tests/editor_media.rs, tests/block_builder.rs, tests/admin_routes.rs, tests/revision_history.rs
- Covered: 12
- "keeps the editing language from the address and ignores one that is not active" — missing-test: the shared `requested_locale` is tested for pages only.
- "returns 404 when the record does not belong to the type" — missing-test: asserted for DELETE, not for GET edit.
- "populates the form on mount" — missing-test: form.title and form.status are not asserted.
- "can update the record title, status, slug and custom data" — missing-test: only a draft save with data is asserted.
- "rejects a slug containing a slash or invalid characters" — missing-test: `check_slug` is tested for pages only.
- "prefills empty SEO title and description from content fields on save" — missing-test: the description prefill is not asserted.
- "does not overwrite a manually entered SEO title" — missing-test: untested.
- "namespaces the slug under the type prefix" — missing-test: the slug `base_path` after an editor save is not asserted.
- "shows the record type slug prefix on the web address field" — missing-test: the `record_type.slug_prefix` prop is not asserted.
- "loads the record existing categories on mount" — missing-test: tested for pages only.
- "syncs selected categories on save" — missing-test: `sync_categories` is tested for pages only.
- "creates a category on the fly and attaches it on save" — missing-test: tested for pages only.
- "saves layout overrides for the record page" — missing-test: tested for pages only.
- "keeps existing record metadata when saving a layout" — missing-test: untested.
- "offers a shareable draft link from the preview bar while the record is unpublished" — missing-test: `draft_links` is tested for pages only.
- "duplicates a record block directly below the one it copied" — missing-test: client-side in BlockBuilder.vue and lib/blocks.ts, and untested.
- "stops tracking stock when the field is emptied" — missing-test: `check_stock` returning None is not asserted.
- "ignores stock on a type that is not sellable" — missing-test: the sellable guard in `records::update` is not asserted.
- "puts the stock box beside the sku" — missing-test: Vue-only placement, untested.
- "checks the edit and category abilities again on every save" — missing-test: the categories.create refusal is tested for pages only.
- "asks for a service length in minutes with a min suffix" — missing-test: the "minutes" flag is not asserted.
- "does not save over a record that changed after it was opened" — missing-test: the version check is tested for pages only.
- "keeps a single-image selection when the value is normalized to a one-item list" — n/a: Livewire media-selector internals. Media saves are covered in editor_media.rs.
- "keeps a new record block under the same id across later saves" — n/a: Livewire openAfterSave state.

### Feature/Admin/RecordsIndexTest.php (31 cases) — Rust: tests/records_admin.rs, tests/admin_routes.rs
- Covered: 18
- "shows a thumbnail in the title cell when the type has an image field" — missing-test: `thumbnail` via `primary_image` is untested.
- "does not render thumbnails for a type without an image field" — missing-test: untested.
- "only shows records belonging to the type" — missing-test: no listing test has a second type.
- "can search records by title" — missing-test: only an SKU search is tested.
- "can sort records by title" — missing-test: only an SKU sort is tested.
- "validates the title when adding a record" — missing-test: no empty-title post to `records::store`.
- "offers a filter menu for filterable boolean and select fields only" — missing-test: no fixture has a filterable text field.
- "combines a field filter with the status filter and search" — missing-test: untested.
- "filters records by a translatable select field in the active locale" — missing-test: `field_path` handles it, but nothing tests it.
- "returns to the first page when a filter or search changes" — n/a: client-side `params()`.
- "shows each active filter as a removable chip and clears them all at once" — n/a: Vue chips. The `filters.f` echo is asserted.
- "publishes and unpublishes only the selected records of this type" — missing-test: the publish branch and its count are not asserted.
- "leaves the publishing columns out of an admin-only type export" — missing-test: the `records::export` branch is untested.

### Feature/Admin/RedirectsScreenTest.php (13 cases) — Rust: tests/redirects_admin.rs, tests/redirects.rs, tests/admin_routes.rs
- Covered: 10
- "lists redirects with their type and use, linked from the sidebar just above settings" — missing-test: neither hits, the Permanent/Temporary label nor the sidebar position is asserted.
- "says how redirects appear when there are none yet" — missing-test: the empty-state text is Vue-only.
- "refuses a csv with more redirects than one import takes" — missing-test: `MAX_IMPORT_ROWS` 5000 is untested.

### Feature/Admin/RevisionHistoryTest.php (9 cases) — Rust: tests/revision_history.rs
- Covered: 7
- "says when a page has no saved versions yet" — missing-test: the empty list is asserted, but the text is Vue-only.
- "keeps the editing language when sending the editor to an older version" — missing-test: client-side `editUrl()`, untested.

### Feature/Admin/SearchPaletteTest.php (14 cases) — Rust: tests/admin_shell.rs, tests/admin_bookings.rs, tests/admin_orders.rs
- Covered: 6
- "groups records under the name of their content type" — missing-test: no test searches records.
- "finds categories and users" — missing-feature: PHP has a Categories results group, and Rust `admin_search.rs` only has a "Go to" link. The ROADMAP lists this as not done.
- "says nothing was found when nothing matches" — missing-test: untested.
- "leaves bookings out until they are in use, and away from roles without access" — missing-test: asserted for the sidebar, not for search.
- "leaves the inbox out until the site has a form or a message" — missing-test: asserted for the sidebar, not for search.
- "only offers analytics once reports are configured" — missing-test: not asserted in search.
- "puts the palette and its shortcut in the admin header" — n/a: Livewire/Alpine markup and @persist.
- "forgets the term once the palette closes" — n/a: component state.

### Feature/Admin/SettingsCookieConsentTest.php (8 cases) — Rust: tests/site_settings_admin.rs, tests/admin_routes.rs
- Covered: 4
- "opens the cookie consent screen from the site settings tabs" — missing-test: the Site tabs link is not asserted.
- "starts switched off with the default wording filled in for each language" — missing-test: only English defaults are asserted.
- "loads the saved wording back into the form" — missing-test: untested.
- "cycles through the active languages and keeps the one from the address" — missing-feature: `cookie_consent::edit` never reads `?locale=`.

### Feature/Admin/SettingsDesignTest.php (59 cases) — Rust: tests/site_settings_admin.rs, tests/theme.rs, tests/admin_routes.rs
- Covered: 27
- "keeps the custom palette when switching to a preset and back" — n/a: Vue-only state.
- 31 missing-test. `design::edit`, `design::update` and `check_palette` implement all of these, but only `radius`, `header_layout`, `header_sticky`, `logo_header`, the default `theme_dark` and the footer credit URL are asserted:
  - "hydrates a preset palette from settings on mount"
  - "restores a saved custom palette on mount even while a preset is active"
  - "persists a preset choice without storing the palette"
  - "persists the border width and custom button border colours"
  - "rejects an unknown border width"
  - "persists the auth layout and image side"
  - "rejects an unknown auth layout"
  - "rejects an unknown auth image side"
  - "validates the theme is a known preset or custom"
  - "validates fonts, sizes, radius and container are known keys"
  - "hydrates header and footer layouts from settings on mount"
  - "persists header and footer layout"
  - "persists the header logo and navigation sizes"
  - "validates the header logo, navigation size and hover are known values"
  - "hydrates header transparent and sticky flags from settings on mount"
  - "persists header transparent, sticky, and footer transparent"
  - "hydrates and saves the footer credit"
  - "validates header and footer layout are known keys"
  - "stores the header and footer logo items on update"
  - "persists the header theme toggle flag"
  - "stores the dark-mode header and footer logo items on update"
  - "leaves dark mode on by default and stores the switch"
  - "reads an older install that stored a preset key as dark mode being on"
  - "persists custom dark mode colors alongside a custom theme"
  - "validates custom dark colors are complete"
  - "hydrates the stored dark palette on mount"
  - "prefills the dark palette from the chosen theme when unset"
  - "resolves an empty palette when no theme is set"
  - "resolves an empty palette when custom colours are malformed"
  - "emits radius and font declarations from settings"
  - "persists the content width and emits the container token"

### Feature/Admin/SettingsGeneralTest.php (20 cases) — Rust: tests/site_settings_admin.rs, tests/admin_routes.rs, tests/settings.rs
- Covered: 14
- "persists the selected active languages" — missing-test: deactivating a language is untested.
- "rejects an unknown locale code" — missing-test: untested.
- "invalidates the site-locales cache so the active set reflects the change" — missing-test: the test flushes the cache itself before asserting.
- "hydrates the communication email on mount" — missing-test: `form.contact_email` is not asserted.
- "hydrates the deduced currency on mount" — missing-test: `form.currency` is not asserted.
- "defaults the homepage to the seeded home page on mount" — missing-test: `form.home_page_id` is not asserted.

### Feature/Admin/SettingsIdentityTest.php (19 cases) — Rust: tests/site_settings_admin.rs, tests/admin_routes.rs, tests/settings.rs
- Covered: 10
- "can render the identity settings screen" — missing-test: the Inter font link is not asserted.
- "starts with empty identity fields when nothing is saved" — missing-test: untested.
- "keeps the locale from the query string instead of resetting to the default" — missing-feature: `identity::edit` never reads `?locale=`.
- "cycles to the next active locale on the change-locale event" — n/a: client-side `switchLocale`.
- "persists the default share image on update" — missing-test: only a null image is asserted.
- "persists title and tagline on update" — missing-test: a non-empty tagline is not asserted.
- "hydrates the discourage-search-engines toggle from the saved value" — missing-test: `form.noindex` is not asserted.
- "switches the editing locale to the one carrying a validation error" — missing-test: there is no second-locale error test.
- "validates the title maximum length" — missing-test: the 120-character limit is untested.

### Feature/Admin/SettingsIntegrationsTest.php (11 cases) — Rust: tests/app_integrations.rs, tests/mail.rs, tests/analytics.rs, tests/stripe.rs, tests/admin_routes.rs, tests/site_layout.rs
- Covered: 8
- "keeps the saved secret when its field is left blank" — missing-test: the Slack, google-maps and turnstile blank-field paths are untested. The assistant row is Phase 6.
- "tests the saved credentials when the secret field is left blank" — missing-test: blank-secret `/slack/test` and `/mail/test` are untested.
- "omits the custom code wrappers when nothing is configured" — missing-test: the empty head/body scripts guards are not asserted.

### Feature/Admin/SettingsMenusTest.php (40 cases) — Rust: tests/menus_admin.rs, tests/admin_routes.rs
- Covered: 17
- "keeps the locale from the query string instead of resetting to the default" — missing-feature: `menus::edit` never reads `?locale=`.
- "falls back to the default locale when the query string locale is not active" — missing-test: the `locale` prop is not asserted.
- "requires an icon name when the appearance is icon" — missing-test: the `check_item` error is untested.
- "does not allow the icon appearance on the footer menu" — missing-test: untested.
- "persists a group heading item in a custom menu" — missing-test: the stored type and label are not asserted.
- "strips ui-only keys when saving" — missing-test: the `clean_item` whitelist is untested.
- "validates type, appearance and target are known values" — missing-test: untested.
- "accepts anchor and path links for a custom link" — missing-test: only "/docs" is tested.
- "rejects a url that is not a link, path or anchor" — missing-test: "/foo bar" and "javascript:" are not tested.
- "requires an existing page when the item type is page" — missing-test: the numeric missing-id branch is untested.
- "persists an icon and badge for a menu item" — missing-test: `icon` and `badge` are not asserted.
- "rejects an icon that is not in the allow-list" — missing-test: the `MENU_ICONS` check is untested.
- n/a, client-side Vue state, modals or draggable:
  - "cycles to the next active locale on the change-locale event"
  - "adds a header menu item to the current locale"
  - "keeps menus separate per language"
  - "adds a custom menu with its own items for each active locale"
  - "deletes a custom menu once confirmed but leaves built-ins intact"
  - "ignores a request to delete a built-in menu"
  - "confirms before removing a menu item"
  - "removes a menu item from the current locale once confirmed"
  - "switches to the errored locale and expands the offending item on save"
  - "stays on the current locale when it already shows an error"
  - "reorders header menu items via the drag handle"

### Feature/Admin/SettingsNavigationTest.php (5 cases) — Rust: tests/admin_shell.rs, tests/admin_routes.rs
- Covered: 1
- "shows the tabs of the current section, with the open screen selected" — missing-test: the tab list is not asserted.
- "hides the sections and tabs a person cannot use" — missing-test: the settings-only role and the Shop tab once Stripe is configured are not asserted. The AI tab is Phase 6.
- "has no current section outside the settings" — missing-test: Vue-only in AdminLayout.vue.
- "keeps track of the open screen while Livewire updates the page" — n/a: Livewire request mechanics.

### Feature/Admin/SettingsRolesTest.php (13 cases) — Rust: tests/roles_admin.rs, tests/roles.rs
- Covered: 8
- "updates an editable role but leaves protected roles untouched" — missing-test: changing an editable role's abilities is not asserted.
- "will not delete a protected role" — missing-test: untested.
- "labels crud and non-crud (assistant "use") actions in the roles builder" — missing-test: the "Use" label is not asserted.
- "lets the editor of the roles take away access they hold, and keeps access that no longer exists out of the way" — missing-test: untested.
- "refuses to delete a role with access the editor of the roles does not hold" — missing-test: only STILL_IN_USE is asserted, not NOT_HELD.

### Feature/Admin/SettingsSocialTest.php (11 cases) — Rust: tests/site_settings_admin.rs, tests/admin_routes.rs, tests/settings.rs
- Covered: 8
- "starts with empty links for every configured platform" — missing-test: `form.links` is not asserted.
- "hydrates social links from metadata on mount" — missing-test: the form prop is not asserted.
- "defaults the icon variant to solid" — missing-test: `form.variant` is not asserted.

### Feature/Admin/SettingsUpdatesTest.php (39 cases) — Rust: tests/updates.rs, tests/updater.rs, tests/admin_routes.rs
- Covered: 18
- "shows a fallback when a pending release has no notes" — missing-test: untested.
- "hides the update action from users without the edit permission" — missing-test: `can_edit` false is untested.
- "forbids checking for updates without the edit permission" — missing-test: no settings.view-only user is tested.
- "does not queue an update when none is available" — missing-test: untested.
- "does not queue an update while a manual update holds the lock" — missing-test: the lock is tested only through the command, not through `/run`.
- "forbids starting an update without the edit permission" — missing-test: same settings.view-only gap.
- "forbids saving the automatic updates setting without the edit permission" — missing-test: same settings.view-only gap.
- "shows progress while an update is underway" — missing-test: the pending-state props are not asserted.
- "keeps a quiet note ready for when the admin briefly stops answering during an update" — missing-feature: Updates.vue shows nothing for the interrupted state.
- "shows the running step while an update is underway" — missing-test: `state.step` is not asserted.
- "shows that the site stayed live when an update failed before maintenance mode" — missing-test: `rolled_back_to` null is not asserted.
- "warns when an update stalls" — missing-test: the stalled thresholds are untested.
- "hides the dashboard update callout when up to date" — missing-test: an up-to-date owner is untested.
- "queues the update even when an earlier update job left its lock behind" — n/a: the Rust job is not unique.
- "reverts the automatic updates switch when the confirmation is cancelled" — n/a: client-side modal.
- "forbids toggling the automatic updates switch without the edit permission" — n/a: Livewire property hook.
- "keeps polling without reloading while the update runs" — n/a: Livewire `refreshState`.
- "brings the site back online from the admin after a failed update left it down" — n/a: there is no maintenance mode in Rust (ROADMAP Phase 8 note).
- "needs the settings edit ability to bring the site back online" — n/a: same reason.
- "keeps the admin reachable while the site is in maintenance mode" — n/a: same reason.
- "reloads the whole page once the update stops running" — unsure: Updates.vue does not reload. No Inertia asset version is set, so I could not confirm a forced reload.

### Feature/Admin/SettingsWebhooksTest.php (8 cases) — Rust: tests/webhooks.rs, tests/admin_routes.rs
- Covered: 4
- "opens for people who can see the settings, under Integrations" — missing-test: the Integrations tabs are not asserted.
- "edits a webhook, keeps its secret and can replace it" — missing-test: neither the unchanged secret after an edit nor active=false is asserted.
- "switches a webhook on and off, sends a test and shows recent deliveries" — missing-test: the "Test delivered." success is not asserted.
- "deletes a webhook with its deliveries" — missing-test: there are no deliveries in the test.

### Feature/Admin/ShopSettingsTest.php (8 cases) — Rust: tests/admin_orders.rs, tests/shop.rs
- Covered: 7
- "ignores saved shop values that are no longer valid" — missing-test: neither the junk rows nor the `MAX_SHIPPING_RATES` cap is asserted.

### Feature/Admin/SidebarNavTest.php (3 cases) — Rust: tests/admin_shell.rs
- Covered: 0
- "renders a nav item for each record type ordered by position" — missing-test: no test creates record types.
- "renders nothing when there are no record types" — n/a: Livewire group markup.
- "refreshes the nav when content types change" — n/a: Livewire event refresh.

### Feature/Admin/StripeIntegrationTest.php (13 cases) — Rust: tests/stripe.rs
- Covered: 12
- "bridges the saved stripe keys and the site currency into the cashier config at boot" — n/a: the port has no Cashier (ROADMAP).

### Feature/Admin/TranslatableRecordTypeNameTest.php (8 cases) — Rust: tests/content_types_admin.rs
- Covered: 2
- "reads the name for the current language, falling back to the stored one" — missing-test: `RecordType::display_name` is not asserted.
- "keeps writing the stored name to its own column" — missing-test: untested.
- "falls back when a translation is blanked out" — missing-test: untested.
- "uses the translated name in a public breadcrumb" — missing-test: `record_type_crumb` is untested.
- "offers a name field for every language but the default one" — missing-test: the `extra_locales` prop is not asserted.
- "loads existing per-language names into the builder" — missing-test: `types.N.translations` is not asserted.

### Feature/Admin/UsersEditTest.php (42 cases) — Rust: tests/users.rs, tests/roles.rs, tests/admin_routes.rs
- Covered: 16
- 26 missing-test. `users::update`, `users::edit` and `users::send_invitation` implement all of these, but no test asserts them:
  - "populates form with user data on mount"
  - "displays user last login information"
  - "shows never for users who have not logged in"
  - "keeps email verification when email stays the same"
  - "validates required fields"
  - "validates email format"
  - "validates name length"
  - "validates email length"
  - "validates password confirmation"
  - "validates password strength"
  - "does not require password to update other fields"
  - "displays user photo when present"
  - "shows no photo section when user has no photo"
  - "can remove user photo"
  - "shows success message when removing photo"
  - "handles removing photo when file does not exist in storage"
  - "does not affect other users photos when removing"
  - "handles removing photo for user with null photo gracefully"
  - "blocks demoting the only owner who can sign in"
  - "allows demoting an owner when another owner exists"
  - "cannot demote the only full-access user who can still sign in"
  - "shows when an invitation was sent and offers to resend it"
  - "offers to send a first invitation when none ever went out"
  - "hides the invitation notice once the user has signed in"
  - "resends the invitation and stamps the date"
  - "refuses to resend when no email provider can deliver"

### Feature/Admin/UsersIndexTest.php (21 cases) — Rust: tests/users.rs, tests/roles.rs, tests/admin_routes.rs
- Covered: 14
- "can sort users by email" — missing-feature: `users::index` sorts only by name, `last_seen_at` or `created_at`. PHP exposes email sort only through the query string.
- "can search users by email" — missing-test: untested.
- "validates name and email when inviting new user" — missing-test: untested.
- "validates email uniqueness when inviting new user" — missing-test: untested.
- "displays user status badges correctly" — missing-test: `active` is not asserted.
- "shows last login information" — missing-test: untested.
- "returns to the first page when the search or status changes" — n/a: handled client-side in Users/Index.vue `visit()`.
