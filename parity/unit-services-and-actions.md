Totals: covered 221, missing-test 138, missing-feature 7, n/a 30, unsure 1

### Unit/Actions/AddToCategoryActionTest.php (3 cases) — Rust: tests/pages_admin.rs, tests/records_admin.rs
- Covered: 1
- "adds a published page to a category and keeps its status, date and other categories" — missing-test: src/services/content_actions.rs add_to_category re-saves the existing status/published_at and attaches alongside other categories, but no test asserts status, published_at or existing categories survive.
- "keeps a scheduled record scheduled for its original date" — missing-test: same function; no Rust test adds a scheduled record to a category.

### Unit/Actions/CreateCategoryActionTest.php (1 case) — Rust: tests/categories_admin.rs
- Covered: 1

### Unit/Actions/CreateMediaActionTest.php (3 cases) — Rust: tests/media_uploads.rs
- Covered: 1
- "creates media with optional attributes" — missing-test: src/services/media_store.rs stores thumbnail, duration, width and height; the PDF thumbnail is tested but no test stores a video with duration.
- "creates multiple media records independently" — missing-test: no Rust test uploads two different files and asserts two separate rows (only the dedupe case is tested).

### Unit/Actions/CreatePageActionTest.php (2 cases) — Rust: tests/pages_admin.rs
- Covered: 2

### Unit/Actions/CreateRecordActionTest.php (1 case) — Rust: tests/records_admin.rs
- Covered: 0
- "creates a record with a namespaced slug and default published locale" — missing-test: src/services/content_actions.rs create_record sets published_locales and slugs; staff_create_and_duplicate_records asserts the slug text only, not base_path "products" or published_locales.

### Unit/Actions/CreateRecordTypeActionTest.php (3 cases) — Rust: tests/content_types_admin.rs
- Covered: 2
- "creates a record type and assigns the next position" — missing-test: Rust has no "max position + 1" rule; positions are the list index from the content-types form (src/http/handlers/content_types.rs). The test asserts the saved order but not appending after an existing type.

### Unit/Actions/CreateSubmissionActionTest.php (5 cases) — Rust: tests/forms.rs, tests/webhooks.rs
- Covered: 3
- "notifies slack when a webhook is configured, even without mail recipients" — missing-test: src/services/submissions.rs create queues PostSubmissionToSlack independently of recipients, but every Slack test also has mail recipients.
- "keeps the link to a contact form block that still exists and drops one that was removed" — missing-test: submissions::create looks the block up and stores None when gone; only the existing-block case is tested.

### Unit/Actions/CreateUserActionTest.php (1 case) — Rust: tests/auth.rs
- Covered: 1

### Unit/Actions/CreateUserPasswordActionTest.php (7 cases) — Rust: tests/auth.rs
- Covered: 2
- "returns invalid user status for non-existent email" — missing-test: reset_password in src/http/handlers/auth.rs refuses unknown emails via the framework broker; no test posts /reset-password for an unknown email.
- "updates remember token when resetting password" — missing-test: relies on laravel-rust Passwords::reset; no Rust test checks the remember token changes.
- "accepts an invitation token for a week" — missing-test: src/services/invitations.rs keeps the token 7 days (LIFETIME_DAYS); no test travels 6 days.
- "rejects an invitation token after a week" — missing-test: same; no test travels past 7 days.
- "keeps the one hour limit for a user who has already signed in" — missing-test: is_pending_invitee requires last_seen_at null, so signed-in users fall back to the reset broker; untested.

### Unit/Actions/DeleteCategoryActionTest.php (1 case) — Rust: tests/categories_admin.rs
- Covered: 1

### Unit/Actions/DeletePageActionTest.php (1 case) — Rust: tests/behaviours.rs
- Covered: 1

### Unit/Actions/DeleteRecordActionTest.php (1 case) — Rust: tests/records_admin.rs
- Covered: 0
- "deletes a record and cascades its slugs, translations and blocks" — missing-test: Record::deleting calls behaviours::delete_owned (src/models/record.rs); the cascade is only asserted for a page in tests/behaviours.rs.

### Unit/Actions/DeleteRecordTypeActionTest.php (3 cases) — Rust: tests/content_types_admin.rs
- Covered: 3

### Unit/Actions/DeleteSubmissionActionTest.php (1 case) — Rust: tests/inbox.rs
- Covered: 1

### Unit/Actions/DeleteUserActionTest.php (1 case) — Rust: tests/account.rs
- Covered: 1

### Unit/Actions/DownloadMediaActionTest.php (3 cases) — Rust: tests/media_library.rs
- Covered: 2
- "creates tmp directory if it does not exist" — n/a: PHP writes the zip under storage/app/tmp; the Rust handler (src/http/handlers/media.rs) writes to the OS temp dir, so there is no directory to create.

### Unit/Actions/DuplicatePageActionTest.php (1 case) — Rust: tests/pages_admin.rs
- Covered: 0
- "duplicates a page with its blocks and draft status" — missing-test: content_actions::duplicate_page copies description, metadata and media and prefixes "Copy of"; duplicating_copies_the_content_into_a_new_draft passes an explicit title and asserts only blocks, categories, draft and slug (no "Copy of" default, description, metadata, media, published_at, untouched original).

### Unit/Actions/DuplicateRecordActionTest.php (1 case) — Rust: tests/records_admin.rs
- Covered: 0
- "duplicates a record with its blocks, media, data and categories" — missing-test: content_actions::duplicate_record copies all of it; staff_create_and_duplicate_records asserts only data, draft status and the given title (no blocks, media, categories, metadata, base_path slug, "Copy of" default).

### Unit/Actions/GrantRecordTypeAbilitiesActionTest.php (2 cases) — Rust: tests/site_bundle.rs (preset_roles_get_access_to_imported_content_types), tests/content_types_admin.rs
- Covered: 2

### Unit/Actions/ImportPexelsMediaActionTest.php (8 cases) — Rust: tests/remote_media.rs
- Covered: 5
- "downloads a pexels video together with its thumbnail" — missing-test: src/services/pexels.rs import downloads the preview for videos and stores duration; only photo imports are tested.
- "refuses a download that is not an image or video" — missing-test: pexels::import returns PexelsError::UnexpectedType after sniffing; untested.
- "skips a video thumbnail that is not an image" — missing-test: the thumbnail is dropped when sniff is not image/*; untested.

### Unit/Actions/ImportRedirectsActionTest.php (3 cases) — Rust: tests/redirects_admin.rs
- Covered: 2
- "adds new redirects, updates existing ones and reports the rows it skipped" — missing-test: add/update/admin-skip are tested, but not an invalid status (999) falling back to 301 or the "Both the old and the new address are needed." skip reason (src/services/redirects.rs import).

### Unit/Actions/InviteAdminActionTest.php (3 cases) — Rust: tests/users.rs
- Covered: 3

### Unit/Actions/MarkSubmissionReadActionTest.php (4 cases) — Rust: tests/inbox.rs
- Covered: 3
- "leaves an already-unread submission unchanged" — missing-test: the bulk unread toast counts only changed messages, but no test marks an already-unread message as unread.

### Unit/Actions/RedirectMovedContentActionTest.php (9 cases) — Rust: tests/redirects.rs, tests/page_editor.rs, tests/content_types_admin.rs
- Covered: 5
- "redirects each language that was live at its own address" — missing-test: redirects::redirect_moved_content walks every locale slug; no test renames a page in two languages.
- "redirects a live record under its content type prefix, but not a type without record pages" — missing-test: live_paths checks has_own_address; no test renames a record slug.
- "leaves out the folder redirect when the content type has no record pages" — missing-test: redirect_moved_prefix skips the /* rule when has_detail_page is false; only the both-pages case is tested.
- "takes back an old prefix redirect when a new content type uses that prefix" — missing-test: record_types::create calls redirects::release_prefix; no test creates a type over an existing prefix redirect.

### Unit/Actions/SaveRedirectActionTest.php (10 cases) — Rust: tests/redirects.rs, tests/redirects_admin.rs
- Covered: 7
- "follows a chain only until it leaves the site or ends" — missing-test: src/services/redirects.rs loops_back stops at external targets and chain ends; no test asserts a chain through an external URL is accepted.
- "ignores the redirect being edited when looking for a loop" — missing-test: loops_back takes `ignoring`; untested.
- "gives up following a chain after ten hops" — missing-test: MAX_HOPS = 10 in redirects.rs; untested.

### Unit/Actions/UpdateActiveLocalesActionTest.php (2 cases) — Rust: tests/site_settings_admin.rs
- Covered: 1
- "changes nothing and logs nothing when the languages stay the same" — missing-test: update_languages in src/http/handlers/general_settings.rs returns early when the set is unchanged; no test asserts no log and no page-cache flush.

### Unit/Actions/UpdateCategoryActionTest.php (1 case) — Rust: tests/categories_admin.rs
- Covered: 1

### Unit/Actions/UpdateMediaActionTest.php (2 cases) — Rust: tests/media_library.rs
- Covered: 2

### Unit/Actions/UpdatePageActionTest.php (8 cases) — Rust: tests/page_editor.rs, tests/behaviours.rs (publication_attributes_map_the_requested_status), tests/editor_media.rs
- Covered: 6
- "does not touch media when og_image is absent" — missing-test: editor_media::sync_media only syncs the roles present in the form; no test saves without a media key and checks attachments survive.
- "keeps the original publish date when a live page is saved again, and stamps now when a scheduled one goes live" — missing-test: publication_attributes (src/models/behaviours/publishing.rs) stamps now for a future date; the test covers keeping a past date but not a scheduled page being published.

### Unit/Actions/UpdateRecordActionTest.php (4 cases) — Rust: tests/records_admin.rs, tests/editor_media.rs, tests/behaviours.rs
- Covered: 2
- "syncs categories on update" — missing-test: content_editor::sync_categories replaces the set; no test removes a category on save (page test only adds).
- "keeps the original publish date but marks the edit when a live record is saved again" — missing-test: the records update handler sets updated_at to now (src/http/handlers/records.rs); no test asserts updated_at moves while published_at stays.

### Unit/Actions/UpdateRecordTypeActionTest.php (2 cases) — Rust: tests/content_types_admin.rs
- Covered: 2

### Unit/Actions/UpdateUserActionTest.php (3 cases) — Rust: tests/users.rs, tests/account.rs, tests/admin_account.rs
- Covered: 2
- "keeps email verification when email stays the same" — missing-test: the account, admin-account and users handlers clear email_verified_at only on a changed email; every test changes the email.

### Unit/Actions/UpdateUserLastAccessActionTest.php (3 cases) — Rust: tests/auth.rs
- Covered: 1
- "refreshes last access once it is stale" — missing-test: src/http/middleware/user_access.rs rewrites after STALE_AFTER_SECONDS; no test seeds an old last_seen_at.
- "does not rewrite last access within the throttle window" — missing-test: same middleware; untested.

### Unit/Actions/UpdateUserPasswordActionTest.php (1 case) — Rust: tests/account.rs
- Covered: 1

### Unit/Services/BookingAvailabilityTest.php (12 cases) — Rust: tests/bookings.rs
- Covered: 12

### Unit/Services/BookingCalendarFileTest.php (3 cases) — Rust: tests/bookings.rs (writes_calendar_files_for_the_visitor_and_the_owner_feed)
- Covered: 3

### Unit/Services/CsvExportTest.php (2 cases) — Rust: tests/records_admin.rs (the_csv_export_follows_the_filters_and_selection), tests/inbox.rs
- Covered: 2

### Unit/Services/DatabaseSequencesTest.php (2 cases) — Rust: none
- Covered: 0
- "leaves other databases alone, because they move row ids forward by themselves" — missing-test: src/services/site_bundle.rs reset_sequences returns early unless the driver is Postgres; no test.
- "moves each postgres id sequence past the highest imported id without ever moving it back" — missing-feature: Rust runs setval(..., COALESCE(MAX(id),1), ...) with no greatest(..., nextval(...)) guard, so it can move a sequence backwards. PHP: app/Services/DatabaseSequences.php; Rust: src/services/site_bundle.rs reset_sequences. Also untested (no Postgres test job).

### Unit/Services/GoogleAnalyticsDataServiceTest.php (15 cases) — Rust: tests/analytics.rs
- Covered: 11
- "falls back to an empty bearer token when the token response is malformed" — missing-test: Rust deliberately fails with "Google sent no access token." (src/services/google_analytics.rs access_token) instead of sending an empty bearer; the outcome (no report) matches but is untested.
- "returns zeroed totals when the report has no usable rows" — missing-test: rows() and totals() default to 0 for missing or malformed rows; no test feeds a malformed body.
- "rejects incomplete service account credentials" — missing-test: access_token returns the "credentials are incomplete" error; only the admin form validation of the key file is tested.
- "propagates report endpoint failures" — missing-test: run_report returns "Google Analytics answered ..." on a non-2xx; only the token failure is tested (a_refused_report_shows_as_unavailable).

### Unit/Services/ImageServiceTest.php (21 cases) — Rust: tests/images.rs, tests/blocks.rs (srcsets_stop_at_the_image_width, photo block srcset)
- Covered: 17
- "returns base64 image as placeholder" — missing-test: src/services/image_service.rs placeholder() exists; no test.
- "accepts crop dimensions larger than the output cap" — missing-test: parse_crop has no cap, but no test parses a crop above 1920.
- "clamps an oversized crop to the image bounds without distortion" — missing-test: encode_image clamps the crop to the source size; every test crop fits inside the image.
- "lists each srcset width once, smallest first" — missing-test: blocks::template::srcset sorts and dedupes; the test never passes a duplicate width.

### Unit/Services/LocalizationServiceTest.php (19 cases) — Rust: tests/localization.rs
- Covered: 16
- "returns no active locales in console before the locales table is migrated" — missing-test: src/localization.rs loaded_locales returns an empty list when the query fails; no test drops the table.
- "returns no active locales when the database is unreachable" — missing-test: same fallback; untested.
- "takes the locale from the page a Livewire request came from" — n/a: Livewire update requests (referer-based locale) do not exist in the Inertia admin or the MiniJinja site.

### Unit/Services/LucideIconServiceTest.php (7 cases) — Rust: tests/menus_admin.rs (editors_save_menus_with_friendly_errors)
- Covered: 3
- "serves a cached icon without a second request" — missing-test: src/services/lucide.rs svg() reads the lucide:svg cache key first; no test asserts the cache hit.
- "normalizes the name before lookup" — missing-test: svg() trims and lowercases; the menus form rejects such names before lookup, and no test calls svg() with "  SEARCH  ".
- "returns null when the response is not an svg" — missing-test: svg() returns None when sanitizing yields no <svg>; untested.
- "returns null when the connection fails" — missing-test: svg() returns None on a client error; untested.

### Unit/Services/MediaItemTest.php (3 cases) — Rust: tests/block_media.rs (the_editor_resolves_stored_block_media), tests/editor_media.rs
- Covered: 3

### Unit/Services/MediaUsageServiceTest.php (10 cases) — Rust: tests/media_library.rs (files_in_use_are_labelled_and_kept, galleries_backgrounds_and_titles_count_as_usage, file_names_are_found_like_the_php_pattern)
- Covered: 9
- "lists only the files nothing on the site uses" — missing-test: the unused list is tested, but not the lookalike case (media/photo.jpg stays unused while a block mentions media/old-photo.jpg); src/services/media_usage.rs file_names_in should handle it.

### Unit/Services/PermissionRegistryTest.php (6 cases) — Rust: tests/roles.rs (every_record_type_adds_its_own_abilities_in_order, a_fresh_install_has_the_six_preset_roles)
- Covered: 3
- "omits record resources when the record types table is missing" — missing-feature: PHP falls back to the static resources; Rust permissions::resources (src/services/permissions.rs) propagates the query error with `?`. PHP: app/Services/PermissionRegistry.php.
- "omits record resources when the database is unreachable" — missing-feature: same; no fallback to static_resources() on a database error.
- "registers the assistant.use ability under administration" — n/a: Phase 6 (AI assistant) is on hold; Rust lists the resource in static_resources but the feature is not ported.

### Unit/Services/PexelsServiceTest.php (7 cases) — Rust: tests/remote_media.rs (pexels_search_needs_a_key_and_normalizes_results)
- Covered: 6
- "maps the photo mime type from the original file extension" — n/a: design difference (not in ROADMAP) — Rust pexels::normalize carries no mime_type/extension; pexels::import sniffs the downloaded bytes instead, which the import test covers.

### Unit/Services/PublicUrlGuardTest.php (14 cases) — Rust: tests/remote_media.rs
- Covered: 8
- "pins the request to the addresses it checked" — missing-test: src/services/public_url_guard.rs get/pinned_post call resolve_to_addrs with the checked addresses; no test asserts the pin.
- "needs no pin for a public ip address" — missing-test: literal IPs skip resolve_to_addrs; untested.
- "refuses a host that does not resolve" — missing-test: public_addresses returns UrlError::NotFound; untested.
- "accepts a response of exactly the size limit" — missing-test: the chunk loop allows bytes == max_bytes; only oversize responses are tested.
- "asks for the uncompressed file so a compressed bomb cannot slip past the limit" — missing-test: get() sends accept-encoding: identity; no test asserts the header.
- "passes other connection failures through" — missing-test: transport errors map to UrlError::Unreachable; untested.

### Unit/Services/RecordCollectionQueryTest.php (17 cases) — Rust: tests/records.rs (collection_blocks_list_records_by_source, paginated_collections_page_through_records, records_show_related_records_and_their_neighbours)
- Covered: 6
- "returns nothing when no record type is set" — missing-test: src/services/record_collection_query.rs resolve returns empty without recordTypeId; untested.
- "excludes drafts and future-dated records" — missing-test: base_condition uses published_in_locale; no collection test includes a draft or future record.
- "returns nothing for a manual source with no picked records" — missing-test: manual_collection returns empty for no ids; untested.
- "returns nothing for a category source with no category chosen" — missing-test: base_condition returns None; untested.
- "paginates hand-picked records in order across pages" — missing-test: paginate slices the manual list; only the latest source is paginated in tests.
- "returns an empty paginator when no record type is set" — missing-test: paginate returns empty(); untested.
- "returns an empty paginator for a category source with no category" — missing-test: same.
- "returns nothing for a related collection when there is no current record" — missing-test: record_type_id returns None without a current record; untested.
- "falls back to the current record type for a related collection with no categories" — missing-test: base_condition skips the category filter when the record has none; the test record has a category.
- "honours an explicit record type on a related collection" — missing-test: record_type_id prefers recordTypeId for related; untested.
- "paginates a related collection" — missing-test: paginate supports related; untested.

### Unit/Services/RecordNeighbourQueryTest.php (7 cases) — Rust: tests/records.rs (records_show_related_records_and_their_neighbours)
- Covered: 2
- "returns null on each end of the series" — missing-test: src/services/record_neighbour_query.rs for_record; only the middle record is rendered.
- "separates records that share a published_at by id" — missing-test: the id tie-break conditions exist; untested.
- "stays inside the record type" — missing-test: base filters record_type_id; no test has another type.
- "skips drafts" — missing-test: base uses published_in_locale; no draft in the test.
- "finds nothing for a record that was never published" — missing-test: early return when published_at is None; untested.

### Unit/Services/RecordSchemaTest.php (16 cases) — Rust: tests/seo.rs (records_describe_themselves_in_json_ld)
- Covered: 0
- "builds an Article node for a post record" — missing-test: src/services/record_schema.rs builds Article nodes; no Rust test asserts one.
- "omits the published date on an Article without one" — missing-test: the optional datePublished is untested.
- "builds a CreativeWork node with a link for a project record" — missing-test: CreativeWork is implemented, untested.
- "ignores a non-url project link" — missing-test: untested; Rust only checks starts_with("http"), which is looser than PHP's URL validation.
- "builds a JobPosting node for a job record" — missing-test: JobPosting is implemented, untested.
- "builds a Service node for a service record" — missing-test: Service is implemented, untested.
- "returns no nodes for a record type without a schema mapping" — missing-test: the unmapped-type case is untested.
- "omits an Offer and sku when the product fields are absent" — missing-test: only a fully priced Product is tested.
- "falls back to the regular price when there is no current price" — missing-test: the regular_price fallback is untested.
- "collects record images and skips videos, preferring media over the fallback" — missing-test: image collection is untested.
- "uses the fallback image when a record has no media" — missing-test: untested.
- "omits the image when there is neither media nor a fallback" — missing-test: untested.
- "omits the description when none is provided" — missing-test: untested.
- "skips invalid event dates and empty locations" — missing-test: only a valid Event is tested.
- "marks a product out of stock when none are left" — missing-test: only an in-stock Product is tested.
- "marks a product out of stock when it is flagged as sold" — missing-test: untested.

### Unit/Services/RecordTypePresetsTest.php (3 cases) — Rust: tests/content_types_admin.rs
- Covered: 1
- "makes the product preset sellable with its shop fields" — missing-test: src/services/record_type_presets.rs; the presets prop is checked only for its first key, not sellable or the shop fields.
- "places every preset field on the record page" — missing-test: no test checks every preset field has a valid placement or the event preset placements.

### Unit/Services/RedirectServiceTest.php (8 cases) — Rust: tests/redirects.rs
- Covered: 5
- "tells public addresses from the admin and system ones" — missing-test: src/services/redirects.rs is_public_path uses SYSTEM_SEGMENTS (img, storage, login, account, cart, checkout, mcp, booking, livewire-*); only /admin paths are asserted.
- "matches nothing and releases nothing while the redirects table cannot be read" — missing-test: the redirects middleware ignores a match error, but release() propagates it; untested.
- "releases a content type prefix in every active language" — missing-test: release_prefix loops over active locales; only the default-language prefix is tested.

### Unit/Services/ReleaseAssetsTest.php (15 cases) — Rust: tests/updates.rs, tests/updater.rs
- Covered: 7
- "builds the download address from a GitHub remote" — n/a: ROADMAP Phase 8 Done note: the Rust app reads GitHub releases from WIREUP_RELEASES_REPO; there is no git checkout or remote to parse.
- "looks for nothing to download when the remote is not on GitHub" — n/a: same reason.
- "treats a release as still building only while the installed release has prebuilt assets" — n/a: ROADMAP Done note: binary releases always carry their archive; a newer release without archive, SHA256SUMS and signature is simply held back (tested).
- "refuses prebuilt assets that do not match their checksum" — missing-test: src/services/updater.rs install fails with "does not match its signed checksum"; untested.
- "refuses to download assets that were never published" — missing-test: install errors when a release asset is missing; untested.
- "keeps the current frontend assets when the download has no manifest" — missing-test: install refuses an archive without public/build/manifest.json before swapping; untested.
- "has nothing to keep or put back when there are no frontend assets yet" — missing-test: the snapshot skips a missing build dir; untested.
- "drops the kept copy once the update has finished" — missing-feature: Rust leaves work_path()/previous on disk after a successful update and only clears it at the start of the next one. PHP: app/Services/ReleaseAssets.php; Rust: src/services/updater.rs install.

### Unit/Services/ReleaseSignatureTest.php (5 cases) — Rust: tests/updater.rs
- Covered: 1
- "rejects altered messages, other keys, other namespaces and missing signatures" — missing-test: only the other-key case is tested (a_release_signed_by_an_unknown_key_is_refused_before_anything_changes); altered message, wrong namespace and empty signature are not.
- "verifies release tags with git" — n/a: ROADMAP Phase 8 Done note: the Rust updater signs the tag plus SHA256SUMS, not a git tag.
- "accepts only a trusted signed tag that carries the name of the release being installed" — n/a: git tag verification; the Rust equivalent binds the tag into the signed message (updater::signed_message).
- "explains a tag that cannot be verified or read" — n/a: git verify-tag/cat-file errors have no Rust counterpart.

### Unit/Services/RolePresetsTest.php (4 cases) — Rust: tests/roles.rs
- Covered: 3
- "grants assistant.use to admin but not to editor or author" — n/a: Phase 6 (AI assistant) is on hold.

### Unit/Services/ServerUpdateLockTest.php (3 cases) — Rust: tests/updater.rs (the_update_command_waits_its_turn_when_another_site_is_updating)
- Covered: 1
- "does not hold updates back when the lock file cannot be created" — missing-test: updater::ServerLock::try_acquire returns Some(None) when the file cannot be opened; untested.
- "shares the lock with sites that run as another user" — missing-test: try_acquire sets 0666 and falls back to a read-only open; untested.

### Unit/Services/SettingsServiceTest.php (7 cases) — Rust: tests/settings.rs (money_uses_the_configured_or_deduced_currency)
- Covered: 7

### Unit/Services/SiteBundleTest.php (11 cases) — Rust: tests/site_bundle.rs
- Covered: 4
- "counts the applied migrations" — missing-test: site_bundle::applied_migrations is only compared with itself in a_bundle_records_its_format_and_this_installs_migrations, never with the migrations table.
- "reads the installed version for the manifest" — missing-test: site_bundle::manifest writes app_version (CARGO_PKG_VERSION) but no test asserts it.
- "refuses a bundle written in another format" — missing-test: only a newer format (2) is tested; older, missing and non-integer formats are not.
- "accepts a bundle from an older install" — missing-test: incompatibilities accepts fewer migrations, untested.
- "ignores a manifest without a migration count" — missing-test: untested.
- "excludes users and other per-install tables from the transfer" — missing-test: exporting_writes_the_manifest_rows_and_media asserts the table list equals TABLES, but nothing asserts users, roles, sessions, submissions or revisions stay out.
- "orders tables so parents are inserted before their dependants" — missing-test: TABLES is ordered parents-first, but the order is not asserted.

### Unit/Services/SiteSearchQueryTest.php (10 cases) — Rust: tests/records.rs (search_blocks_find_pages_and_records)
- Covered: 2
- "returns nothing for an empty query or no sources" — missing-test: the empty query is tested through the block; an empty source list (src/services/site_search_query.rs search) is not.
- "searches pages by title and description" — missing-test: only a title match is tested.
- "excludes unpublished records and pages" — missing-test: members-only pages are tested, drafts are not.
- "caps results per source but reports the true total" — missing-test: per_type cap is untested.
- "ignores unknown record type ids" — missing-test: untested.
- "ignores non-numeric junk sources" — missing-test: untested.
- "skips the pages source when no page matches" — missing-test: untested.
- "falls back to page body text for the excerpt when there is no description" — missing-test: excerpt handling untested.

### Unit/Services/StripeServiceTest.php (4 cases) — Rust: tests/stripe.rs, tests/shop.rs
- Covered: 1
- "is configured only when the publishable key, secret key and webhook secret are all set" — missing-test: src/services/stripe.rs configured needs all three, but tests only compare nothing set with everything set.
- "names the account by its business name, dashboard name, email or id" — missing-test: account_name falls back through dashboard name, email and id; only the business name is tested.
- "ignores a webhook endpoint that stripe no longer has" — missing-test: delete_webhook_endpoint treats 400/404 as done; only a 401 failure is tested.

### Unit/Services/TransferServiceTest.php (8 cases) — Rust: tests/site_bundle.rs (transfer_state_goes_stale_when_a_worker_never_picks_it_up, the_import_job_* tests)
- Covered: 6
- "ignores a cached value that is not state" — missing-test: untested.
- "keeps only the tail of a long failure" — missing-test: only the 2000-character length is asserted with uniform input, so keeping the tail rather than the head is untested.

### Unit/Services/UpdateServiceTest.php (39 cases) — Rust: tests/updates.rs, tests/updater.rs
- Covered: 9
- "returns null when the version file is missing" — n/a: ROADMAP Phase 8 Done note: the current version is the binary's CARGO_PKG_VERSION; there is no version file.
- "returns null when the version file is blank" — n/a: same.
- "reads the trimmed version from the version file" — n/a: same.
- "refreshes the current version from git" — n/a: no git checkout in a binary release (ROADMAP Done note).
- "reads the tag checked out at HEAD" — n/a: same.
- "finds no checked-out tag when HEAD is not on one" — n/a: same.
- "returns null when git describe fails" — n/a: same.
- "returns null when git describe reports no tag" — n/a: same.
- "caches a null latest version when the remote has no tags" — missing-test: updates::check with an empty release list is untested.
- "caches a null latest version when the remote is unreachable" — n/a: ROADMAP Done note: a failed check deliberately keeps the last answer (tested in a_failed_check_says_so_and_keeps_the_last_answer).
- "returns no latest version before any check ran" — missing-test: updates::cached() default is untested.
- "ignores a malformed cached check result" — missing-test: untested.
- "remembers which release is held back until it is no longer waiting" — missing-test: held_back is shown, but clearing it once the release is no longer waiting is untested.
- "starts the wait again when a release is held back a second time" — missing-feature: Rust has no held-back wait timer; see the next two items. PHP: app/Services/UpdateService.php (HELD_BACK_ALERT_HOURS).
- "starts the wait again for a newer release that is also held back" — missing-feature: same timer is absent.
- "alerts the developer once a release has waited more than a day for its signed files" — missing-feature: src/services/updates.rs check records held_back but never reports the "came out more than a day ago, sign it" alert.
- "reports no update when either version is unknown" — n/a: the Rust current version is always known (CARGO_PKG_VERSION).
- "stamps the current version from git when the version file is missing" — n/a: no version file or git.
- "stores no release notes when the changelog fetch fails" — n/a: ROADMAP Done note: notes come from GitHub release bodies, not git show CHANGELOG.md.
- "stores no release notes when the tag has no changelog" — n/a: same.
- "returns an empty changelog when the cached notes are malformed" — missing-test: untested.
- "skips malformed sections and drops non-string note lines from the cached changelog" — missing-test: untested.
- "truncates failure output in the state" — missing-test: src/services/updater.rs tail() keeps the last 2000 chars; untested.
- "marks a silent pending update as stalled" — missing-test: updates::state marks pending older than 10 minutes as stalled; untested.
- "marks a silent running update as stalled" — missing-test: 30-minute running rule; untested.
- "ignores a malformed cached state" — missing-test: untested.
- "sends no outcome mail when no contact email is configured" — missing-test: updater notify returns early without a contact email; untested.
- "keeps the update state when the outcome mail cannot be sent" — missing-test: state is written before notify; untested.
- "takes the lock over from an update that was killed part way" — n/a: design difference — Rust has no cache lock with a holder pid; the server lock is an OS flock released when the process dies, and the per-site guard is the update state with stalled detection.
- "leaves the lock alone while its holder may still be running" — n/a: same.

### Unit/Services/UploadLimitTest.php (7 cases) — Rust: tests/media_library.rs, tests/media_uploads.rs
- Covered: 1
- "parses ini size strings into bytes" — n/a: PHP ini parsing; the Rust binary has no php.ini ceiling (ROADMAP Done note for media_store: the route allows 301 MB bodies).
- "reports a positive server upload ceiling" — n/a: same.
- "never exceeds the app cap or the server ceiling" — n/a: same.
- "returns the app cap when it is the smaller limit" — n/a: same.
- "tightens the enforced limit to a configured override" — missing-test: media_store::upload_cap_kilobytes applies MEDIA_MAX_UPLOAD_KILOBYTES; untested.
- "ignores a zero or non-numeric override" — missing-test: the zero filter is untested.

### Unit/Services/VisitorCounterTest.php (8 cases) — Rust: tests/dashboard.rs (visitors_online_skip_bots_signed_in_people_and_old_sessions)
- Covered: 5
- "returns no visitors when sessions are not stored in the database" — unsure: src/services/visitor_counter.rs online_now has no session-driver check; with another driver the sessions table is normally empty, so the result is probably the same.
- "honours a custom window" — missing-test: online_now takes minutes, but only 15 is tested.
- "flags known automated agents and passes real browsers" — missing-test: only curl and one browser agent are tested; wget, python-requests, Guzzle, bingbot, HeadlessChrome, facebookexternalhit, iPhone and Firefox are not.
