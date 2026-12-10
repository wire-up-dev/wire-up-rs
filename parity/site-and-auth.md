Totals: covered 111, missing-test 113, missing-feature 5, n/a 5, unsure 0

### Feature/Auth/LoginTest.php (14 cases) — Rust: tests/auth.rs, tests/activity_log.rs
- Covered: 9
- "allows login attempts when under rate limit threshold" — missing-test: `login()` in src/http/handlers/auth.rs checks the 5-per-minute limit, but no test logs in successfully after four failures.
- "clears rate limiter on successful authentication" — missing-test: `login()` calls `rate_limit::clear`; no test asserts the counter resets.
- "uses correct throttle key based on email and IP" — missing-test: `throttle_key()` builds `login:{email}|{ip}`; no test shows a second email can still log in while the first is locked.
- "redirects authenticated non-admin users away from login" — missing-test: `signed_in_users_skip_the_guest_pages` calls `assert_redirect()` but never checks the "/" target.
- "redirects authenticated admin users away from login" — missing-feature: PHP sends staff to admin.dashboard. Rust's `RedirectIfAuthenticated` (src/routes/web.rs) sends every signed-in user to "/".

### Feature/Auth/LogoutTest.php (2 cases) — Rust: tests/auth.rs
- Covered: 2

### Feature/Auth/PasswordResetTest.php (14 cases) — Rust: tests/auth.rs
- Covered: 6
- "fails with non-existent email" — missing-test: `reset_password()` returns `RESET_LINK_INVALID` for an unknown email; no test uses one.
- "requires email" — missing-test: the `required` rule on email is untested.
- "requires password" — missing-test: the `required` rule on password is untested.
- "requires password confirmation" — missing-test: the `confirmed` rule is untested.
- "requires matching password confirmation" — missing-test: same `confirmed` rule, untested.
- "throttles reset link requests after five attempts" — missing-test: `send_reset_link()` allows 5 requests per 5 minutes per email and IP; no test reaches the limit.
- "still shows the generic status when the reset mail cannot be sent" — missing-test: `send_reset_link()` logs the error and still flashes the status; no test forces the send to fail.
- "throttles password reset attempts after five tries" — missing-test: `reset_password()` counts the attempt before checking the token; no test makes six attempts.

### Feature/Auth/RegisterTest.php (13 cases) — Rust: tests/auth.rs
- Covered: 4
- "requires name" — missing-test: untested.
- "requires email" — missing-test: untested.
- "requires valid email" — missing-test: untested.
- "requires password" — missing-test: untested.
- "requires password confirmation" — missing-test: untested.
- "requires matching password confirmation" — missing-test: untested.
- "redirects authenticated non-admin users away from registration" — missing-test: no test requests /register while signed in.
- "redirects authenticated admin users away from registration" — missing-feature: staff are sent to "/" instead of the admin dashboard.
- "throttles registration attempts after five tries" — missing-feature: `register()` only counts an attempt after `ValidRequest<Register>` passes, so the five invalid attempts in the PHP test never count.

### Feature/Site/AgentWrittenBlockContentTest.php (8 cases) — Rust: tests/blocks.rs
- Covered: 6
- "reads a scalar block field and falls back for anything else" — missing-test: `plain` in src/blocks/template.rs implements this; no test calls it on lists, numbers or missing values.
- "returns an empty string when a translatable field holds an array" — missing-test: template `text` implements this; the survive test only checks that the page renders.

### Feature/Site/BlockHeadingTest.php (16 cases) — Rust: tests/blocks.rs
- Covered: 14
- "leaves the record title as the only h1 when a hero sits on a record" — missing-test: hero.html defaults to h2 when the owner is a record; no test puts a hero on a record.
- "keeps the heading wrapper class hook that custom CSS depends on" — missing-test: `heading_html` in partials.html emits `text-(length:--wire-heading-size)`; no test asserts it on a block heading.

### Feature/Site/BookingBlockTest.php (20 cases) — Rust: tests/booking_site.rs, tests/booking_payments.rs, tests/bookings.rs
- Covered: 8
- "skips the service step when there is only one and fills in a signed-in member" — missing-test: no test checks that `book()` stores the signed-in member's user_id.
- "asks for a phone number only when the block wants one" — missing-test: the fallback from an unknown phone setting to optional is untested.
- "refuses bots, rushed submissions, staff acting as a member and repeat attempts" — missing-test: `book()` refuses impersonating staff and applies a per-IP attempt limit; neither is tested.
- "shows times in the visitor's zone and keeps to the months that can be booked" — missing-test: the clamp for a month past the booking horizon is untested.
- "lines its heading up on the left unless it is set to the center, and keeps the steps centered" — missing-test: untested.
- "lets go of the earlier unpaid time when the visitor books again" — missing-test: `release_previous_hold` is untested.
- "keeps the new booking going when Stripe cannot let go of the earlier one" — missing-test: untested.
- "offers no times until the availability has been saved" — missing-test: the `availability_is_set()` flag is tested, but no test asserts that no slots come back.
- "keeps an older time zone name the browser reports" — missing-test: untested.
- "limits how many free bookings can be made from one address in an hour" — missing-test: the per-address limit is untested.
- "shows one step at a time and lets the visitor go back to change a choice" — n/a: step state lives in BookingWizard.vue.
- "keeps a single service on its time step" — n/a: same client-side step logic.

### Feature/Site/CollectionBlockTest.php (32 cases) — Rust: tests/records.rs, tests/block_builder.rs
- Covered: 10
- "places the view-more button in the carousel header" — missing-test: untested.
- "omits draft records from a collection block" — missing-test: the collection tests never add a draft.
- "renders the optional view-more button below the records" — missing-test: untested.
- "shows record images when the toggle is on" — missing-test: untested.
- "hides record images when the toggle is off" — missing-test: untested.
- "renders a true boolean field as a badge on the card instead of Yes text" — missing-test: the cards build `badges`, but no test checks them.
- "omits the badge on the card when the boolean field is false" — missing-test: untested.
- "renders boolean badges on list-layout cards too" — missing-test: untested.
- "renders a translatable boolean badge from the active locale value" — missing-test: untested.
- "renders nothing for a related collection sitting on a page" — missing-test: untested.
- "leaves collection cards unpainted by default" — missing-test: untested.
- "paints the cards with a chosen background and text colour" — missing-test: untested.
- "paints carousel cards too, but never the list layout" — missing-test: untested.
- "keeps a var() card colour, which carries no colon" — missing-test: the colour test never uses var().
- "dims the description by default and stops when asked" — missing-test: untested.
- "moves the extra fields under the title" — missing-test: untested.
- "crops card images to a landscape frame by default" — missing-test: untested.
- "frames card images in the chosen shape" — missing-test: untested.
- "shows the whole card image on a backdrop when the fit is contain" — missing-test: untested.
- "keeps the square list thumbnail and applies only the image fit" — missing-test: untested.
- "applies the image shape and fit to carousel and paginated cards" — missing-test: untested.
- "renders the collection block controls (incl. the image toggle) in the editor" — n/a: the control labels are Vue editor markup; the record-type options are covered in block_builder.rs.

### Feature/Site/ContactFormTest.php (17 cases) — Rust: tests/forms.rs
- Covered: 11
- "falls back to the mail from address when nothing else is set" — missing-test: untested.
- "stores the submission but sends nothing when no recipient can be resolved" — missing-test: untested.
- "validates custom fields of each type" — missing-test: number and required-checkbox validation are untested; only the select case is.
- "sends the visitor an automatic reply in their language without what they wrote" — missing-test: tests use English only and never check that the visitor's name and message are left out.
- "skips the automatic reply when it is off, there is no address or email is not set up" — missing-test: only the "off" case is tested.
- "thanks the visitor in a card the width of the form it replaces" — missing-test: tests check the thank-you text but not the card's width or panel style.

### Feature/Site/CookieConsentTest.php (4 cases) — Rust: tests/site_layout.rs
- Covered: 1
- "loads analytics and custom code straight away while consent is off" — missing-test: no Rust test checks the Google Analytics tag.
- "shows the owner's wording in the visitor's language" — missing-test: only an English message is tested; per-field language and fallback are not.
- "offers the cookie settings link in every footer layout" — missing-test: only the "columns" footer is tested.

### Feature/Site/CssHooksTest.php (4 cases) — Rust: none
- Covered: 0
- "gives each kind of card its own class alongside the shared one" — missing-test: the templates emit the `wire-card--*` classes; no test checks them.
- "keeps emitting the block and record hooks custom CSS targets" — missing-test: no test checks the block anchor id or the `wire-prose` class.
- "names an export bundle after the site" — missing-test: `bundle_name` in src/services/site_exporter.rs is never called in a test.
- "falls back to a generic bundle name when the title cannot be slugified" — missing-feature: Rust transliterates "日本語" to `ri-ben-yu`, so the "site" fallback never fires for it.

### Feature/Site/DividerBlockTest.php (6 cases) — Rust: tests/blocks.rs (colour sanitizer only)
- Covered: 1
- "draws a solid line in the theme divider colour by default" — missing-test: untested.
- "draws each line style" — missing-test: untested.
- "takes its thickness from the size" — missing-test: untested.
- "falls back to a solid line for a style an agent invented" — missing-test: untested.
- "drops the container so a full-width line runs edge to edge" — missing-test: untested.

### Feature/Site/DraftPreviewTest.php (14 cases) — Rust: tests/previews.rs
- Covered: 12
- "refuses a preview link minted for a different page" — missing-test: no test swaps the slug in a signed link.
- "opens a members-only draft, because the owner shared the link deliberately" — missing-test: untested.

### Feature/Site/LogoSurfaceTest.php (4 cases) — Rust: tests/theme.rs
- Covered: 3
- "keeps the light-ink logo for dark-scheme visitors when dark mode is off" — missing-test: no test sets theme_dark to none.

### Feature/Site/PageSpacingTest.php (8 cases) — Rust: tests/blocks.rs
- Covered: 3
- "leaves space above a first block that is not a full-width hero" — missing-test: no test checks pt-16.
- "spaces a page whose hero is held to the container" — missing-test: untested.
- "sizes the space from the block spacing setting" — missing-test: no test checks pt-12 or pt-20.
- "keeps the usual spacing below a hero with flush switched off" — missing-test: untested.
- "still skips the top space for a hero with flush switched off" — missing-test: untested.

### Feature/Site/RecordCollectionTest.php (6 cases) — Rust: tests/records.rs
- Covered: 3
- "renders a paginated collection in page preview when the block is unsaved (no id)" — missing-test: no preview test includes a paginated collection.
- "delegates to the record-collection livewire component when paginated" — n/a: Livewire delegation; Rust paginates with plain `?page=` requests, which are covered.
- "keeps its settings out of the visitor's reach and stops loading more after twenty pages" — missing-feature: Rust has no 20-page cap on Load more. The locked-property part is n/a.

### Feature/Site/RecordNavBlockTest.php (3 cases) — Rust: tests/records.rs
- Covered: 2
- "renders nothing for a prev/next block sitting on a page" — missing-test: untested.

### Feature/Site/RecordSearchTest.php (13 cases) — Rust: tests/records.rs
- Covered: 7
- "ignores a non-string search param from the url without erroring" — missing-test: untested.
- "caps the submitted query length" — missing-test: the 100-character cap is untested.
- "crops result images to a landscape frame by default" — missing-test: untested.
- "frames result images in the chosen shape and shows them whole" — missing-test: untested.
- "keeps the square list thumbnail for results and applies only the image fit" — missing-test: untested.
- "locks the block config props against client tampering" — n/a: Livewire locked properties.

### Feature/Site/RecordTypePagesTest.php (12 cases) — Rust: tests/records.rs, tests/previews.rs, tests/seo.rs
- Covered: 8
- "leaves unreachable records out of site search" — missing-test: the search test only uses types that have detail pages.
- "renders collection cards unlinked when there is no detail page" — missing-test: no collection test uses a type without detail pages.
- "lists unreachable records without links in the markdown rendering" — missing-test: untested.
- "leaves an unpublished record out of the listing" — missing-test: the listing test never adds a draft.

### Feature/Site/RichTextLayoutTest.php (6 cases) — Rust: none
- Covered: 0
- "keeps a narrow column flush left" — missing-test: untested.
- "centres a narrow column" — missing-test: untested.
- "pushes a narrow column to the right" — missing-test: untested.
- "never centres the text itself, which the editor toolbar handles" — missing-test: untested.
- "keeps toolbar text alignment in the body" — missing-test: untested.
- "falls back to a left column for an alignment it does not know" — missing-test: untested.

### Feature/Site/TwoColumnBlocksTest.php (18 cases) — Rust: tests/blocks.rs (colour sanitizer, hero height)
- Covered: 1
- "splits the two columns evenly by default" — missing-test: untested.
- "widens the side that is asked for, following the image position" — missing-test: untested.
- "falls back to an even split for an unknown value" — missing-test: untested.
- "keeps the image at its own shape and radius by default" — missing-test: untested.
- "crops the image to a chosen ratio" — missing-test: untested.
- "takes a chosen image radius" — missing-test: untested.
- "paints the section a chosen colour when it has a background" — missing-test: untested.
- "ignores block colours when the background is off" — missing-test: untested.
- "gives the location block the same split and section colours" — missing-test: untested.
- "keeps the hero at its derived type scale and faded subheading by default" — missing-test: untested.
- "takes exact hero type sizes and drops the derived scale" — missing-test: the Rust hero test only uses an out-of-range heading size.
- "gives the hero an exact height, and ignores one outside the range" — missing-test: 640px is checked; the out-of-range height is not.
- "keeps a hero colour alongside an exact size" — missing-test: untested.
- "scrolls feature cards in a carousel and shows a block button" — missing-test: untested.
- "keeps feature cards in a grid by default" — missing-test: untested.
- "panels the contact form without painting the section" — missing-test: untested.
- "leaves the contact form unpanelled with five rows by default" — missing-test: untested.
