# Changelog

Release notes for Wire Up for Rust. Each release is a `## vX.Y.Z` section; the release workflow publishes it as the release's notes, and **Settings → Updates** shows the notes of every release newer than the installed one.

## v0.7.0 — 2027-01-02

### Users

- You can turn off two-factor authentication for someone who lost their phone and recovery codes, on their page under Users. They get an email about it, and the activity log records it.
- When someone else changes the email address of an account, the old address gets an email about it. The activity log shows the change too.

### Email and payments

- A site without a communication email no longer sends its form messages, orders and bookings to the sample address in the settings file. The dashboard says when the address is missing.
- The From address can be on any subdomain you verified with your email provider, such as hello@notifications.example.com.
- An account that tried a subscription with Stripe test keys can subscribe again after you switch to live keys.

### Public site

- The search button and the label on a highlighted pricing plan use your button colors. On dark designs where the accent color is brighter than the buttons, such as Slate and Sand, the white icon and text were hard to see.
- The llms-full.txt file keeps headings, lists, links and code, and puts each question above its answer. AI tools got the text in a jumbled order before.
- The Markdown version of a page includes the headings of its accordions and galleries.

### Importing a site

- Importing a site from the PHP version no longer brings its passkeys. People who signed in with one add it again on their account page. A passkey that came along in an earlier import stops working too: remove it there first, then add it again.
- The wireup:import command no longer has the --skip-version-check option. Update the site first when an export comes from a newer version.

## v0.6.3 — 2027-01-01

- The admin sidebar shows the name of your site instead of Wire Up. Long names are shortened to fit.
- Sites no longer send an email after each successful update. An email still goes out when an update fails.

## v0.6.2 — 2027-01-01

- The sign-in, sign-up, password reset and two-factor pages look like the admin on every site, instead of using the site's colors and font.
- Resizing large photos uses less memory, so sites on small servers stay responsive when phone photos are uploaded.
- Backups leave out the page cache, which keeps them small on sites with many pages.

## v0.6.1 — 2027-01-01

- The sign-in, sign-up, password reset and two-factor pages look the same as in the PHP version again: the logo size, fonts, spacing, and the site's accent color on buttons and links.
- Password fields on these pages have a button that shows what you typed.
- The two-factor code is typed into six separate boxes.

## v0.6.0 — 2026-12-31

### Editing pages and records

- The Alignment menu in the text editor opens again. Before, clicking it did nothing.
- Publishing a translation in a language that is turned off now says so, with a button that turns the language on. Before, visitors couldn't see the translation and nothing told you.
- When a page or record was saved somewhere else while you had it open, the editor says who saved it, or that it was you in another tab, and whether your own changes are kept.
- If the site has an error while you save, the form stays open with what you typed. Before, an error page replaced it.
- In blocks, the heading level moved to More options at the end of the form.

### Inbox, bookings and orders

- An inbox message has buttons for the newer and the older message, and its email addresses and phone numbers are links. After you click Reply, a message offers to mark it as replied.
- Bookings has a switch between upcoming and past ones. Adding a booking in the past shows a warning first. Visits without a customer name show "No name" instead of "Blocked time".
- Refund is only offered for orders paid through Stripe.
- Buttons that change an order, booking or message can't be clicked twice while they work.

### Settings

- Integrations shows "Needs attention" when a saved key can't be read, for example after moving the site to another server. Before, Stripe showed "Connected" while payments didn't work.
- Translations are folded into groups that show how many phrases each one holds.
- Content types say "Web address" instead of "URL prefix". After you change one, a message says how many redirects were added. The field types are grouped.
- The Shop settings stay in the menu while products can be sold, even when Stripe isn't connected.
- Adding or editing a user shows what the chosen role gives access to.
- The activity log names changed settings the way the settings pages do.

### Lists, dashboard and search

- Opening a page, record, message, booking or order from its list is faster, because the admin no longer reloads.
- Lists of records show fewer columns on small laptop screens, so the status and the last update are no longer cut off. A page or record that isn't published shows its languages in gray instead of green.
- Top pages in Analytics shows page titles.
- Help and the admin search (⌘K or Ctrl+K) find "closed days" and "domain".

### Phones, keyboard and screen readers

- On a phone, a back arrow beside the title leads to the list, and the dashboard starts with messages, bookings and orders.
- Checkboxes, radio buttons and switches that are off are easier to see, in light and dark mode.
- Messages in the corner go away once you fix the field they are about, and the same message no longer appears twice.
- With the keyboard, focus stays where you were working when a button disappears after you use it, and moves to the content when you open another page.
- Screen readers hear where a block was moved to. The time list and the link field in the text editor have names.

## v0.5.0 — 2026-12-31

### Translating your site

- When you edit another language, each text field shows the text in your main language above it. The page and record editors count the missing texts in each language, under Languages. Click the count to go to the next one.
- Translating a title fills in the web address in that language, unless it already has one. For titles in other alphabets, such as Greek or Chinese, the address is created in Latin letters when you publish.
- The homepage can be published in a language you add later, and titles as short as "首页" are accepted.
- The texts in emails, on the "Page not found" page and in password errors can be translated in Settings → Content → Translations. That page also explains codes such as ":date" and says when your text is missing one.
- Pages and records with no web address in a language no longer get one like "-1" when you save them. To remove one you already have, clear the web address and save.
- Installing in a language other than English creates the starter pages in that language. The installer only accepts languages Wire Up knows, and asks again when it doesn't know one.

### What visitors see in another language

- Where a translation is missing, the site shows the text, share image, record photos, menu, site title and description from your main language, also when that isn't English. Many of those places used to be blank. The editors show which image is used.
- Signing in, signing up, resetting a password and changing account details keep the visitor's language. Before, the site switched back to the main one.
- The logo, breadcrumbs and other links to the homepage keep the visitor's language too. When the homepage isn't published in that language, they lead to the one in your main language.
- The language menu leaves out a language when neither the page nor the homepage is published in it. Before, choosing it led to "page not found". Your main language comes first in the menu, and in the admin's editors and lists.
- Products stay in the cart when a visitor switches to a language they aren't published in. Before, they were removed.
- Stripe's payment and billing pages open in the visitor's language when Stripe supports it. Before, they followed the browser's language.
- Emails for resetting a password and confirming an email address use your site's name and the visitor's language, like the other emails.

### Admin

- The activity log leaves out sign-ins and sign-outs, so changes are easier to find. Failed sign-ins still show. Choose "All with sign-ins" in its filter to see everything.
- On a phone, pages and records have a Sort menu, dialogs keep a margin on both sides, and the language button in translated fields and the filter chips are easier to tap.
- Publishing a page or record with no changes keeps its modified date, so search engines no longer think it was updated.
- Choosing a page for a new menu item fills in its label.
- Connected services in Settings → Integrations say Connected next to their name and have a Manage button.
- Moving a booking says why the customer won't get an email.
- Names are written the same way everywhere, such as "SEO settings", "Theme colors" and "Rich text". The grey color for menu badges is called "Gray" instead of "Zinc". Numbers look the same in every browser.
- An empty list of webhooks shows one Add webhook button instead of two.

### Keyboard and screen readers

- The outline that shows where you are when you use the keyboard is no longer cut off on the section tabs and in Recent activity. After you remove a menu item, the keyboard stays in the menu.
- Screen readers announce the language of a field, the search fields, and whether the sidebar is open.

## v0.4.0 — 2026-12-29

### Public site

- Dates on record pages, record cards, booking pages, emails and the customer account page follow the page's language, such as "4 juillet 2026 · 16:05". Month and weekday names are built in for ten languages. Change them, or add another language, under Dates in Settings → Content → Translations.
- Prices on record pages, in the cart, on the booking form and in order emails follow the language too, such as "1 234,50 €" in French. English pages, the admin and exports are unchanged.
- Search engines get the right price from the Pricing block when it is typed as "19,90 €" or "99 kr". A plain "$" now means your site's own dollars instead of always US dollars.
- Google Analytics no longer counts shared draft links or other unpublished pages. Scripts from Custom code, such as chat widgets, don't run there or in Preview; styles still apply.
- A new site loads Instrument Sans, the font the design starts with. Until a font was chosen, visitors saw a plain system font instead.
- On a phone, item names in the cart have a line of their own, and prices stay lined up when they reach the thousands.

### Page and record editors

- On a phone, the bar at the bottom shows the status and whether your changes are autosaved. Tap the status to change it or to schedule the page. Preview opens at the width of a phone.
- "Publish changes" stands out only when there is something to publish, and otherwise says there are no changes. The editors also say when autosave is off because older unsaved changes are waiting for you.
- Save draft keeps an item whose required fields are still empty. They are needed when you publish, schedule or make the item private. Publishing several items at once skips the unfinished ones and says how many.
- Date and time fields use the admin's own calendar and time list. Picking a day starts at 9:00, times are offered every 15 minutes, and the "Take down on" calendar starts at the first day you can use.
- When you type a category or tag that doesn't exist yet, the list offers to add it. Typing the name of an existing category picks that one instead of creating a second one.
- In Add a block, Enter adds the first match for your search, and blocks with the search word in their name come first.
- The admin uses a content type's own name, such as "Edited product" or "This product is not published", instead of "record".
- In narrow windows, dates are no longer cut off and a photo's buttons move below its name.

### Inbox, orders and bookings

- Mark messages as replied from their page, their row menu or for several at once. The inbox marks them with an arrow, and its filter can show only the ones without a reply. A button beside Reply copies the email address.
- Select several orders to mark them as fulfilled or not fulfilled at once. Orders that aren't waiting to be shipped are skipped, and the message says how many.
- Items on an order link to their product. An order whose payment is still processing says to wait before you ship, one without an address says so, and Mark as fulfilled says that the customer won't get an email.
- Adding or moving a booking marks the times that overlap another booking as taken, using the length of the service and your break between bookings.
- On a booking, the customer's email and phone number are links, and every booking with an address has an Email button.
- Emails about new messages show the time in the time zone set under Availability. Without one they say the time is in UTC.

### Dashboard, lists and search

- The search box (⌘K or Ctrl+K) lists the closest title first and always selects the first result, so Enter opens it. Messages show when they arrived.
- "Published pages" on the dashboard counts pages only, like the list it opens. Repeated changes in Recent activity are one row, such as "Edited product 3 times".
- On a phone, the numbers on the dashboard sit two by two, a long title in the header is shortened to fit, and the search in lists has more room. On the narrowest phones, confirmation dialogs and the opening hours fit the screen.
- The "…" button at the end of each row stays in view in Pages, Inbox and Orders on tablets and in small windows.
- Dates look the same on every admin screen, for example "Dec 23, 2026". Sites in other languages, or in British English, show the day first.
- Help answers how to add a page, schedule it, add a video, go back to an earlier version and get back a deleted record. Its search understands questions such as "how do I change the logo" and puts the closest one first.

### Messages and errors

- Errors say what to do, such as "Enter a title." or "Use 255 characters or fewer.", and go away as soon as you change the field. If you translated the old messages under Translations, they stay in use until you translate the new ones.
- Error messages in the corner stay until you close them or try again. Other messages wait while your mouse or keyboard focus is on them. On a computer they appear at the bottom right, so they no longer cover the page title.
- Deleting something says which page, record or category was deleted, and deleting a category says how many items use it.

### Users and settings

- Send or resend an invitation from a user's row menu. Disabling or enabling a user shows a message with Undo.
- When your site can't send email yet, the Forgot password page says so instead of promising a link that never arrives. "Set up email" on the dashboard opens the email settings directly.
- Email addresses for users, accounts and the site's contact address need a full domain, such as name@example.com.
- Disconnecting an integration asks first and says what stops working. Removing a field from a content type shows Undo, and saving asks first when records would lose what they have in it.
- A content type can't take a name that another type already has.
- Settings screens have the same name everywhere: "Integrations" instead of "App Integrations", and "Roles" instead of "User Roles".

### Keyboard and screen readers

- Every dropdown works from the keyboard: Tab reaches it, Enter, Space or an arrow key opens it, and typing the first letters finds a choice.
- Closing a window opened from a menu returns the focus to that menu's button, and the top bar and table headers no longer hide the item that has the focus.
- Screen readers name the main menu, the section tabs and each Connect button, such as "Connect Stripe".
- Keyboard shortcuts show Ctrl instead of ⌘ on Windows and Linux. Single-key shortcuts such as N, G and / can be turned off under Account → Appearance.

### Security and framework

- Limits on repeated attempts count each IPv6 /64 network as one visitor, so changing addresses within it no longer gives more tries. This covers signing in, password resets, registration, forms, bookings, checkout and access tokens.
- The dialogs that ask for your password no longer keep it filled in after you use them.
- Lists with fixed choices, such as languages, shipping countries and role permissions, no longer accept text that isn't one of the choices.
- Built on Laravel for Rust 0.7.0.

## v0.3.0 — 2026-12-28

### Publishing

- Show one block on several pages. In Add block → From another page, choose Link here: editing the original changes it everywhere. If the original is deleted, each page keeps its own copy.
- Pages and records can come down on a date. Set Take down on under the status: the item leaves the site at the start of that day and shows as Ended in its list. Clear the date to bring it back. Job postings tell Google the date too.
- Restore a deleted record within 30 days. Choose Deleted in the filter menu of its list, then Restore: its content, photos, web address, history and links from other records come back. Delete for good removes it at once.
- Every content type with its own pages has an RSS feed with its 20 newest items, for example /posts/feed.xml. The address is in the content type's settings.
- Scheduled pages and records go live at midnight in your time zone instead of UTC, and the sitemap shows them at once. Anything already scheduled keeps its old time until you pick the date again.
- A price that is below zero or isn't a number shows an error, and “25,00” is read as 25.00 instead of 2500.

### Public site

- The main image of a page loads sooner, and text no longer jumps when images finish loading.
- The Search block finds words anywhere in the text of a page or record, in any order, with or without accents. Matches in the title come first, each result shows the sentence that matched, and Show all opens the rest. The block can name a content type by its key as well as its number.
- A button that points to an unpublished page is hidden, as it already is in menus.
- An uploaded image no longer gets its file name as its description, which screen readers read aloud. The media library marks images without a description, team photos and feature cards use the name or title instead, and a changed description shows on the site right away.
- The form, newsletter, cart, quantity and booking fields show which one is focused.
- Fixed an error on pages with certain letters, such as the Turkish “İ”, in formatted text.

### Page and record editors

- The buttons say what saving does: Publish, Publish changes or Save draft. The message afterwards says whether visitors can see it, and Enter in the title of a live page only saves a draft. On phones the buttons stay at the bottom of the screen.
- When a save fails, the editor opens the section with the problem and puts the cursor in the field. Required fields are marked.
- Blocks move up and down from their menu, the block picker is sorted into groups, and a new block opens at its start.
- Title is the first field. SEO Settings, Layout and the size and color options of a Hero stay closed until you need them, and closed blocks show their type.
- A message appears when the connection to the site is lost and when it's back. When you've been signed out, saving keeps your changes on the page and offers a sign-in page in a new tab.
- A space in a web address becomes a dash, and links typed without https:// get it added.
- Preview no longer counts as a visit in Google Analytics.

### Lists and search

- The page and record lists show when an item goes live or comes down, with a new Coming down filter. The Published filter no longer includes scheduled items, and the CSV export of records has a “Take down on” column.
- Lists start with the last updated item and show the status and date on phones, where a tap anywhere in a row opens it. The row menu stays in view on narrow screens. Back returns to the list as you left it, with its filters, search and page.
- The admin search (⌘K or Ctrl+K) also finds orders, messages and Help answers. Searches in the admin find words in any order.
- The inbox shows the subject or the start of each message, and its search looks in the subject, message and phone number. Reply fills in the subject and quotes the message.

### Orders and bookings

- On a site with a shop, the dashboard shows how many orders are waiting to ship, in place of the storage used. It opens the orders list with the new To ship filter.
- Cancelling an unpaid order asks first. An order marked as fulfilled by mistake can go back with Mark as not fulfilled.
- Cancelling or moving a booking says whether the customer gets an email, and cancelling says when a payment still needs a refund.
- Adding a booking asks for the service first and opens the time list at your first opening hour. Blocking time is its own choice and no longer asks for customer details.
- Weekly hours, closed days and date fields on records use the same time and date pickers as the rest of the admin. Weekly hours go in 15-minute steps, and closed days are picked as one range.
- The time zone in Settings → Availability starts as yours instead of UTC until you save one. If yours was saved as UTC by mistake, change it there.

### Settings

- The preview in Settings → Design shows your real homepage with the design you haven't saved yet, on a desktop or phone, light or dark. It can also show the sign-in page and a sample page. The settings are split into folding sections, with the logos under Header and Footer.
- Connecting email in Settings → Integrations says what each provider needs, with a link to the page where you create it. Gmail asks for an app password, and one pasted with spaces works.
- Settings → Translations has a search and an Only show changed switch, and explains that English texts can be reworded. With Hide translated on, a phrase no longer disappears while you type its translation.
- Every settings page has a Save button that stays on screen, and ⌘S or Ctrl+S saves.
- If your settings can't be read, the settings pages say so instead of showing empty forms, and required two-factor sign-in stays required.
- Settings → System → Backups says when a backup can't start because the scheduler isn't running.

### The rest of the admin

- Dates and times in the admin and its CSV exports are in your time zone. Most were in UTC. The clock is 12-hour when the site's main language is English, and 24-hour otherwise.
- The sidebar is grouped: content first, then the inbox, orders and bookings, then users, redirects and settings. Help is in the sidebar, covers more topics and links to the pages it describes.
- Owners and administrators see a plain message on the dashboard when backups, updates or emails have stopped. The technical details still go to developers.
- The admin works better on phones and tablets, down to very narrow ones: buttons and links are easier to tap, pages fit narrow screens and no longer shift while they load, and the media library keeps its buttons at the bottom.
- Clearer names: “Open Graph Image” is now “Share image”, an unpaid order says “Not paid yet”, and people who haven't signed in show as “Invited” or “Not invited yet”. New content types call their fields “Price” and “Heading on the page”; existing types keep their names.
- A wrong address in the admin stays in the admin instead of showing the site's “Page not found” page.
- The unused “AI Assistant” permission is gone from user roles.

### Accessibility

- Text in the admin has more contrast in light and dark mode. The field or button you're on always has a visible outline and is no longer hidden behind the Save bar.
- Lists can be reordered with the keyboard: go to an item's handle with Tab and press the up or down arrow key. The phone menu, the collapsed sidebar and the layout pictures in Settings → Design work with the keyboard too.
- Dialogs start in their first field, and delete dialogs start on Cancel. New shortcuts: n adds a booking, g then b opens Bookings, and g then o opens Orders.
- Screen readers hear a name for every list, picker and row button, the new position of a moved item, and each error with its field. Section titles are real headings.

## v0.2.2 — 2026-12-23

- Editing a text keeps its inline code, code blocks, quotes, divider lines, highlights, subscript and superscript. The editor removed them before, even when you changed another word.
- Editing a text no longer makes its existing links open in a new tab, adds `nofollow` to them, or leaves an empty paragraph after a list at the end.

## v0.2.1 — 2026-12-23

- Text no longer moves when the site's fonts finish loading. Until then, visitors see a system font scaled to take up the same space. Existing sites get this the night after the update.
- The social icons on team member blocks and the default site icon show on installed sites. The release was missing those files.

## v0.2.0 — 2026-12-23

- The page and record editors autosave. A few seconds after you stop typing, your changes are kept privately on the server, and they come back when you open the page again. The live version and shared drafts don't change until you save. If someone else saved in the meantime, you see their version first and can open yours.
- Sites serve their Google fonts themselves. The fonts you choose in **Settings → Design** are copied to your server in the background, so pages load sooner and visitors' browsers no longer contact Google for them. Existing sites switch over the night after the update, imported sites as soon as the import finishes, and a font that can't be copied keeps loading from Google.
- **Settings → Design** says when Google Fonts has no font with the custom name you entered.
- The admin loads its own font from your site instead of Bunny Fonts.
- Expired cache entries, such as old previews, are deleted every night.
- The Rust and JavaScript packages are updated to their latest versions.

## v0.1.3 — 2026-12-22

- Published pages and records can have drafts. **Save draft** keeps your changes without touching the live version, a share link shows them to anyone for 7 days, and **Publish changes** puts them live. The lists mark and filter content with unpublished changes, and files used only in a draft are protected from deletion.
- Record previews show the photos and files you just picked, instead of the saved ones.
- Built on Laravel for Rust 0.5.0. A query that loses its database connection is retried once on a new connection, and guest rate limits and login throttling count each IPv6 /64 network as one visitor.
- Pages with a contact form, newsletter sign-up or booking block are now kept in the page cache like every other page.
- Browsers keep the site's CSS and JavaScript for a year instead of checking for changes every few hours. Each build uses new file names, so updates still show at once.
- The favicon is sent at 192 pixels instead of up to 1200×800.
- The `wireup` binary is about another 25% smaller, so updates download less and each site takes less disk.

## v0.1.2 — 2026-12-19

- The scheduler runs from cron every minute (`wireup schedule:run`) instead of as a third resident process, so a site idles at about 31 MB instead of 55 MB. On an existing server, add the cron line from the README and stop the `schedule:work` process. The admin's scheduler warnings now say to check the cron entry.
- The release binary is about 25% smaller (symbols stripped), so updates download less and each site takes less disk. Error reports still name the file and line.
- `wireup:export --help` says that `--with-secrets` also includes accounts and history, not only API keys and mail credentials.

## v0.1.1 — 2026-12-18

- An export that includes secrets now moves the whole site: user accounts and roles (passwords and two-factor keep working), the inbox, revisions, the activity log, visitor stats, the 404 list, orders, subscriptions, bookings, webhooks, access tokens and passkeys. Exports without secrets still carry only the site's content.
- Importing a bundle that carries accounts replaces every account and signs everyone out, including you; sign in again with your account from the bundle. Only owners and developers can import accounts; for anyone else the import leaves accounts and history alone.
- Passkeys in a bundle from the PHP app keep working after the move.
- `wireup:install` run without a terminal finishes the install and says to create the first admin with `wireup wireup:admin`, instead of stopping at the admin prompt and filling the error log.

## v0.1.0 — 2026-12-18

- The first release of Wire Up for Rust: the same site builder as the PHP app (v0.10.1), as one binary with its frontend and templates.
- Every admin page of the PHP app is here except Settings → Assistant and Remote MCP, which wait for Laravel for Rust's MCP and AI SDK.
- Sites move from the PHP app as an export bundle: Settings → Export / Import, or `wireup wireup:import`.
- Updates install signed releases, one site at a time per server, and put the previous version back when a migration fails.
- Runs on Linux (x86_64 and aarch64) with SQLite or MySQL.
