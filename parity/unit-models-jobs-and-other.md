Totals: covered 254, missing-test 180, missing-feature 25, n/a 41, unsure 0

Note: Unit/Models/BlockTest.php is counted as 37 cases because its Pest dataset rows are counted one per row (28 test() calls).

### Unit/ArchTest.php (2 cases) — Rust: none
- Covered: 0
- "keeps every migration forward-only, with no down method" — n/a: PHP tooling (Pest arch test over PHP migration files).
- "installs laravel/mcp on live sites, not only through a development package" — n/a: Phase 6 on hold (MCP server); checks composer.json.

### Unit/BlockSchemaTest.php (15 cases) — Rust: tests/seo.rs
- Covered: 4
- "skips a location block with no contact details" — missing-test: BlockSchema::location in src/blocks/schema.rs returns nothing without address/phone/email; untested.
- "builds Person nodes from a team block and skips nameless members" — missing-test: seo.rs asserts only Person sameAs; skipping nameless members, jobTitle, description, email, image, worksFor untested (BlockSchema::team).
- "returns no nodes when a block items field is not an array" — missing-test: non-array items handling in BlockSchema::pricing untested.
- "builds a VideoObject for an external video, falling back to the default share image" — missing-test: fallback_image thumbnail and uploadDate never asserted (BlockSchema::video).
- "builds a VideoObject for an uploaded video with a poster thumbnail" — missing-test: VideoEmbed::Native contentUrl path untested.
- "builds a VideoObject with a Vimeo embed url" — missing-test: blocks.rs tests Vimeo id parsing only, not the player.vimeo.com/video/{id} embedUrl in schema.
- "skips a video with no resolvable thumbnail" — missing-test: no-thumbnail early return in BlockSchema::video untested.
- "skips a video block with no video source" — missing-test: video_embed() None path untested.
- "builds an AudioObject from an audio block" — missing-test: BlockSchema::audio implemented, untested.
- "skips an audio block with no file" — missing-test: BlockSchema::audio no-file path untested.
- "builds ImageObject nodes from a gallery block and skips video items" — missing-test: BlockSchema::gallery implemented, untested.
- "emits nothing for excluded block types" — missing-test: default arm of BlockSchema::nodes returns nothing; no test asserts it.

### Unit/Enums/ActivityEventTest.php (4 cases) — Rust: tests/activity_log.rs
- Covered: 1
- "gives every event its own label" — missing-test: ActivityEvent::label in src/services/activity_log.rs exists; test checks unique values, not unique labels.
- "files each event under the area it belongs to" — missing-test: ActivityEvent::area implemented; only auth.signed_in → sign_ins asserted via Inertia.
- "labels each area with its own icon and lists the events in it" — missing-test: ActivityArea::label/icon/events exist; only the total event count asserted.

### Unit/Enums/BlockTypeTest.php (45 cases) — Rust: tests/blocks.rs, tests/block_builder.rs
- Covered: 9
- "exposes a label, icon, description and default content for every case" — missing-test: label/icon/description/default_content in src/blocks/types.rs not checked for every case.
- "seeds every localized text field its editor exposes" — missing-test: defaults exist; no test checks the Vue block editors against default_content.
- "lists all backed values" — missing-test: only the count (27) asserted, not values or order.
- "seeds the rich text default content shape" — missing-test: RichText default_content untested.
- "derives the rich text title from the heading, falling back to the label" — missing-test: editor_title tested only for Hero, TextImage, Spacer; "Rich Text" fallback not asserted.
- "seeds the code default content shape" — missing-test: Code defaults untested.
- "derives the code title from the heading, falling back to the label" — missing-test: "Code" fallback not asserted.
- "seeds the pricing default content shape" — missing-test: Pricing defaults and item cta untested.
- "derives stats, team and pricing titles from their headings" — missing-test: not asserted.
- "seeds the buttons default content shape" — missing-test: only max_items asserted.
- "falls back to the label for the buttons title" — missing-test: not asserted.
- "seeds the audio default content shape" — missing-test: not asserted.
- "derives the audio title from the heading, falling back to the label" — missing-test: not asserted.
- "seeds the downloads default content shape" — missing-test: not asserted.
- "derives the downloads title from the heading, falling back to the label" — missing-test: not asserted.
- "seeds the contact form default content shape" — missing-test: forms.rs uses defaults but never asserts their shape.
- "derives the contact form title from the heading, falling back to the label" — missing-test: not asserted.
- "seeds the testimonials default content shape" — missing-test: not asserted.
- "derives the testimonials title from the heading, falling back to the label" — missing-test: not asserted.
- "seeds the sponsors default content shape" — missing-test: not asserted.
- "derives the sponsors title from the heading, falling back to the label" — missing-test: not asserted.
- "seeds the feature cards default content shape" — missing-test: not asserted.
- "seeds collection and search cards with a cropped landscape image" — missing-test: imageShape/imageFit for Collection and Search not asserted.
- "derives the feature cards title from the heading, falling back to the label" — missing-test: not asserted.
- "seeds the video default content shape" — missing-test: not asserted.
- "derives the video title from the heading, falling back to the label" — missing-test: not asserted.
- "seeds the photo default content shape" — missing-test: not asserted.
- "derives the photo title from the heading, falling back to the label" — missing-test: not asserted.
- "seeds the gallery default content shape" — missing-test: not asserted.
- "derives the gallery title from the heading, falling back to the label" — missing-test: not asserted.
- "seeds the accordion default content shape" — missing-test: not asserted.
- "seeds the location default content shape" — missing-test: not asserted.
- "derives the location title from the heading, falling back to the label" — missing-test: not asserted.
- "derives the text + image title from the heading, ignoring the body" — missing-test: body-only block falling back to "Text + Image" not asserted.
- "seeds the breadcrumb default content shape" — missing-test: not asserted.
- "falls back to the label for the breadcrumb title" — missing-test: not asserted.

### Unit/Enums/ContentStatusTest.php (3 cases) — Rust: tests/pages_admin.rs
- Covered: 0
- "returns correct labels for all statuses" — missing-test: status_json in src/services/content_actions.rs maps labels; pages_admin.rs asserts only status.value and count.
- "returns correct colors for all statuses" — missing-test: status_json maps zinc/green/red/orange; no test asserts colours.
- "returns a text color class for all statuses" — n/a: Tailwind class mapping moved into the Vue StatusBadge component (presentation only).

### Unit/Enums/FieldPlacementTest.php (2 cases) — Rust: tests/records.rs
- Covered: 0
- "exposes the placements in order with a label each" — missing-test: FieldPlacement::ALL and label in src/models/field_type.rs (sent as placements prop) not asserted.
- "puts long and media fields in the main column and short ones in the sidebar by default" — missing-test: FieldType::default_placement untested (records.rs tests template-based placement_for).

### Unit/Enums/FieldTypeTest.php (9 cases) — Rust: tests/records_admin.rs
- Covered: 0
- "exposes all field type values in order" — missing-test: FieldType::ALL/value in src/models/field_type.rs match PHP; unasserted.
- "provides a label, icon and description for every case" — missing-test: label and icon exist, untested; Rust has no description() (unused in PHP outside the enum).
- "marks text-like types translatable by default" — missing-test: is_translatable_by_default untested.
- "knows which types support options" — missing-test: supports_options untested.
- "maps media field types to the kinds they accept" — missing-test: accepts_media untested.
- "knows which types are media and galleries" — missing-test: is_media untested; no is_gallery (unused in PHP outside the enum).
- "marks single-line inputs and toggles as compact" — missing-test: is_compact implemented; only text = compact asserted.
- "resolves an admin view path per type" — n/a: Blade view paths; admin uses Vue components.
- "treats tags and multiple choice as lists, keeps the new types untranslatable, and lets multiple choice carry options and filter" — missing-test: is_list, can_be_translated, is_filterable, is_compact untested.

### Unit/Enums/MediaTypeTest.php (7 cases) — Rust: tests/media_library.rs, tests/media_uploads.rs
- Covered: 0
- "has correct enum cases" — missing-test: MediaKind::ALL in src/services/media_store.rs not asserted.
- "has correct string values" — missing-test: MediaKind::value not asserted for all four kinds.
- "returns labels for each case" — missing-test: labels live in MediaLibrary.vue / MediaSelector.vue; untested.
- "returns plural labels for each case" — missing-test: plural labels in MediaLibrary.vue untested.
- "maps mime types to correct enum cases" — missing-test: MediaKind::from_mime implemented; only image/png asserted via an upload.
- "allows common office document mime types for downloads" — missing-test: allowed_mime_types includes office/archive types; unasserted.
- "returns correct icon for each case" — missing-test: MediaKind::icon implemented; only "document" asserted.

### Unit/Enums/RedirectOriginTest.php (1 case) — Rust: tests/redirects_admin.rs
- Covered: 1

### Unit/Jobs/RunSiteImportTest.php (10 cases) — Rust: tests/site_bundle.rs
- Covered: 7
- "imports and reports a summary when an import is pending" — missing-feature: Rust never records the system.site_imported activity (owner + bundle name). PHP: app/Jobs/RunSiteImport.php; Rust: ActivityEvent::SiteImported defined but unused in src/jobs/run_site_import.rs and src/services/site_importer.rs.
- "records an unknown failure when no exception is given" — n/a: the Rust failed hook always receives an error; no null case.
- "runs alone, once, with a long timeout" — missing-test: #[job(tries = 1, timeout = 60.minutes())] set but unasserted; unique lock dropped per a ROADMAP Done note.

### Unit/Jobs/RunSystemUpdateTest.php (16 cases) — Rust: tests/updater.rs, tests/updates.rs
- Covered: 0
- "runs the update command when its tag is pending" — missing-test: RunSystemUpdate::handle (src/jobs/run_system_update.rs) calls updater::run when pending; tests call updater::run directly, never the job.
- "skips when no update is pending" — missing-test: pending check in handle untested.
- "skips when a different tag is pending" — missing-feature: Rust handle checks only status == pending, not that the pending tag equals the job's tag. PHP: app/Jobs/RunSystemUpdate.php handle.
- "marks the update failed when the process fails silently" — n/a: no child process; in-process updater records its own failures (ROADMAP Done note, tested in updater.rs).
- "says the site is still live when a failed update did not take it down" — n/a: Rust never enters maintenance mode (ROADMAP Done note).
- "says the site is down and where the update stopped when it died in maintenance mode" — n/a: no maintenance mode in Rust (ROADMAP Done note).
- "records nothing while another update still holds the lock" — missing-feature: Rust failed() always writes "failed"; no alreadyHandled / updateIsLocked checks. PHP: RunSystemUpdate::failed.
- "waits a minute and tries again while another site on the server is updating" — missing-test: updater::run writes pending with a waiting step and polls the server lock; path untested.
- "never retries an update whose process could not finish" — missing-test: tries = 1 set, unasserted.
- "preserves the failure recorded by the update command" — n/a: no child process; updater writes the failure itself (ROADMAP Done note).
- "records a failure when the job itself fails" — missing-test: RunSystemUpdate::failed writes failed state with the error; unasserted.
- "stays quiet when a leftover retry fails after the update already installed" — missing-feature: Rust failed() does not check whether the current version already equals the tag.
- "reports a retry that fails before the update installed" — missing-feature: Rust failed() sends no update-failed email (PHP sends SystemUpdateCompleted).
- "keeps an existing failure when the job fails afterwards" — missing-feature: Rust failed() overwrites an existing failed state and its output.
- "lets a leftover lock expire once no queued update could still be running" — missing-test: no unique jobs; duplicates stopped by the Update-now state check (updates.rs update_now_queues_the_offered_release_once), but re-queue after the stalled window untested.
- "has conservative queue settings" — missing-test: tries = 1, timeout = 180 min set, unasserted; no retryUntil/uniqueId equivalent.

### Unit/MenuIconsTest.php (2 cases) — Rust: none
- Covered: 0
- "only offers icons that ship with a Flux view" — missing-test: every MENU_ICONS entry (src/services/menu_resolver.rs) has an SVG in src/icons/data.rs, but no test checks it.
- "offers each icon once" — missing-test: MENU_ICONS entries are unique; no test checks it.

### Unit/Middleware/LocaleRedirectTest.php (6 cases) — Rust: tests/localization.rs
- Covered: 5
- "keeps a non-default locale even after the app locale has been switched to it" — missing-test: set_locale (src/http/middleware/localization.rs) compares against default_locale() from config, so the PHP bug cannot recur; no test switches the current locale first.

### Unit/Middleware/OnlyAdminsTest.php (3 cases) — Rust: tests/admin.rs
- Covered: 3

### Unit/Middleware/TrackUserAccessTest.php (1 case) — Rust: tests/auth.rs
- Covered: 1

### Unit/Models/BlockTest.php (37 cases) — Rust: tests/blocks.rs
- Covered: 18
- "resolves a cta linked to an auth page" — missing-test: resolve_references (src/blocks/view.rs) resolves auth:register via SiteSettings::resolve_auth_link; only the menu path is tested.
- "returns null for a cta linked to a disabled auth page" — missing-test: same path; no block CTA test with registration off.
- "requests webp for photos and transparent images, and jpeg for anything else" [png] — missing-test: image_format_for returns webp for .png; no block test asserts it.
- "requests webp for photos and transparent images, and jpeg for anything else" [gif] — missing-test: image_format_for returns jpg for .gif; unasserted.
- "uses the requested format over the one picked from the source" — missing-test: fm override in build_image_url untested.
- "includes a height option when one is given" — missing-test: build_image_url adds h=; untested on image_url.
- "returns null when there is no image" — missing-test: image_url None path untested.
- "resolves the image alt text, preferring caption then metadata then filename" — missing-test: image_alt (src/blocks/template.rs) implements the order; only library alt asserted.
- "looks up the library alt text once per block" — missing-test: resolve_references batches alt lookups in one query; no test counts queries or checks stale-alt replacement.
- "returns an empty alt when there is no image" — missing-test: image_alt returns ""; untested.
- "builds a poster url for images and video thumbnails, and null otherwise" — missing-test: poster_url_for asserted only for a video thumbnail.
- "resolves an uploaded video as a native source" — missing-test: video_embed handles source: upload; tests use URL sources only.
- "returns null when the video block has no source" — missing-test: video_embed None untested.
- "reduces a single rich text field to plain text" — missing-test: template::plain_text never tested on rich HTML with <br>.
- "falls back to the default locale and to an empty string for plain text fields" — missing-test: localized() fallback in src/blocks/data.rs untested for plain-text fields.
- "harvests the address into the block plain text" — missing-test: address is in PROSE_FIELDS (src/models/behaviours/seo.rs); tests only harvest body.
- "builds a srcset that keeps the height in proportion and the stored crop" — missing-test: image_srcset scales height; srcset test asserts only width and crop.
- "has no srcset when there is no image" — missing-test: image_srcset None untested.
- "drops a cta that would run a script" — missing-test: cta_url_for trims (incl. NBSP) and applies safe_url; safe_url tested directly, CTA path not.

### Unit/Models/CategoryTest.php (2 cases) — Rust: tests/models.rs, tests/categories_admin.rs
- Covered: 2

### Unit/Models/HasBlocksTest.php (6 cases) — Rust: tests/models.rs, tests/behaviours.rs
- Covered: 5
- "keeps a block whose id is not one the database gave it, instead of dropping it" — missing-test: check_blocks/update_blocks (src/services/block_editor.rs) create a block for a foreign id; no test sends one.

### Unit/Models/LocaleTest.php (4 cases) — Rust: tests/models.rs, tests/localization.rs
- Covered: 2
- "to array" — n/a: ORM serialization shape only.
- "code is unique" — missing-test: locales migration has code.unique(); no test inserts a duplicate.

### Unit/Models/MediaTest.php (22 cases) — Rust: tests/media_library.rs
- Covered: 8
- "to array" — n/a: ORM serialization shape only.
- "has size cast to integer" — n/a: ORM cast; typed field in Rust.
- "has width cast to integer" — n/a: ORM cast; typed field in Rust.
- "has height cast to integer" — n/a: ORM cast; typed field in Rust.
- "has type as MediaType enum" — n/a: ORM enum cast only.
- "has many mediables" — n/a: ORM relationship only.
- "returns temporary url for image type with expires parameter" — missing-feature: media_json returns an unsigned /storage URL; ROADMAP lists temporary URLs as still to come. PHP: app/Models/Media.php url accessor.
- "returns a medium uncropped source URL for image crop editing" — missing-feature: no w=1200 crop source; MediaCropper.vue loads the original. PHP: Media::cropSrc.
- "returns a placeholder crop source for non-image media types" — missing-feature: no crop source accessor, hence no placeholder. PHP: Media::cropSrc.
- "returns downloadUrl for non-video media" — missing-feature: no temporary download URL with attachment disposition. PHP: Media::downloadUrl.
- "returns null downloadUrl for video media" — missing-feature: no downloadUrl accessor. PHP: Media::downloadUrl.
- "returns image preview URL for image media type" — missing-test: media_store::preview_url builds w=350,h=200; unasserted.
- "returns video preview URL for video media type when thumbnail is not null" — missing-test: preview_url uses the thumbnail for non-images; untested.
- "returns preview placeholder for non-image media types when thumbnail is null" — missing-test: Rust returns null preview_url and Vue shows a type icon; untested.

### Unit/Models/MediableTest.php (6 cases) — Rust: tests/behaviours.rs
- Covered: 3
- "to array" — n/a: ORM serialization shape only.
- "belongs to media" — n/a: ORM relationship only.
- "morph to page" — n/a: ORM morph relationship only; inverse asserted in tests/models.rs.

### Unit/Models/OrderTest.php (2 cases) — Rust: tests/admin_orders.rs
- Covered: 1
- "keeps the order when its customer is deleted" — missing-test: orders.user_id is null_on_delete in the migration; no test deletes a customer with an order.

### Unit/Models/PageTest.php (6 cases) — Rust: tests/behaviours.rs
- Covered: 5
- "to array" — n/a: ORM serialization shape only.

### Unit/Models/RecordTest.php (28 cases) — Rust: tests/records.rs, tests/behaviours.rs, tests/records_admin.rs
- Covered: 15
- "casts json and enum columns" — n/a: ORM casts; typed in Rust.
- "belongs to a record type" — n/a: ORM relationship only.
- "harvests plain text from the overview field and blocks" — missing-test: Record::lead_text + HasSeo::plain_text implement it; untested on a record.
- "returns an empty string when a record has no textual content" — missing-test: HasSeo::plain_text returns ""; untested.
- "builds a primary image url from the first image-bearing field" — missing-test: Record::primary_image (src/models/record_fields.rs) + media_image_url; untested.
- "skips non-image fields and non-image media, and applies a stored crop" — missing-test: implemented in primary_image/media_image_url; untested.
- "returns null for the primary image when the record has none" — missing-test: primary_image None untested.
- "formats a money column value" — missing-test: Money branch of record_field_text::column unasserted.
- "counts attached media for a media column value" — missing-test: column counts media; only "0" for empty asserted.
- "tells whether a field has anything to show on the page" — missing-test: Record::has_field_content implemented, never called in tests.
- "counts a price field as content when there is a price, a sold mark or no stock" — missing-test: PRICE_FIELD branch of has_field_content untested.
- "gives full field values for a spreadsheet export" — missing-test: record_field_text::export only partly asserted by the CSV test (relationship incl. drafts, media filenames, datetime, translatable, untruncated text untested).
- "builds a primary image srcset that stops at the stored crop, and none without an image" — missing-test: media_image_srcset (src/services/media_urls.rs) untested on records.

### Unit/Models/RecordTypeTest.php (11 cases) — Rust: tests/records.rs, tests/records_admin.rs, tests/content_types_admin.rs, tests/block_builder.rs, tests/seo.rs
- Covered: 6
- "casts json and scalar columns" — n/a: Eloquent casts; Rust struct typed at compile time.
- "reports no media columns when none are media types" — n/a: hasMediaColumns only drives PHP eager loading; no observable behaviour.
- "resolves a field label from locale, first translation, or key" — missing-test: field_label (src/models/record_type.rs) implemented; first-translation fallback unasserted.
- "finds a field by key" — missing-test: field_by_key used via unwrap; None for a missing key unasserted.
- "detects an image-bearing field in the blueprint" — missing-test: has_image_field implemented; untested.

### Unit/Models/RoleTest.php (4 cases) — Rust: tests/roles.rs
- Covered: 4

### Unit/Models/SettingsTest.php (9 cases) — Rust: tests/settings.rs
- Covered: 5
- "boots without the cache table so artisan runs before the first migration" — missing-test: loaded() in src/services/settings.rs falls back to rows() on cache error; untested.
- "returns an empty array when the database is unreachable" — missing-test: loaded() maps a rows() error to an empty map; untested.
- "returns an empty array when the settings table is absent" — missing-test: same error-to-empty path; untested.
- "reads no settings straight from the database before the settings table exists" — missing-test: uncached uses unwrap_or_default; untested.

### Unit/Models/SlugTest.php (8 cases) — Rust: tests/models.rs, tests/records.rs
- Covered: 3
- "to array" — n/a: Eloquent toArray key list.
- "has morphTo relationship with sluggable" — missing-test: #[morph_to] sluggable in src/models/slug.rs; no test loads it (only morph name checked).
- "allows the same slug and locale under different base paths" — missing-test: unique index includes base_path; no test creates the same slug under two base paths.
- "allows same slug for different locales" — missing-test: allowed by migration; untested.
- "belongs to locale through foreign key" — missing-test: FK to locales.code exists; no test asserts an unknown locale is refused.

### Unit/Models/SubmissionTest.php (7 cases) — Rust: tests/inbox.rs, tests/dashboard.rs
- Covered: 7

### Unit/Models/TranslationTest.php (5 cases) — Rust: tests/models.rs
- Covered: 3
- "to array" — n/a: Eloquent toArray key list.
- "has morph relation to translatable" — missing-test: translatable morph_to exists; no test resolves it (only morph name checked).

### Unit/Models/UserTest.php (7 cases) — Rust: tests/roles.rs, tests/auth.rs
- Covered: 4
- "to array" — n/a: Eloquent toArray key list.
- "has initials attribute" — missing-test: initials computed in resources/js/components/ui/Avatar.vue; no test.
- "has photo_url attribute" — missing-test: photo_url in src/http/handlers/users.rs; unasserted.

### Unit/Notifications/AdminInviteTest.php (1 case) — Rust: tests/users.rs
- Covered: 1

### Unit/Notifications/BackupFailedTest.php (3 cases) — Rust: tests/backups.rs, tests/offsite_backups.rs
- Covered: 0
- "goes to every channel it was routed to, and to mail otherwise" — missing-test: notify_failure (src/services/backups.rs) emails and posts to Slack; only email count asserted.
- "builds a branded failure mail with the reason" — missing-test: subject/reason/backups URL built in notify_failure; only send count and off-site subject asserted.
- "builds a slack message with the reason escaped" — missing-test: Slack escaping in notify_failure untested.

### Unit/Notifications/BookingNotificationsTest.php (5 cases) — Rust: tests/bookings.rs
- Covered: 2
- "tells the visitor about a cancellation without a link to change it" — missing-test: BookingUpdate::new (src/services/booking_messages.rs) sends the cancelled wording with empty manage_url; cancelled email never rendered in tests.
- "alerts the owner by email and Slack, with a refund button for a paid cancellation" — missing-feature: no "Refund the payment" button (refund=1 order link) on a paid cancellation. PHP: app/Notifications/BookingAlert.php refundUrl(); Rust: BookingAlert::new has no refund URL (ROADMAP deferred it until Stripe, which has landed).
- "leaves the refund button out once the order was refunded" — missing-feature: same missing refund button, so no refunded check.

### Unit/Notifications/SlackWebhookChannelTest.php (4 cases) — Rust: tests/forms.rs, tests/app_integrations.rs
- Covered: 2
- "does nothing for notifiables without a webhook route" — missing-test: src/jobs/post_submission_to_slack.rs returns Ok with no URL; nothing asserts no post.
- "propagates webhook failures" — missing-test: non-2xx maps to Err in PostSubmissionToSlack::handle; untested.

### Unit/Notifications/SubmissionAutoReplyTest.php (2 cases) — Rust: tests/forms.rs
- Covered: 1
- "falls back to a short reply when the form has no wording or is gone" — missing-test: SubmissionAutoReply::new (src/services/submissions.rs) has the fallback subject/body; untested.

### Unit/Notifications/SubmissionReceivedTest.php (12 cases) — Rust: tests/forms.rs
- Covered: 4
- "omits the fields and message blocks from the slack payload when empty" — missing-test: slack_payload in src/services/submissions.rs skips empty sections; untested.
- "builds a tabular mail with the named form, fields and message" — missing-test: rows() maps booleans to Yes/No and drops empty/unlabeled values; tests check only two filled values.
- "falls back to a generic subject and omits reply-to without a form name or email" — missing-test: subject() fallback and reply_to None untested.
- "brands the mail with the site title, from name and sign-off" — missing-feature: Rust mail header/footer come from the framework layout using APP_NAME, not the site title + year. PHP: mail theme uses the site title.
- "shows the header logo in the mail when it is a raster image" — missing-feature: Rust mail header only uses MAIL_LOGO_URL, never the logo_header setting. PHP: mail layout uses SettingsService::mailLogo.
- "shows the wire-up logo in the mail when no header logo is set" — missing-feature: no Wire Up mail-logo fallback (PHP: images/wire-up-mail-logo.png).
- "falls back to the brand name in the mail for an svg logo" — missing-feature: no SVG-to-brand-name logic in Rust mail layout.
- "shows a link the visitor typed as plain text, not a working link" — missing-test: Rust mails are escaped MiniJinja HTML (resources/views/mail/submission-received.html); no test checks visitor links stay inert.

### Unit/Notifications/SystemUpdateCompletedTest.php (6 cases) — Rust: tests/updater.rs
- Covered: 2
- "builds a failure mail with the step, output and recovery hint" — missing-test: updater::notify includes step and last output; only subject asserted (artisan up hint n/a: no maintenance mode).
- "omits the output line when there is none" — missing-test: notify sets output None when empty; untested.
- "tells the owner the site stayed live when the update stopped before maintenance mode" — missing-test: "still live" wording in notify; body never asserted.
- "tells the owner the site was put back on the previous version after a rollback" — missing-test: rollback wording in notify; a_failed_migration_puts_the_previous_version_back does not assert the email.

### Unit/Providers/AppServiceProviderTest.php (1 case) — Rust: none
- Covered: 0
- "binds localization singleton" — n/a: Laravel container binding mechanics.

### Unit/RecordTypePresetsTest.php (4 cases) — Rust: tests/content_types_admin.rs
- Covered: 0
- "returns the built-in presets in order" — missing-test: record_type_presets::all (src/services/record_type_presets.rs); only count 7 and first = product asserted.
- "finds a preset by key and returns null otherwise" — missing-test: presets sent whole to Vue (src/http/handlers/content_types.rs); no lookup-by-key test.
- "builds every preset with valid field definitions" — missing-test: record_type_presets::field builds the full key set; unasserted.
- "applies sensible field defaults to presets" — missing-test: product/event field flags in all(); untested.

### Unit/SeoServiceTest.php (13 cases) — Rust: tests/seo.rs, tests/behaviours.rs, tests/share_images.rs
- Covered: 6
- "harvests plain text from a block across prose fields and strips tags" — missing-test: template::plain_text / Page::plain_text exist; behaviours.rs checks one field only.
- "decodes html entities and non-breaking spaces in harvested text" — missing-test: no test covers &amp; or &nbsp;.
- "concatenates block text into a page excerpt and limits length" — missing-test: excerpt limit asserted on one block; concatenation not asserted.
- "falls back to the site default share image, as a jpeg, when a page has none" — missing-test: og_image_url (src/services/seo.rs) falls back to default_og_image_url; no test sets default_og_image.
- "returns no share image when neither the page nor the site provides one" — missing-test: og_image_url None unasserted.
- "prefers the page own og_image over the site default and keeps it a jpeg" — missing-test: og_image precedence unasserted.
- "includes the organization logo in the json-ld graph" — missing-test: Organization logo from logo_header implemented; seo.rs never sets a logo.

### Unit/SettingsServiceTest.php (81 cases) — Rust: tests/settings.rs, tests/theme.rs, tests/site_layout.rs, tests/auth.rs, tests/block_builder.rs
- Covered: 64
- "returns an empty string when no contact email is configured" — missing-test: SiteSettings::contact_email returns "" via string(); unasserted.
- "returns an empty string when no google analytics id is configured" — missing-test: google_analytics_id returns ""; unasserted.
- "skips link items without a url and items without a label" — missing-test: MenuResolver::resolve_item drops empty URLs; only the empty-label half asserted.
- "returns an empty array when no menu is saved" — missing-test: MenuResolver::menu returns empty; unasserted.
- "returns an empty array when the current default-locale menu has no items" — missing-test: locale_menu_items returns empty; unasserted.
- "skips malformed (non-array) menu entries" — missing-test: menu filters non-objects; untested.
- "skips a page item whose page has no slug for the current locale" — missing-test: menu_page_urls skips empty slugs; untested.
- "returns an empty array for an unknown location" — missing-test: menu returns empty for unknown key; only menu_for_display("missing") asserted.
- "prefers the current locale menu over the default" — missing-test: locale_menu_items prefers current-locale items; only fallback tested.
- "returns no social links when none are saved" — missing-test: social_links returns empty; unasserted.
- "builds a favicon url applying a stored crop" — missing-test: favicon_url crop variant; only uncropped asserted.
- "resolves auth link sentinels to their route urls" — missing-test: SiteSettings::resolve_auth_link implemented; never called in tests.
- "resolves an auth page menu item to its route url" — missing-test: resolve_item routes auth: page_ids; no test checks auth:login → /login.
- "resolves the seeded welcome page as the homepage on a fresh install" — missing-feature: Rust seeds no default content. PHP: database/migrations/2026_07_05_000000_seed_default_content.php; Rust: nothing in database/migrations or seeders.
- "falls back to the wire-up logo for the mail header when no logo is set" — missing-feature: no mailLogo. PHP: SettingsService::mailLogo; Rust: nothing in src/services/site_settings.rs (ROADMAP left it for the mail step).
- "uses no mail logo for an svg header logo" — missing-feature: no mailLogo (same gap).
- "uses the raster header logo for the mail header" — missing-feature: no mailLogo (same gap).

### Unit/SiteStylesheetTest.php (1 case) — Rust: none
- Covered: 0
- "keeps every Flux component the public site renders in the site stylesheet" — n/a: Flux/Tailwind @source tooling; Rust site renders no Flux.

### Unit/SocialIconsTest.php (1 case) — Rust: none
- Covered: 0
- "has both icon variant files for every configured social platform" — missing-test: public/images/socials holds variants for SOCIAL_PLATFORMS (src/services/site_settings.rs); no test checks the files exist.

### Unit/StructuredDataTest.php (3 cases) — Rust: tests/seo.rs
- Covered: 3

### Unit/TestDatabaseGuardTest.php (3 cases) — Rust: none
- Covered: 0
- "allows the suite to run on the sqlite connection" — n/a: PHP TestCase database guard (test tooling).
- "refuses to run the suite against a real database" — n/a: PHP test tooling.
- "allows a mysql or postgres database set aside for tests" — n/a: PHP test tooling.

### Unit/ThemePresetsTest.php (7 cases) — Rust: tests/theme.rs
- Covered: 7

### Unit/Traits/HasMediaTest.php (20 cases) — Rust: tests/behaviours.rs, tests/editor_media.rs
- Covered: 14
- "defines a MorphToMany relationship with the Media model" — n/a: Eloquent relation class only.
- "will return a placeholder image if no image is found" — missing-feature: HasMedia::image (src/models/behaviours/media.rs) returns Option, never falls back to image_service::placeholder(). PHP: app/Traits/HasMedia.php image(fallback: true); no PHP caller uses the fallback.
- "will return null if no image is found and fallback is false" — missing-test: HasMedia::image returns None for a missing role; unasserted.
- "gets media alt text" — missing-test: HasMedia::image_alt_text exists; never called in tests.
- "only syncs the targeted role and locale slot" — missing-test: sync_media_for_role deletes by owner/role/locale only; no test checks another role survives.
- "skips media items missing an id when syncing" — missing-feature: editor_media::parse_items rejects the whole list when an id is missing, rather than skipping the item as PHP syncMediaForRole does.

### Unit/Traits/HasSlugsTest.php (16 cases) — Rust: tests/behaviours.rs
- Covered: 9
- "has a morphMany relationship with page model" — n/a: Eloquent relation class only.
- "generates slugs from multiple attributes" — missing-test: set_slugs joins SLUG_ATTRIBUTES (src/models/behaviours/slugs.rs); every model uses ["title"], no multi-attribute test.
- "generates slugs from enum cased attributes" — missing-feature: Rust slug sources are translation rows only; enum/cast columns cannot feed a slug. PHP: HasSlugs::slugAttributes (no model uses it).
- "tries the slug again when another save claims it at the same moment" — missing-test: store_unique_slug retries on unique violation; race not simulated.
- "gives up after three tries so a persistent conflict still surfaces" — missing-test: STORE_ATTEMPTS limit untested.
- "returns correct slug for specific locale" — missing-test: HasSlugs::slug_in exists; never called in tests.
- "throws exception when slug attribute does not exist" — missing-feature: unknown slug attribute yields an empty slug with no error. PHP: HasSlugs throws InvalidArgumentException.

### Unit/Traits/HasTranslationsTest.php (13 cases) — Rust: tests/behaviours.rs
- Covered: 9
- "has a morphMany relationship with page model" — n/a: Eloquent relation class only.
- "has MorphOne relationship for current locale translation" — n/a: Eloquent relation class only.
- "has title as default translated attribute" — missing-test: trait default TRANSLATED_ATTRIBUTES = ["title"] exists; Page and Record override it, default untested.
- "keeps translations intact when updating unrelated attributes on a fresh instance" — missing-test: Rust updates never write translations, but no test updates status on a fresh model and checks translations_for("title").

### Unit/Traits/HasUserstampsTest.php (7 cases) — Rust: tests/behaviours.rs
- Covered: 6
- "keeps updated_by unchanged when userstamping is stopped before an update" — missing-test: stamp_updating returns early while paused; no update inside without_userstamps is tested.

### Unit/Traits/WithSortingTest.php (7 cases) — Rust: tests/pages_admin.rs, tests/admin_orders.rs
- Covered: 2
- "toggles direction when sorting by same field" — n/a: Livewire component state; the toggle is in Vue sortBy() (e.g. resources/js/pages/Pages/Index.vue); server-side whitelisting/direction covered.
- "toggles direction back to asc after desc" — n/a: Livewire component state; toggle lives in Vue sortBy().
- "resets to asc when sorting by different field" — n/a: Livewire component state; toggle lives in Vue sortBy().
- "can handle multiple field switches" — n/a: Livewire component state; toggle lives in Vue sortBy().
- "preserves field when toggling direction multiple times" — n/a: Livewire component state; toggle lives in Vue sortBy().
