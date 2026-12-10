Totals: covered 241, missing-test 193, missing-feature 14, n/a 17, unsure 0

### Feature/RecordFieldPlacementTest.php (12 cases) — Rust: tests/records.rs, tests/seo.rs, tests/shop.rs
- Covered: 5
- "formats each kind of value for visitors" — missing-test: src/services/record_view.rs value_view/text_view handle multi-select, date-only, number, textarea and boolean "No", and skip empty values. records.rs a_record_page_renders_its_fields_in_main_and_sidebar only asserts url, email, colour, tags, Yes, money and a same-day range.
- "shows an event that runs over several days as one range" — missing-test: value_view builds the multi-day range, but no Rust test uses a multi-day event.
- "strips scripts from rich text fields and labels the ones that are not the description" — missing-test: script stripping is asserted; the label on rich-text fields other than the overview is not.
- "shows photos, galleries, videos, audio, documents and linked records" — missing-test: record_view field_view renders galleries, video, audio, documents (with size) and crops; only photo and relationship fields are asserted.
- "falls back to the description when the overview is empty" — missing-test: text_view falls back, but Rust only tests a type without an overview field.
- "shows the price with the buy box on a sellable type, and the buy box on its own when the price is hidden" — missing-test: shop.rs record_pages_show_the_buy_box_and_the_header_shows_the_cart covers the shown price; the standalone buy box (loose_buy_box) is not asserted.
- "puts the buy box in the sidebar when the price is hidden and the sidebar has fields" — missing-test: resources/views/site/records/layout.html implements it; no test checks it.

### Feature/RecordLayoutTest.php (6 cases) — Rust: tests/site_layout.rs
- Covered: 1
- "shows the site chrome on a record page by default" — missing-test: site::render_record passes record.resolved_layout() to site_view::build; no record-page test asserts header and footer.
- "hides the header and footer on a record page when configured" — missing-test: same code path; page_layout_options_shape_the_document tests pages only.
- "applies a background colour to a record page" — missing-test: tested for pages only.
- "applies a background image to a record page" — missing-test: normalize_layout is unit-tested, but no rendered page or record asserts background-image/attachment.
- "injects a record page custom css and neutralises style-tag breakout" — missing-test: tested for pages only.

### Feature/RecordTest.php (20 cases) — Rust: tests/records.rs, tests/previews.rs, tests/admin_routes.rs
- Covered: 9
- "renders the product layout with category, heading, description, price and computed discount" — missing-test: price_view computes the discount and field.html shows it; no test asserts the discount or regular price.
- "includes videos in the product gallery" — missing-test: gallery_item handles video items; no test renders a record gallery.
- "renders the team member layout with photo, role and bio" — missing-test: the team-member TEMPLATE_PLACEMENTS entry (src/models/record_type.rs) is not exercised.
- "renders the project layout with client, overview and link host" — missing-test: project template placements are not exercised.
- "renders a photo in the default layout when the type has one" — missing-test: DEFAULT_TEMPLATE_PLACEMENTS (photo in sidebar) is not asserted on a rendered page.
- "returns 404 for a scheduled record with a future publish date" — missing-test: site::record filters with published_in_locale; no record test uses a future published_at.
- "does not resolve a record under a different type prefix" — missing-test: only an unknown prefix is tested.
- "returns 404 for a record not published in the current locale" — missing-test: published_in_locale is tested for pages only (behaviours.rs).
- "shows a Sold badge on a product page when the sold field is on" — missing-test: price_view and field.html implement it; untested.
- "hides the Sold badge on a product page when the sold field is off" — missing-test: untested.
- "shows the Sold badge on a product page that has no price" — missing-test: price_view keeps the view for a sold item without a price; untested.

### Feature/RedirectsTest.php (9 cases) — Rust: tests/redirects.rs, tests/bot_block.rs
- Covered: 9

### Feature/RefreshSettingsBeforeEachJobTest.php (2 cases) — Rust: none
- Covered: 0
- "gives a long-running queue worker the settings saved since it started" — missing-test: src/services/settings.rs reads settings through #[laravel::once] per context, so each job sees fresh settings; no test runs a job after a settings change.
- "leaves a job running inside the request alone" — n/a: PHP copies settings into config() and must not clobber per-request overrides; Rust has no config copy of settings.

### Feature/RelationshipFieldTest.php (10 cases) — Rust: tests/records.rs, tests/records_admin.rs, tests/content_types_admin.rs
- Covered: 3
- "links records from the record editor and stores their ids in order" — missing-test: record_editor::normalize_ids keeps order and drops duplicates, but the test saves a single id.
- "refuses records of another type and more than one link when only one is allowed" — missing-test: the wrong-type error is asserted; the one-link limit is not.
- "asks for a target before a linked records field can be filled" — missing-test: editor_fields sends linkable=false without a target type; no test asserts it.
- "lists linked titles in the admin, but only published ones on cards, pages and markdown" — missing-test: the page is covered; record_field_text::column's all-versus-published split and the markdown line are not.
- "keeps a content type that other types link to, but lets a type that only links to itself go" — missing-test: record_types::delete refuses types in linked_from_other_types; the only delete test covers record counts.
- "lets agents create linked records fields and fill them with ids of the right type" — n/a: MCP tools (Phase 6 on hold).
- "lists linked records in the records table without a query per row" — missing-feature: PHP batches the linked-record lookup; Rust src/http/handlers/records.rs calls record_field_text::column per row, one query per record (ROADMAP Done note says "no eager loading yet", a postponement, not a deliberate difference).

### Feature/RenameWireUpTranslationsMigrationTest.php (3 cases) — Rust: none
- Covered: 0
- "carries saved rewordings of strings that named Wire-Up over to the new spelling, in every language" — n/a: data backfill migration for old PHP installs.
- "keeps a rewording already saved under the new spelling" — n/a: same backfill migration.
- "does nothing on a site without saved rewordings" — n/a: same backfill migration.

### Feature/RestrictDeletingInUseMigrationTest.php (3 cases) — Rust: tests/models.rs
- Covered: 1
- "refuses to delete a language that still has content" — missing-test: slugs, translations and mediables locale foreign keys are restrict_on_delete (database/migrations 2026_12_08_000004/5/6); no test deletes a locale with content.
- "restricts every content foreign key that used to cascade" — missing-test: all four restrict keys exist; only the record type one is exercised (models.rs a_record_type_in_use_cannot_be_deleted).

### Feature/RevisionsTest.php (9 cases) — Rust: tests/behaviours.rs, tests/page_editor.rs, tests/revision_history.rs
- Covered: 6
- "labels changes made through the MCP server as an AI agent" — n/a: Phase 6 on hold (MCP server).
- "labels changes made by the in-admin assistant" — n/a: Phase 6 on hold (AI assistant).
- "names an editor whose account is gone as someone" — missing-test: src/services/revision_history.rs returns "Someone" for a missing user; untested.

### Feature/RobotsTest.php (5 cases) — Rust: tests/seo.rs
- Covered: 4
- "marks the seeded welcome page noindex by default" — missing-feature: Rust seeds no default welcome page (database/seeders only roles and a test user; src/console/install.rs creates no pages). PHP: database/migrations/2026_07_05_000000_seed_default_content.php.

### Feature/SeedDefaultContentTest.php (3 cases) — Rust: tests/models.rs
- Covered: 0
- "seeds the default content under the configured default locale" — missing-feature: no default content (welcome page, blocks, home_page_id) is seeded. PHP: database/migrations/2026_07_05_000000_seed_default_content.php; Rust: nothing in database/ or src/console/install.rs.
- "marks the configured default locale active when seeding locales" — missing-test: the locales migration (2026_12_08_000001) activates APP_LOCALE, but models.rs only checks the en default.
- "falls back to english when the configured locale is not in the catalog" — missing-test: the same migration falls back to en; untested.

### Feature/SeoTest.php (27 cases) — Rust: tests/seo.rs, tests/page_cache.rs
- Covered: 14
- "emits canonical, Open Graph and JSON-LD on a public page" — missing-test: resources/views/site/meta.html outputs og:description, which no test asserts (canonical, og:title and WebPage are).
- "uses the site default share image when a page has none" — missing-test: og_image_url in src/services/seo.rs falls back to default_og_image; untested on a rendered page.
- "skips published pages with no slug in the llms exports" — missing-test: llms_txt/llms_full_txt skip content without a URL; untested.
- "embeds block-level structured data in the page JSON-LD" — missing-test: src/blocks/schema.rs builds AudioObject and price-less Offers; seo.rs covers LocalBusiness, Person and a priced Offer only.
- "emits a VideoObject using the default share image as thumbnail" — missing-test: schema.rs video falls back to fallback_image; the test only uses a poster.
- "lists published records in the sitemap and omits drafts and noindexed records" — missing-test: published_records filters drafts, noindex and members-only; the sitemap test only checks types without detail pages.
- "lists records grouped by type in llms.txt and dumps their content in llms-full.txt" — missing-test: grouping is asserted; record description and field content in llms-full.txt are not.
- "emits per-record canonical, robots and WebPage JSON-LD on a published record" — missing-test: src/services/record_schema.rs builds Service nodes; no test checks a service record's canonical, og tags, WebPage and Service.
- "emits Person structured data with a job title for a team member record" — missing-test: record_schema.rs sets jobTitle; untested.
- "renders a noindex robots tag for a page-level noindex record" — missing-test: robots checks is_noindex for records too; only pages are tested.
- "skips published records with no slug in the llms index" — missing-test: llms_txt drops records without a URL; untested.
- "leaves pages that are only published in another language out of llms.txt" — missing-test: published_pages(true) filters by default locale; untested for llms.txt.
- "serves a page whose address only starts with admin" — missing-test: no test requests a slug such as /administration.

### Feature/ShopServiceTest.php (5 cases) — Rust: tests/shop.rs
- Covered: 5

### Feature/SiteChromeTest.php (30 cases) — Rust: tests/site_layout.rs, tests/theme.rs
- Covered: 9
- "renders the header and footer on a public page" — missing-test: footer.html renders the "Made with Wire Up" credit and header.html has data-site-header; neither is asserted on a normal page.
- "renders an icon-only header link with its label as the accessible name" — missing-test: the nav macro in resources/views/site/components.html adds aria-label; only the resolver's icon_svg is tested.
- "renders the header menu for the active locale" — missing-test: locale_menu_items (src/services/menu_resolver.rs) picks the current locale; tests cover only the default-locale fallback.
- "applies the configured logo and navigation sizes in the header" — missing-test: site_view::header reads header_logo_size/nav_size/nav_hover; nothing asserts the classes.
- "never underlines a button menu item on hover, whatever the nav hover style" — missing-test: buttons get hover:opacity-90 in the nav macro; untested.
- "omits the language switcher when only one locale is active" — missing-test: language_picker renders only for more than one language; untested.
- "renders social links only for the platforms that are set" — missing-test: the footer test checks a set platform appears, not that unset ones are missing.
- "reflects the selected layout variants and sticky header" — missing-test: data-layout is asserted; the sticky top-0 class from header_sticky is not.
- "links the footer credit next to the Wire Up credit in every footer layout" — missing-test: the footer_credit macro links credit_url in all four layouts; untested.
- "shows the footer credit as plain text without a link" — missing-test: footer_credit renders a span without a URL; untested.
- "leaves the footer credit out until one is set" — missing-test: no test asserts data-footer-credit is absent by default.
- "overlays a transparent header" — missing-test: header.html uses absolute positioning and drops the header background when header_transparent; untested.
- "emits paired theme-color metas for light and dark, and a single one when dark is off" — missing-test: site/meta.html and src/services/seo.rs emit paired or single metas; seo.rs only checks one exists.
- "renders a badge on a header menu item in its chosen colour" — missing-test: badge text and badge_color are asserted; the rendered colour class is not.
- "leaves out the badge markup when a menu item has no badge" — missing-test: the badge macro renders nothing for empty text; untested.
- "keeps the columns footer flat when the menu has no headings" — missing-test: footer.html's flat nav for heading-less menus is untested.
- "refuses requests that try to rewrite the header or footer menus" — n/a: Livewire locked properties; Rust renders menus server-side with no client state.
- "skips anything in a menu that is not a menu item" — missing-test: MenuResolver::menu filters with is_object(); no test feeds scalar junk.
- "does not report a refused update to a locked property" — n/a: Livewire exception reporting only.
- "points the language switcher at each language's own address for the page" — missing-test: site_view::languages uses per-page language_urls from handlers/site.rs; only tested on the home page.
- "leaves menu pages out of a language they are not published in" — missing-test: menu_page_urls filters with Page::published_in_locale; untested.

### Feature/SiteExportTest.php (9 cases) — Rust: tests/site_bundle.rs
- Covered: 9

### Feature/SiteImportTest.php (21 cases) — Rust: tests/site_bundle.rs
- Covered: 21

### Feature/StoreMediaFileActionTest.php (13 cases) — Rust: tests/media_uploads.rs, tests/media_import.rs
- Covered: 5
- "ignores a thumbnail that is not a data uri or carries no payload" — missing-test: store_thumbnail in src/services/media_store.rs drops non-image thumbnails (Rust takes the thumbnail as a second upload, per ROADMAP); no test sends one.
- "sanitises svg content stored under another extension and saves it as svg" — missing-feature: PHP detects SVG from the bytes and saves promo.svg; Rust only recognises SVG by the .svg extension (infer has no SVG matcher), so SVG named promo.html is refused. PHP: app/Actions/StoreMediaFileAction.php.
- "stores a file under the extension of its detected type, not the name it was given" — missing-test: media_store.rs extension_for turns GIF bytes named shell.php into .gif; untested.
- "prefers a caller supplied mime type over sniffing the file" — n/a: ROADMAP media note (2026-12-09) documents byte-only typing; the route takes no caller MIME type.
- "fails with a friendly message when a heic image cannot be converted" — missing-test: UploadError::Heic refuses every HEIC with a friendly message; untested.
- "keeps a rotated phone photo upright when converting it" — missing-feature: HEIC to JPEG conversion with orientation is not ported (ROADMAP lists it as not done, optional libheif). PHP: app/Actions/StoreMediaFileAction.php.
- "stores a png renamed to heic as the png it is, without converting it" — missing-test: bytes detected as PNG are saved as .png; untested.
- "refuses a disallowed file renamed to heic instead of converting it" — missing-test: HTML bytes named .heic are refused; untested.

### Feature/StripeWebhookTest.php (6 cases) — Rust: tests/stripe.rs, tests/shop.rs, tests/admin_orders.rs
- Covered: 5
- "fulfils the order when stripe reports a completed or cleared checkout" — missing-test: src/services/stripe.rs handles checkout.session.async_payment_succeeded with completed; no test sends that event.

### Feature/SubscriptionTest.php (16 cases) — Rust: tests/subscriptions.rs
- Covered: 16

### Feature/SystemTasksScheduleTest.php (3 cases) — Rust: tests/schedule.rs
- Covered: 0
- "starts updates, backups and imports from the scheduler every minute, one run at a time" — missing-test: src/console/mod.rs runs queue:work --queue=system --stop-when-empty every minute with a 70-minute overlap lock (no --tries=1, unlike PHP); untested.
- "only starts the system worker when there is system work waiting" — missing-test: the system_jobs_waiting condition in src/console/mod.rs is untested.
- "gives every repeating task a lock that clears within its own interval" — missing-test: the without_overlapping_for locks exist; untested.

### Feature/TranslatableFormMessagesTest.php (7 cases) — Rust: tests/localization.rs, tests/translations_admin.rs
- Covered: 0
- "offers the reachable framework messages for translation" — missing-feature: the catalogue has no "Form messages" group. PHP: app/Services/UiStrings.php; Rust src/services/ui_strings.rs only scans templates. ROADMAP localization Done note postpones the group "until the visitor forms"; not in "Deliberately not ported".
- "already offered the throttle message through the scanned sign-in strings" — missing-feature: the throttle message is the Rust constant auth::THROTTLED, never a t("...") in a template, so it is not in the catalogue and the translations admin refuses it.
- "leaves out rules the site never uses" — missing-feature: depends on the absent "Form messages" group.
- "keeps the scanned interface strings alongside them" — missing-feature: scanned groups exist but no "Form messages" group beside them.
- "lets an owner translate a validation message for another language" — missing-test: handlers call localization::t_with("The :attribute field is required.", ...) (src/http/handlers/forms.rs, content_types.rs, src/services/record_editor.rs); no test stores a translation for one.
- "shows the owner translation in a real admin form error" — missing-feature: categories use the literal key t("The name field is required.") (src/services/categories.rs), so translating the generic required message never reaches that form, unlike PHP's single validation.required key.
- "surfaces the translated throttle message on the sign-in form" — missing-test: src/http/handlers/auth.rs passes THROTTLED through localization::t; tests/auth.rs only asserts English.

### Feature/TrustedProxiesTest.php (2 cases) — Rust: tests/pages_admin.rs (partial)
- Covered: 0
- "ignores forwarded addresses unless the proxy in front is trusted" — missing-test: src/app.rs trusts only 127.0.0.1 and ::1; pages_admin.rs tests a spoofed X-Forwarded-Proto but not that X-Forwarded-For from an untrusted address is ignored for the client IP.
- "uses the visitor address a trusted proxy such as Cloudflare forwards" — missing-feature: trusted proxies are hard-coded to loopback in src/app.rs (middleware.trust_proxies); no TRUSTED_PROXIES setting for * or CIDR ranges. PHP: config/trustedproxy.php.

### Feature/TurnstileTest.php (9 cases) — Rust: tests/forms.rs, tests/app_integrations.rs
- Covered: 2
- "asks Cloudflare about the token and passes only what it accepts" — missing-test: the request body (secret, response, remoteip) and the accepted result are not asserted. Rust: src/services/turnstile.rs verify.
- "lets forms through when Cloudflare cannot be reached or has a server error" — missing-test: only the 503 case is asserted; the connection failure and warning logs are not.
- "sends a contact message once Cloudflare accepts the token" — missing-test: no test submits a contact form with an accepted token while Turnstile is connected.
- "protects signing in, signing up and resetting a password" — missing-feature: Rust auth pages and handlers have no Turnstile widget or check (nothing in src/http/handlers/auth.rs or resources/views/auth). PHP: app/Services/Turnstile.php used by the auth pages.
- "signs in once Cloudflare accepts the token" — missing-feature: same gap; login never verifies a token.
- "connects, tests and disconnects Turnstile from the integrations screen" — missing-test: connect and accepted/rejected toasts are covered; site-key trimming, the TS02 hint, the "Could not reach Cloudflare" toast and disconnecting are not.
- "requires both keys and checks their format" — missing-test: connect_turnstile implements the site-key format message and required secret; untested.

### Feature/TwoFactorTest.php (35 cases) — Rust: tests/two_factor.rs, tests/account.rs, tests/admin_account.rs, tests/activity_log.rs, tests/auth.rs
- Covered: 23
- "leaves an existing secret alone unless forced" — missing-test: only the non-forced path of two_factor::enable is asserted.
- "does nothing when disabling for a user who never turned it on" — missing-test: two_factor::disable on a fresh user is untested.
- "rejects an empty submission" — missing-test: two_factor::verify returns false for an empty code; untested.
- "rejects a timed code when no secret is stored" — missing-test: verify_code returns false without a secret; untested.
- "rejects a recovery code when none are stored" — missing-test: untested.
- "abandons an unconfirmed setup" — missing-test: account::cancel_two_factor exists; no test hits /account/two-factor/cancel.
- "reveals recovery codes on request" — missing-test: account::show_recovery_codes checks the password; untested.
- "keeps two-factor on and the codes hidden without the password" — missing-feature: PHP refuses regenerating recovery codes until they were revealed with the password; Rust src/http/handlers/account.rs regenerate_recovery_codes regenerates for any confirmed user without that check.
- "refuses two-factor changes while viewing the site as someone else" — missing-test: the handlers call account::refused, but the only impersonation test covers account deletion.
- "never blocks a member from the site when two-factor is required" — missing-test: the middleware is admin-only, but no test signs in a member with the setting on.
- "saves the staff two-factor requirement from general settings" — missing-test: tests/site_settings_admin.rs submits false and never asserts it was stored.
- "switches back to the authenticator code input" — n/a: Livewire component state; Rust uses ?mode=recovery and both inputs are covered in tests/two_factor.rs.

### Feature/WebhooksTest.php (9 cases) — Rust: tests/webhooks.rs, tests/forms.rs, tests/shop.rs
- Covered: 6
- "waits for the database to commit before sending anything" — missing-test: webhooks::dispatch uses queue dispatch that waits for commit; no test commits or rolls back a transaction.
- "sends an order each time its status really changes" — missing-test: orders.rs status_webhook sends order webhooks; tests only check one push after paying twice, not the refunded event, unchanged status, or payload.
- "retries a failed delivery with growing pauses, then gives up and logs it" — missing-test: src/jobs/deliver_webhook.rs retries after 60s then 300s over 5 tries and logs system.webhook_failed; untested.

### Feature/Site/AgentWrittenBlockContentTest.php (8 cases) — Rust: tests/blocks.rs
- Covered: 6
- "reads a scalar block field and falls back for anything else" — missing-test: plain/scalar in src/blocks/template.rs fall back for non-scalars; no unit test checks the fallback values.
- "returns an empty string when a translatable field holds an array" — missing-test: text in src/blocks/template.rs returns "" for a non-scalar locale value; only the render sweep (status 200) exercises it.

### Feature/Site/BlockHeadingTest.php (16 cases) — Rust: tests/blocks.rs
- Covered: 14
- "leaves the record title as the only h1 when a hero sits on a record" — missing-test: hero.html defaults to h2 when block.owner == "record"; no test renders a hero on a record.
- "keeps the heading wrapper class hook that custom CSS depends on" — missing-test: heading_html in site/blocks/partials.html emits text-(length:--wire-heading-size); no block render test asserts it.

### Feature/Site/BookingBlockTest.php (20 cases) — Rust: tests/booking_site.rs, tests/booking_payments.rs, tests/bookings.rs
- Covered: 8
- "skips the service step when there is only one and fills in a signed-in member" — missing-test: the prefill is tested; the booking's user_id link to the member (handlers/booking_site.rs book) is not.
- "refuses bots, rushed submissions, staff acting as a member and repeat attempts" — missing-test: bots and rushed submissions are covered; the impersonation refusal and "Too many attempts" limit are not.
- "shows times in the visitor's zone and keeps to the months that can be booked" — missing-test: the visitor time zone is covered; booking_picker::month clamping to the booking window is not.
- "shows one step at a time and lets the visitor go back to change a choice" — n/a: step handling lives in the Vue wizard (BookingWizard.vue).
- "keeps a single service on its time step" — n/a: step handling lives in the Vue wizard.
- "lines its heading up on the left unless it is set to the center, and keeps the steps centered" — missing-test: booking.html adds text-center only when data.centered; untested.
- "tells the visitor when Stripe cannot start the payment and frees the time" — missing-test: freeing the time is covered; the "Payment is not available right now" message is not.
- "lets go of the earlier unpaid time when the visitor books again" — missing-test: booking_actions::release_previous_hold does it; untested.
- "keeps the new booking going when Stripe cannot let go of the earlier one" — missing-test: release_previous_hold reports and carries on; untested.
- "offers no times until the availability has been saved" — missing-test: bookings.rs offers no slots unless availability_is_set; tests only check the flags.
- "keeps an older time zone name the browser reports" — missing-test: bookings::valid_timezone accepts older zone names; untested.
- "limits how many free bookings can be made from one address in an hour" — missing-test: the booking-address:{ip} limit in handlers/booking_site.rs is untested.

### Feature/Site/CollectionBlockTest.php (32 cases) — Rust: tests/records.rs, tests/block_builder.rs, tests/blocks.rs
- Covered: 10
- "places the view-more button in the carousel header" — missing-test: collection.html implements it; untested.
- "omits draft records from a collection block" — missing-test: the query filters with published_in_locale; no collection test includes a draft.
- "renders the collection block controls (incl. the image toggle) in the editor" — n/a: editor control markup only.
- "renders the optional view-more button below the records" — missing-test: untested.
- "shows record images when the toggle is on" — missing-test: record_view::cards implements it; untested.
- "hides record images when the toggle is off" — missing-test: untested.
- "renders a true boolean field as a badge on the card instead of Yes text" — missing-test: record_view::card implements badges; untested.
- "omits the badge on the card when the boolean field is false" — missing-test: untested.
- "renders boolean badges on list-layout cards too" — missing-test: untested.
- "renders a translatable boolean badge from the active locale value" — missing-test: untested.
- "renders nothing for a related collection sitting on a page" — missing-test: record_collection_query::record_type_id returns None without a current record; untested.
- "leaves collection cards unpainted by default" — missing-test: untested.
- "paints the cards with a chosen background and text colour" — missing-test: only color::style is unit-tested, not the rendered card.
- "paints carousel cards too, but never the list layout" — missing-test: untested.
- "keeps a var() card colour, which carries no colon" — missing-test: color::safe allows var(), but the unit test only checks rgb().
- "dims the description by default and stops when asked" — missing-test: dimText untested.
- "moves the extra fields under the title" — missing-test: fieldPosition untested.
- "crops card images to a landscape frame by default" — missing-test: image shapes untested.
- "frames card images in the chosen shape" — missing-test: untested.
- "shows the whole card image on a backdrop when the fit is contain" — missing-test: untested.
- "keeps the square list thumbnail and applies only the image fit" — missing-test: untested.
- "applies the image shape and fit to carousel and paginated cards" — missing-test: untested.

### Feature/Site/ContactFormTest.php (17 cases) — Rust: tests/forms.rs
- Covered: 11
- "falls back to the mail from address when nothing else is set" — missing-test: site_forms::recipients falls back to the mail-from address; only the contact-email fallback is tested.
- "stores the submission but sends nothing when no recipient can be resolved" — missing-test: submissions::create skips email without recipients; untested.
- "validates custom fields of each type" — missing-test: number and required-checkbox validation exist in src/http/handlers/forms.rs; only the invalid select option is asserted.
- "sends the visitor an automatic reply in their language without what they wrote" — missing-test: send_auto_reply uses the submission locale; the test is English-only and does not check the message and name are left out.
- "skips the automatic reply when it is off, there is no address or email is not set up" — missing-test: the three checks in send_auto_reply are not each tested with auto-reply on.
- "thanks the visitor in a card the width of the form it replaces" — missing-test: width and panel classes in resources/views/site/blocks/contact-form.html are not asserted.

### Feature/Site/CookieConsentTest.php (4 cases) — Rust: tests/site_layout.rs
- Covered: 0
- "loads analytics and custom code straight away while consent is off" — missing-test: custom code is asserted, but no test checks the Google Analytics gtag script (resources/views/site/head-scripts.html).
- "holds analytics and custom code back until the visitor accepts" — missing-test: held-back custom code and the banner are asserted; analytics and the accept/decline hooks are not.
- "shows the owner's wording in the visitor's language" — missing-test: cookie_consent_text handles per-language text with fallback; the test is English-only.
- "offers the cookie settings link in every footer layout" — missing-test: the link renders in all four layouts; only columns is asserted.

### Feature/Site/CssHooksTest.php (4 cases) — Rust: none
- Covered: 0
- "gives each kind of card its own class alongside the shared one" — missing-test: wire-card--collection/--feature/--testimonial/--stat exist in the templates; untested.
- "keeps emitting the block and record hooks custom CSS targets" — missing-test: data-block is asserted in blocks.rs; the anchor id, --wire-heading-size and wire-prose are not.
- "names an export bundle after the site" — missing-test: site_exporter::bundle_name slugifies the title; export_import.rs only checks ".zip".
- "falls back to a generic bundle name when the title cannot be slugified" — missing-test: bundle_name falls back to "site"; untested.

### Feature/Site/DividerBlockTest.php (6 cases) — Rust: tests/blocks.rs
- Covered: 1
- "draws a solid line in the theme divider colour by default" — missing-test: site/blocks/divider.html defaults to var(--wire-divider) and 2px; only rendered empty in the sweep.
- "draws each line style" — missing-test: fade-edges, fade-right, fade-left, dotted and dashed are implemented; untested.
- "takes its thickness from the size" — missing-test: thin 1px and thick 3px; untested.
- "falls back to a solid line for a style an agent invented" — missing-test: choice(...) fallback in divider.html; untested.
- "drops the container so a full-width line runs edge to edge" — missing-test: divider.html drops the container width for full; untested.

### Feature/Site/DraftPreviewTest.php (14 cases) — Rust: tests/previews.rs
- Covered: 12
- "refuses a preview link minted for a different page" — missing-test: the signed route covers the slug (src/services/previews.rs); no test swaps the slug.
- "opens a members-only draft, because the owner shared the link deliberately" — missing-test: site.rs page skips the members-only redirect for signed previews; untested.

### Feature/Site/LogoSurfaceTest.php (4 cases) — Rust: tests/theme.rs
- Covered: 3
- "keeps the light-ink logo for dark-scheme visitors when dark mode is off" — missing-test: SiteSettings::logos_for_surface falls back to the light palette without a dark one; no test uses theme_dark none.

### Feature/Site/PageSpacingTest.php (8 cases) — Rust: tests/blocks.rs
- Covered: 3
- "leaves space above a first block that is not a full-width hero" — missing-test: page_content_from (src/blocks/view.rs) adds space_top; no test asserts pt-16.
- "spaces a page whose hero is held to the container" — missing-test: view.rs treats width container as not full-width; untested.
- "sizes the space from the block spacing setting" — missing-test: the spacing test turns space_top off, so pt-12/pt-20 are never asserted.
- "keeps the usual spacing below a hero with flush switched off" — missing-test: view.rs honours flush false; untested.
- "still skips the top space for a hero with flush switched off" — missing-test: full_width_hero ignores flush; untested.

### Feature/Site/RecordCollectionTest.php (6 cases) — Rust: tests/records.rs
- Covered: 3
- "renders a paginated collection in page preview when the block is unsaved (no id)" — missing-test: previews render draft blocks through page_content_from, but no preview test includes a paginated collection.
- "delegates to the record-collection livewire component when paginated" — n/a: Livewire delegation only; paged rendering is covered.
- "keeps its settings out of the visitor’s reach and stops loading more after twenty pages" — n/a: Livewire locked properties and page count; Rust loads one page per GET (ROADMAP Done note).

### Feature/Site/RecordNavBlockTest.php (3 cases) — Rust: tests/records.rs
- Covered: 2
- "renders nothing for a prev/next block sitting on a page" — missing-test: blocks/data.rs record_nav returns null links on a page; untested.

### Feature/Site/RecordSearchTest.php (13 cases) — Rust: tests/records.rs
- Covered: 6
- "groups results by type with totals when a query is submitted" — missing-test: totals are asserted; the perType cap is not.
- "ignores a non-string search param from the url without erroring" — missing-test: no test sends an array search parameter.
- "caps the submitted query length" — missing-test: blocks/data.rs search truncates to 100 characters; untested.
- "locks the block config props against client tampering" — n/a: Livewire locked properties.
- "crops result images to a landscape frame by default" — missing-test: image shapes in search results untested.
- "frames result images in the chosen shape and shows them whole" — missing-test: untested.
- "keeps the square list thumbnail for results and applies only the image fit" — missing-test: untested.

### Feature/Site/RecordTypePagesTest.php (12 cases) — Rust: tests/records.rs, tests/previews.rs, tests/seo.rs
- Covered: 8
- "leaves unreachable records out of site search" — missing-test: site_search_query skips types without a detail page; untested.
- "renders collection cards unlinked when there is no detail page" — missing-test: record_view::card sets no URL; untested.
- "lists unreachable records without links in the markdown rendering" — missing-test: blocks/markdown.rs collection links only detail-page types; seo.rs asserts only the linked case.
- "leaves an unpublished record out of the listing" — missing-test: the type index test has no drafts.

### Feature/Site/RichTextLayoutTest.php (6 cases) — Rust: none
- Covered: 0
- "keeps a narrow column flush left" — missing-test: site/blocks/rich-text.html emits max-w-2xl without auto margin; untested.
- "centres a narrow column" — missing-test: mx-auto; untested.
- "pushes a narrow column to the right" — missing-test: ms-auto; untested.
- "never centres the text itself, which the editor toolbar handles" — missing-test: no text-center on the container; untested.
- "keeps toolbar text alignment in the body" — missing-test: no test checks a style="text-align: center" paragraph survives update_blocks and renders.
- "falls back to a left column for an alignment it does not know" — missing-test: choice(...) fallback in rich-text.html; untested.

### Feature/Site/TwoColumnBlocksTest.php (18 cases) — Rust: tests/blocks.rs
- Covered: 1
- "splits the two columns evenly by default" — missing-test: text-image.html defaults to md:grid-cols-2; untested.
- "widens the side that is asked for, following the image position" — missing-test: columnSplit and reverseLayout map to 2fr/3fr grids; untested.
- "falls back to an even split for an unknown value" — missing-test: choice(...) in text-image.html; untested.
- "keeps the image at its own shape and radius by default" — missing-test: untested.
- "crops the image to a chosen ratio" — missing-test: ratio_classes map; untested.
- "takes a chosen image radius" — missing-test: imageRadius; untested.
- "paints the section a chosen colour when it has a background" — missing-test: section_style via color_style; untested.
- "ignores block colours when the background is off" — missing-test: untested.
- "gives the location block the same split and section colours" — missing-test: location.html has them; untested.
- "keeps the hero at its derived type scale and faded subheading by default" — missing-test: hero.html default scale and opacity-90; untested.
- "takes exact hero type sizes and drops the derived scale" — missing-test: headingSize, subheadingSize, dimSubheading; untested.
- "gives the hero an exact height, and ignores one outside the range" — missing-test: min-height is asserted; the 120 to 2000 range rejection is not.
- "keeps a hero colour alongside an exact size" — missing-test: the blocks.rs hero uses an out-of-range size, so only the colour is asserted.
- "scrolls feature cards in a carousel and shows a block button" — missing-test: feature-cards.html renders a data-carousel-track and button; carousel is asserted only for testimonials.
- "keeps feature cards in a grid by default" — missing-test: sm:grid-cols-2 default; untested.
- "panels the contact form without painting the section" — missing-test: panelBg, rows, submitAlign in contact-form.html/form-parts.html; untested.
- "leaves the contact form unpanelled with five rows by default" — missing-test: untested.
