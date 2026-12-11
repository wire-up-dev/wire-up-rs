# Parity with the PHP test suite

The PHP app's test suite at v0.9.6 (`wire-up/tests`, 355 files, 3,723 cases) was audited file by file on 2026-12-10. For every case, the audit asked whether the Rust port behaves the same way and whether a Rust test asserts it. Each case is filed under one of five outcomes:

- **Covered:** a Rust test asserts the same behaviour.
- **Missing test:** Rust implements the behaviour, but no Rust test asserts it.
- **Missing feature:** Rust does not do what PHP does.
- **Not applicable:** the case does not apply to the port, with the reason written next to it.
- **Unsure:** the audit could not decide.

The per-case results, with Rust file and test names, are in `parity/`:

| Area | File | Covered | Missing test | Missing feature | Not applicable | Unsure |
| --- | --- | --- | --- | --- | --- | --- |
| Admin, Account to Media | [parity/admin-account-to-media.md](parity/admin-account-to-media.md) | 284 | 149 | 9 | 121 | 0 |
| Admin, Pages to Users | [parity/admin-pages-to-users.md](parity/admin-pages-to-users.md) | 254 | 189 | 6 | 48 | 1 |
| Feature, A to L | [parity/feature-a-to-l.md](parity/feature-a-to-l.md) | 194 | 82 | 9 | 39 | 1 |
| Feature, M to P | [parity/feature-m-to-p.md](parity/feature-m-to-p.md) | 148 | 156 | 2 | 17 | 0 |
| Feature, R to Z | [parity/feature-r-to-z.md](parity/feature-r-to-z.md) | 241 | 193 | 14 | 17 | 0 |
| Site blocks and sign-in | [parity/site-and-auth.md](parity/site-and-auth.md) | 111 | 113 | 5 | 5 | 0 |
| Unit, services and actions | [parity/unit-services-and-actions.md](parity/unit-services-and-actions.md) | 221 | 138 | 7 | 30 | 1 |
| Unit, models, jobs and the rest | [parity/unit-models-jobs-and-other.md](parity/unit-models-jobs-and-other.md) | 254 | 180 | 25 | 41 | 0 |
| Console and browser | [parity/console-and-browser.md](parity/console-and-browser.md) | 62 | 82 | 6 | 55 | 1 |
| **Total** | | **1,769** | **1,282** | **83** | **373** | **4** |

Thirty files (212 cases) were set aside because they test Phase 6, which is on hold: the MCP server, remote MCP and the AI assistant. These are the `Mcp*`, `*Assistant*`, `AiModelCatalog`, `AgentConversationUpgrade`, `RemoteMcp*` and `Unit/Mcp/RecordsSupport` files.

Many of the missing tests are client-side behaviour in the Vue pages: block items, menus, previews and editor marks. The Rust repository has no browser or component test runner for these yet.

## Missing features

The 83 missing-feature cases come down to the items below. Ticked items are done, with the commit that did them.

### Security and sign-in

- [x] Page custom CSS breaking out of its `<style>` tag. The audit was wrong here: `site_view` already escapes every `<` in page CSS when it renders, as PHP does. PHP's test is now ported as `page_css_stays_inside_its_style_tag_when_the_closing_tag_is_split`.
- [x] Ending impersonation, from the bar or by signing out, redirects to `/admin/users/{id}`, which has no GET route. It should go to `/admin/users/{id}/edit`.
- [x] Signed-in staff who open the sign-in or sign-up page are sent to `/` instead of the admin dashboard.
- [x] Sign-up throttling only counts attempts that pass validation. Every attempt now counts. The framework limiter frees one attempt a minute, so the wait it reports is at most 60 seconds, not PHP's fixed 300.
- [x] Recovery codes can be regenerated without first revealing them with the password. Regenerating now needs a password reveal in the last 15 minutes.
- [x] Trusted proxies are fixed to loopback. PHP reads `TRUSTED_PROXIES`, which the live sites behind Cloudflare need to get each visitor's own IP address.
- [x] Turnstile does not protect sign-in, sign-up or password reset.

### Fresh installs

- [x] No default content is seeded. PHP publishes a Welcome page as the homepage, marked noindex, and adds draft Home, About and Contact pages, all under the default locale. On a fresh Rust install, `/` returns 404.

### Updates

- [x] `RunSystemUpdate` runs without checking that the pending tag is its own.
- [x] `RunSystemUpdate::failed` overwrites an existing failure and writes "failed" while another update holds the lock. It also does so after the update already installed, and it sends no failure email.
- [x] `wireup:update` exits 0 with "Already up to date." when GitHub cannot be reached or no release exists. PHP fails with "No release tag to install."
- [x] `wireup:check` says "Up to date." when no release exists. PHP warns "No release tags found."
- [x] An update is marked stalled after 30 minutes, even while it still holds the lock.
- [x] The migrate step has no time limit, so a hung migration never rolls back.
- [x] Before-update database dumps are never pruned. PHP keeps the five newest.
- [x] The snapshot of the previous version stays on disk after a successful update.
- [x] No alert is sent when a release has waited more than a day for its signed files. PHP also restarts that wait for each newly held-back release.

### Mail

- [x] The header and footer show `APP_NAME` instead of the site title and year.
- [x] The mail header never uses the header logo. PHP uses the logo if it is a raster image, the brand name if it is an SVG, and the Wire Up logo when none is set.
- [x] The booking alert for a paid cancellation has no "Refund the payment" button. PHP hides that button once the order has been refunded.

### Error reports and backups

- [x] An error that cannot be written to the log is not reported either.
- [x] Error reports are still sent while an update runs.
- [x] A failed PostgreSQL dump deletes the target file even if that file existed before.
- [x] After an import, PostgreSQL sequences can move backwards. PHP never lowers a sequence.
- [x] Retrying an off-site copy can queue a second copy while one is still running.

### Admin

- [x] The activity log does not link pages, records, content types or inbox messages.
- [x] Neither the Developer sidebar item nor the Error log tab shows the count of unresolved errors.
- [x] Resending verification to an address that is already verified shows no message.
- [x] An expired booking can be deleted while its checkout could still be paid.
- [x] Changing a call-to-action's link type keeps the old link value. This affects every block that uses `BlockCta.vue`.
- [x] Identity, Cookie consent and Menus ignore `?locale=` and always open in the default language.
- [x] Search has no Categories or Users result groups.
- [x] The users list cannot be sorted by email. PHP allows it only through the query string.
- [x] The Updates screen has no note for when the admin stops answering during an update.
- [x] Site imports are not written to the activity log.
- [x] The records list looks up linked records once per row.

### Media

- [x] An SVG uploaded under another extension is refused. PHP detects SVG from the bytes, sanitises it and saves it as `.svg`.
- [ ] HEIC uploads are refused. PHP converts them to JPEG and keeps rotated photos upright. This is planned as an optional feature.
- [x] There are no temporary signed URLs, no 1200-pixel crop source and no download URL with an attachment disposition. Videos have no download URL. The cropper now loads a 1200-pixel `crop_url`. Downloads already go through `/admin/media/download` and `/admin/media/{id}/file?download=1` as attachments. Temporary URLs wait on the s3 `MEDIA_DISK` option, because local disks have nothing to sign.
- [x] `image()` returns nothing instead of a placeholder. Not ported: no PHP caller asks for the fallback.
- [x] Saving block media rejects the whole list when one item has no id. PHP skips that item.

### Site and settings

- [x] Infinite collections never stop offering "Load more". PHP stops after 20 pages.
- [x] The export bundle name transliterates non-Latin titles. PHP falls back to `site-…`. Han and kana characters are now left out; other scripts such as Cyrillic are still transliterated, as PHP does.
- [x] Google Analytics does not fall back to `GOOGLE_ANALYTICS_PROPERTY_ID` and `GOOGLE_ANALYTICS_CREDENTIALS` from the environment.
- [x] The interface translations have no "Form messages" group. Validation messages and messages defined in code, such as the throttle and booking errors, cannot be translated. The categories form uses its own literal key, so translating the generic "required" message never reaches it. Admin fields checked by `#[validate]` keep the framework's English messages, because the framework has no hook to translate them.
- [x] The permission list fails when the record types table cannot be read. PHP falls back to the built-in resources.
- [x] The visitor counter does not return 0 when sessions are not stored in the database.
- [x] The mail integration does not check that the from address's domain has DNS records. Reserved names (`.invalid`, `.test`, `.local`, `.localhost`, `.example`) are refused without a lookup.
- [x] Slugs cannot come from enum or cast attributes, and an unknown slug attribute gives an empty slug instead of an error. No PHP model uses either. Not ported for that reason.
