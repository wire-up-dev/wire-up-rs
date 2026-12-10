Totals: covered 148, missing-test 156, missing-feature 2, n/a 17, unsure 0

### Feature/MaintenanceModeTest.php (3 cases) — Rust: none
- Covered: 0
- "keeps serving the admin while the site is down for maintenance" — n/a: ROADMAP self-update note says the Rust app has no maintenance mode (atomic binary swap).
- "keeps serving the livewire endpoint while the site is down for maintenance" — n/a: Livewire endpoint, and no maintenance mode in Rust (ROADMAP).
- "still takes the public site down for maintenance" — n/a: no maintenance mode in Rust by design (ROADMAP self-update and `wireup:update:complete` notes).

### Feature/MarkdownContentTest.php (11 cases) — Rust: tests/seo.rs, tests/previews.rs, tests/page_cache.rs
- Covered: 5
- "renders a code block as a fenced markdown code block" — missing-test: src/blocks/markdown.rs (BlockType::Code) drops an invalid language to a bare fence, but only `bash` is asserted (seo.rs agents_asking_for_markdown_get_markdown).
- "serves the home page as markdown" — missing-test: src/http/handlers/site.rs `render` serves markdown for the home page; no test requests `/` with Accept text/markdown.
- "renders media, listing and contact blocks as markdown" — missing-test: contact-form, YouTube links, uploaded video, location email and image-less text-image are implemented in src/blocks/markdown.rs but not asserted.
- "renders item-based blocks as markdown and skips empty items" — missing-test: feature-cards, pricing description/features/CTA, team bio/website and skipping empty stats/pricing/team items are not asserted.
- "falls back to the record description when there is no overview" — missing-test: src/services/content_markdown.rs falls back to the description; untested.
- "returns 404 markdown-side for an unknown record type prefix" — missing-test: no markdown request to an unknown `/{type}/{slug}`.

### Feature/MediaSelectorTest.php (4 cases) — Rust: tests/block_media.rs, tests/site_settings_admin.rs
- Covered: 2
- "keeps media that was stored with only a source path" — missing-test: `editor_block_media` in src/services/block_media.rs resolves multiple source-only items with metadata and order; only a single item is asserted.
- "fills in the file details of media saved with only its id and source" — missing-test: `editor_background` in src/services/editor_media.rs rebuilds filename and preview; only `form.favicon.id` is asserted.

### Feature/MemberOnlyContentTest.php (16 cases) — Rust: tests/previews.rs, tests/behaviours.rs, tests/seo.rs, tests/page_editor.rs, tests/records.rs, tests/share_images.rs
- Covered: 10
- "serves the markdown representation of a members-only page to a member" — missing-test: `markdown_for` in src/http/handlers/site.rs serves members; only the guest 404 is asserted.
- "marks a members-only page as noindex" — missing-test: src/services/seo.rs (around line 117) adds it; not asserted.
- "shows the members-only control in the editors only when sign-ups are on" — missing-test: the `members` prop in pages.rs and records.rs is not asserted.
- "hydrates the members-only flag in the page editor" — missing-test: `form.members_only` from content_editor.rs is not asserted.
- "persists the members-only flag from the record editor" — missing-test: records_admin.rs never sends `members_only`.
- "leaves members-only content out of search results and share images for guests" — missing-test: members-only records in search, and members seeing them (`is_guest` in site_search_query.rs), are not asserted.

### Feature/MorphFactoriesTest.php (1 case) — Rust: none
- Covered: 0
- "attaches factory-made slugs, translations and media links to their page" — n/a: factories-only PHP tooling.

### Feature/NewsletterTest.php (29 cases) — Rust: tests/forms.rs, tests/app_integrations.rs, tests/inbox.rs, tests/webhooks.rs, tests/block_builder.rs
- Covered: 16
- "subscribes Mailchimp members straight away when confirmation is off" — missing-test: `status_if_new: subscribed` is not asserted.
- "creates the Kit subscriber, then adds them to the form" — missing-test: `subscribe_to_kit` is untested.
- "stops at the first Kit error and reports it" — missing-test.
- "marks outages and rate limits as worth retrying, and refusals as final" — missing-test: 429, connection errors, and `type` omitted under double opt-in are not asserted.
- "only counts as connected with a known service and a key" — missing-test: `newsletter::provider` rejection is untested.
- "records a successful sync on the submission and does not sync it twice" — missing-test: the job's skip of already-synced and missing submissions is untested.
- "retries an outage with growing pauses, then records the failure" — missing-test: the 60/300 s backoff and the final failure after 5 tries are not asserted.
- "records a job that dies mid-retry as failed" — missing-test: `SubscribeToNewsletter::failed` is untested.
- "renders the block copy and falls back to friendly defaults" — missing-test: placeholders, privacy note, layout and alignment in newsletter.html.
- "shows whether a sign-up reached the newsletter service in the Inbox" — missing-test: the synced "Added to …" label is not asserted.
- "shows no newsletter status on other messages" — missing-test.
- "connects Buttondown without a list ID" — missing-test: clearing list_id and the success message in app_integrations.rs.
- "explains where to find the key and list for each service" — n/a: static copy in NewsletterIntegration.vue (present).

### Feature/OffsiteBackupsTest.php (18 cases) — Rust: tests/offsite_backups.rs
- Covered: 8
- "copies into the bucket root when no folder is set" — missing-test.
- "keeps the off-site copy when the backup is deleted on the server" — missing-test.
- "does nothing when off-site storage is not connected" — missing-test: `copy_new_backup` returning None is untested.
- "explains failures that did not come from the storage provider in plain words" — missing-test: `offsite_backups::reason` is untested; PHP's `Code: Message` form depends on the S3 disk's error text.
- "lists off-site copies newest first and remembers the list for a while" — missing-test: the 10-minute cache and its reset after a copy.
- "says when a backup cannot be saved after downloading it" — missing-test.
- "says when an off-site copy cannot be read" — missing-test.
- "marks a copy that has been going for too long as stalled" — missing-test: the 70-minute `stalled` state.
- "builds an S3 disk for the saved bucket" — missing-test: `Connection::disk` with region `auto` and path-style.
- "explains why trying again could not copy the backup" — missing-feature: the job messages in src/jobs/copy_backup_offsite.rs are untested, and there is no `ShouldBeUnique` equivalent (`retry_offsite` in src/http/handlers/backups.rs queues during a running copy).

### Feature/OgImageTest.php (24 cases) — Rust: tests/share_images.rs, tests/seo.rs
- Covered: 12
- "keeps an uploaded share image ahead of the generated one" — missing-test.
- "falls back to the site default when no browser can make a card" — missing-test: the SEO fallback to `default_og_image` when no card exists.
- "never puts the generated card in the media library" — missing-test.
- "runs the job for each published locale" — missing-test: `GenerateShareImage` is only asserted as queued, never run.
- "makes and serves a card for a record too" — missing-test.
- "runs the job for a record" — missing-test.
- "does nothing when the job runs for content that is gone" — missing-test.
- "reports what it had to skip" — missing-test: the "Skipped …" output of `wireup:og:generate`.
- "logs nothing when the server has no headless browser" — n/a: resvg replaces Playwright (ROADMAP).
- "still logs a card that fails for another reason" — n/a: browser-only failure path.
- "leaves no temporary html behind" — n/a: resvg writes no HTML.
- "keeps one job per piece of content on the queue" — n/a: ROADMAP says `WithoutOverlapping` is deliberately not ported.

### Feature/OrderAbilitiesBackfillTest.php (3 cases) — Rust: none
- Covered: 0
- "lets existing administrators view and fulfil orders" — n/a: migration backfill for old PHP installs.
- "leaves an administrator role whose order access was already chosen" — n/a: migration backfill.
- "does nothing on a site without an administrator role" — n/a: migration backfill.

### Feature/OrderFulfillmentTest.php (10 cases) — Rust: tests/shop.rs, tests/admin_orders.rs
- Covered: 10

### Feature/OrderNotificationsTest.php (10 cases) — Rust: tests/shop.rs
- Covered: 3
- "falls back to the sending address for the owner and skips the customer while email is not set up" — missing-test: the owner fallback to the from address is not asserted.
- "sends nothing to the owner when no address is known" — missing-test.
- "writes the owner email with the items, address and a link to the order" — missing-test: `OrderReceived` content and reply-to.
- "delivers the order alert through the slack channel" — missing-test: `PostOrderToSlack` is never run.
- "writes the customer receipt with the totals and replies to the site contact" — missing-test.
- "writes the customer receipt in their language with the owner's own wording" — missing-test.
- "writes a guest owner email without a reply-to address" — missing-test.

### Feature/OrderRefundsTest.php (16 cases) — Rust: tests/admin_orders.rs
- Covered: 15
- "only cancels orders still waiting for payment" — missing-test: `orders::cancel` refusing non-pending orders and cancelling sessionless ones.

### Feature/PageCacheTest.php (9 cases) — Rust: tests/page_cache.rs, tests/site_settings_admin.rs
- Covered: 7
- "gives a cached page the visitor’s own csrf token for livewire" — missing-test: the CSRF placeholder swap in page_cache.rs.
- "clears the copies when an item sells out or comes back, but not for an ordinary stock change" — missing-test: the sell-out and restock flushes in orders.rs.

### Feature/PageContentTest.php (106 cases) — Rust: tests/blocks.rs, tests/forms.rs, tests/theme.rs, tests/site_layout.rs, tests/booking_site.rs
- Covered: 24
- Every item below is missing-test. The markup exists in resources/views/site/blocks (spot-checked with grep), but no Rust test asserts it:
- "renders an inline badge span from rich-text content on the public page"
- "renders a code block with escaped code, a language class, filename and copy control"
- "renders the contact form block with its present fields and submit label"
- "hides a blank label when a placeholder is set and keeps an accessible name"
- "falls back to the default label when both label and placeholder are blank"
- "renders custom field labels and placeholders and respects the field order"
- "arranges fields across the two columns by their per-field column choice in split layout"
- "can place a custom field ahead of the built-in fields"
- "renders text blocks gracefully when no image is selected"
- "renders an image when a block has one"
- "falls back to theme colors for an inherited hero gradient"
- "applies separate heading and subheading colors" (only the heading colour is asserted)
- "renders hero CTA buttons with resolved links"
- "omits hero CTA buttons that are disabled or incomplete"
- "renders a full-screen hero image as a cover <img> with alt text"
- "renders a fit-content hero image inline and boxed for container width"
- "renders a hero background video that loops, mutes and hides controls"
- "renders separate desktop and mobile hero crops in a picture element"
- "wraps a block with an anchor id target"
- "renders a rich text-image heading and resolves its CTA links"
- "renders a location block with an embedded map and contact details"
- "renders rich text in the location address"
- "keeps the line breaks of an address that was saved as plain text"
- "hides the location address when it holds no readable text"
- "builds the directions link from the plain text of a rich text address"
- "shows the location directions button only when enabled, labelled and linkable" (the hidden cases)
- "drops accordion items that have no title and no body"
- "switches the accordion indicator"
- "plays a gallery video inline when the lightbox is disabled"
- "renders an uploaded video as a native player with a poster"
- "derives the video aspect ratio from the uploaded file"
- "falls back to 16:9 when an auto video has no stored dimensions"
- "falls back to 16:9 for a custom video aspect that is not a pair of numbers"
- "constrains a portrait video derived from the file"
- "renders testimonials content in every layout"
- "renders a testimonial avatar with alt text"
- "drops testimonials with no quote and no author"
- "fills cards with the card token by default and honors a per-block color override"
- "renders sponsors content in every layout"
- "wraps a sponsor logo in a new-tab link and shows the name when enabled"
- "scales columns and logo size per tier in the grouped layout"
- "drops sponsors with no logo"
- "renders feature cards with their image, title and body"
- "renders a full-width feature card image with the chosen height and rounded corners"
- "omits the image rounding class when the toggle is off"
- "keeps feature card images at their own proportions unless a shape is chosen"
- "fills the card width with a shaped feature card image that bleeds to the card edges"
- "keeps a shaped feature card image inside the card when cards have no background"
- "stretches the button link over the card only when whole-card links are on and the card has a button"
- "keeps links inside a clickable feature card body above the card link"
- "renders an icon instead of the image when a feature card is set to icon"
- "renders nothing for a feature card icon that is not in the allowed set"
- "keeps a feature card that carries only an icon"
- "renders a feature card button that links and opens in a new tab"
- "drops feature cards with no image, title or body"
- "serves separate desktop and mobile crops for a photo"
- "wraps a photo in a new-tab link when one is set and goes full-bleed"
- "frames a photo with a hairline border and a deep shadow when the frame is on"
- "leaves an unframed photo on the default soft shadow"
- "frames a full-bleed photo without rounding its corners"
- "omits the photo section image when none is selected"
- "renders call-to-action buttons with resolved links and variant styles"
- "omits buttons with no text or no link"
- "omits the audio block when no file is selected"
- "omits downloads with no resolvable file"
- "renders a rich text block with heading and body, honouring narrow width and a centred column"
- "omits the rich text block when it has no content"
- "renders a stats block and drops empty stats"
- "renders stats as cards or with vertical dividers"
- "renders a divider with the chosen thickness and the theme divider colour"
- "renders the team block in each layout"
- "uses a full-bleed portrait card with a gradient scrim in the team overlay layout"
- "renders a pricing block with a highlighted plan, features and a button"
- "pads only the blocks that have a background, sized to the spacing setting"
- "gives the hero content generous vertical padding so it is not cramped"
- "styles bullet lists inside a feature card body"
- "styles bullet lists inside a text and image body"
- "left-anchors a left-aligned narrow rich text block inside the full container"
- "keeps a centre-aligned narrow rich text block off the left edge"
- "renders a heading the editor style picker wrote into block body copy"
- "does not mark a block heading field as prose, so its size stays the heading token"
- "keeps a theme-token text colour in block copy"

### Feature/PageLayoutTest.php (19 cases) — Rust: tests/site_layout.rs
- Covered: 8
- "keeps custom css inside its style tag even when the closing tag is split" — missing-feature (security): the single-pass `</style` removal in `sanitize_custom_css` (src/models/behaviours/layout.rs) lets `</sty</stylele><script>` break out. Page layout CSS should go through `theme_css::for_style_tag` (replace `<` with `\3C `), as in PHP's app/Services/ThemeCss.php.
- "applies a fixed background image" — missing-test: `background-attachment:fixed` from site_view.rs body_style and `bg-cover` are not asserted.
- "omits the fixed attachment when no image is set" — missing-test.
- "renders a selected menu in the sidebar using its per-menu display settings" — missing-test.
- "renders the card background and padding only when the menu enables it" — missing-test.
- "marks the current page item as active in the sidebar" — missing-test.
- "renders a toggle button and drawer for a toggleable sidebar menu on mobile" — missing-test.
- "shows the current location on the toggle button as group and item" — missing-test.
- "opens a right-positioned toggle menu from the right and aligns its button" — missing-test.
- "renders a horizontal nav on mobile for a stack-above-content menu" — missing-test.
- "omits an empty selected menu from the sidebar" — missing-test.

### Feature/PageTest.php (10 cases) — Rust: tests/site_layout.rs, tests/previews.rs, tests/behaviours.rs, tests/seo.rs
- Covered: 10

### Feature/PasskeysTest.php (18 cases) — Rust: tests/passkeys.rs
- Covered: 12
- "refuses a passkey that was never asked for" — missing-test: `register` returning None without session state.
- "refuses a passkey made for another site" — missing-test.
- "rejects a passkey sign-in with a forged signature or the wrong origin" — missing-test: the wrong-origin variant (the forged signature is covered).
- "shows passkeys on the site account page and the admin security screen" — missing-test.
- "names an unnamed passkey after its password manager" — n/a: ROADMAP documents that webauthn-rs gives no AAGUID label; the "Passkey" default is covered.
- "clears an earlier passkey error when a new attempt starts" — n/a: Livewire error-bag state.

### Feature/PrivateDocumentsTest.php (16 cases) — Rust: tests/media_uploads.rs, tests/media_library.rs, tests/blocks.rs, tests/editor_media.rs
- Covered: 6
- "moves a document and its preview between the public and private disks" — missing-test: the move back from private to public.
- "only makes documents private" — missing-test: `set_privacy` ignoring images.
- "still marks a document private when its file is missing" — missing-test.
- "links private documents to the admin instead of the public storage folder" — missing-test: `file_url` and `preview_url` for private media.
- "deletes a private document from the private disk" — missing-test.
- "answers 404 when a private document file is missing" — missing-test.
- "keeps private documents out of download blocks and record pages" — missing-test: the record field filter in record_fields.rs (the downloads-block half is covered).
- "offers the private switch for documents only" — n/a: Vue-only toggle.
- "asks the library for a private upload from a private document field" — n/a: Livewire event plumbing; the private upload itself is covered.
- "imports a document privately over MCP" — n/a: Phase 6 (MCP) is on hold.
