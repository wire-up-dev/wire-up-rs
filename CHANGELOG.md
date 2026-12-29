# Changelog

Release notes for Wire Up for Rust. Each release is a `## vX.Y.Z` section; the release workflow publishes it as the release's notes, and **Settings → Updates** shows the notes of every release newer than the installed one.

## Unreleased

- Built on Laravel for Rust 0.7.0.
- Limits on repeated attempts count each IPv6 /64 network as one visitor, so changing addresses within it no longer gives more tries. This covers signing in with a password or passkey, password resets, registration, forms, bookings, checkout, access tokens, and new image sizes and share images.
- On a phone, the bar at the bottom of the page and record editors shows the status and whether your changes are autosaved. Tap the status to change it or to schedule the page. Its buttons also fit narrow phones.
- On a phone, the numbers on the dashboard sit two by two, so warnings are higher on the screen.
- On the narrowest phones, confirmation dialogs and the opening hours under Availability fit the screen. The search in record lists has more room, and Preview opens at the width of a phone.
- "Publish changes" stands out only when there is something to publish, and otherwise says there are no changes.
- "Published pages" on the dashboard counts pages only, like the list it opens. The Content box also shows how many pages are live.
- Items on an order link to their product.
- On a phone, a long title in the header is shortened to fit and no longer runs under the search button.
- Dates look the same on every admin screen, for example “Dec 23, 2026”, and follow the site’s main language: sites in other languages, or in British English, show the day first. Bookings, passkeys, access tokens and date pickers used formats of their own.
- The text of the Cancel booking button stays inside the button on tablets and small windows.
- Emails about new messages show the time in the time zone set under Availability, in the same format as the admin. Without a time zone they say the time is in UTC, and so do error reports.
- Mark a message as replied from its page, its row menu or for several at once. The inbox marks replied messages with an arrow, and its filter can show only the ones without a reply. A button beside Reply copies the email address, for when no email app opens.
- The editor and the activity log use a content type's own name, such as "Edited product", instead of "record". A type whose name isn't a plural, such as Journal, says "journal entry". Entries already in the log for deleted items still say "record".
- Screen readers name the main menu, the section tabs and each Connect button, such as "Connect Stripe".
- Date and time fields use the admin's own calendar and time list, in your date format. Picking a day starts at 9:00, and times are offered every 15 minutes.
- Dates on record pages, record cards and the customer account page follow the page's language, such as "4 juillet 2026 · 16:05". Booking pages and emails do too. Month and weekday names are built in for French, Spanish, German, Italian, Portuguese, Dutch, Romanian, Swedish, Danish and Norwegian. Change them, or add another language, under Dates in Settings, Content, Translations.
- Prices on record pages, in the cart, on the booking form and in order emails follow the language of the page or email, such as "1 234,50 €" in French and "1.234,50 €" in German. English pages, the admin and exports are unchanged.
- Search engines get the right price from the Pricing block when it is typed as "19,90 €" or "1.234,50 €". A plain "$" now means your site's own dollars instead of always US dollars, and prices written with your currency's letters, such as "99 kr", are included too.
- On a phone, item names in the cart have a line of their own. Prices in the cart stay lined up when they reach the thousands.
- Record cards and the admin's record lists write dates out instead of showing "2026-07-04 16:05".
- The editors say when autosave is off because older unsaved changes are waiting for you to show or discard them.
- A new site loads Instrument Sans, the font the design starts with. Until a font was chosen, visitors saw a plain system font instead.
- When you preview something unpublished, the banner names it, such as "This product is not published".
- In narrow windows, optional dates in the editors are no longer cut off.
- Google Analytics no longer counts shared draft links or other unpublished pages, and scripts from Custom code, such as chat widgets, don't run there or in Preview. Styles from Custom code still apply.
- Adding or moving a booking marks the times that overlap another booking as taken, using the length of the service and your break between bookings. If you change the day or the service and your time no longer fits, it says so before you save.
- The dialogs for showing two-factor recovery codes, turning off two-factor and removing a passkey no longer keep your password filled in after you use them. Add booking no longer opens with the details of the booking you just added.
- An order whose payment is still processing explains that the bank hasn't confirmed it and to wait before you ship. The Mark as fulfilled button says that the customer won't get an email. An order without an address says so under Ship to.
- In the page and record editors, a field's error goes away as soon as you change that field. The others stay until you fix them. The boxes for adding or editing pages, records, categories, redirects, webhooks and bookings work the same way.
- Error messages in the corner stay until you close them or try again. Other messages still go away on their own, but wait while your mouse or keyboard focus is on them. Files that fail to upload together are listed in one message.
- The "Take down on" calendar starts at the first day you can use: tomorrow, or the day after the publish date.
- Deleting a category says how many items use it.
- Send or resend an invitation from a user's row menu in the Users list.
- When you type a category or tag that doesn't exist yet, the list offers to add it. Typing the name of an existing category picks that one instead of creating a second one.
- Lists with fixed choices, such as languages, shipping countries and role permissions, no longer accept text that isn't one of the choices.
- In "Add a block", Enter adds the first match for your search, which is outlined. Blocks with the search word in their name come first.
- Keyboard shortcuts show Ctrl instead of ⌘ on Windows and Linux.
- Adding or moving a booking without a time says "Pick a time."
- Deleting a page, a record or a category says which one was deleted, and every settings screen says "Settings saved." after saving.
- Errors say what to do, such as "Enter a title.", "Enter a valid email address, such as name@example.com." or "Use 255 characters or fewer." If you translated the old messages under Translations, they stay in use until you translate the new ones.
- On a computer, messages such as "Changes saved." appear at the bottom right, so they no longer cover the page title.
- Recent activity on the dashboard shows repeated changes as one row, such as "Edited product 3 times".
- Single-key shortcuts such as N, G and / can be turned off under Account → Appearance.
- Settings screens have the same name everywhere: "Integrations" instead of "App Integrations", and "Roles" instead of "User Roles".
- On a phone, the current tab in Settings scrolls into view, and opening the media library closes the menu.
- In narrow windows, a photo's buttons in the editors move below its name instead of covering it, and the Save draft button has room for its text.
- On a phone, the Export button stays on the same line as the search in the inbox, orders and record lists.
- Errors copied for AI say that their times are in UTC.
- Every dropdown can be reached with Tab and used from the keyboard: open it with Enter, Space or an arrow key, move with the arrow keys or by typing the first letters, and close it with Escape or Tab.
- In the search box (⌘K or Ctrl K), the first result is always selected, so Enter opens it. Enter pressed before the results arrive opens the first one when they do.
- Disconnecting an integration asks first and says what stops working, such as payments with Stripe.
- Removing a field from a content type shows Undo. Saving without a field asks first when the type has records, because what they have in it is lost.
- Disabling or enabling a user from the list shows a message with Undo.
- Closing a window opened from a menu returns keyboard focus to the button of that menu, and the top bar and table headers no longer hide the item that has the focus.
- Help answers how to add a page, schedule it, add a video, go back to an earlier version, get back a deleted record and choose what search engines show. Its search understands questions such as "how do I change the logo" and words such as "staff", and puts the closest question first.
- Save draft keeps an item whose required fields are still empty. They are needed when you publish, schedule or make the item private, and the message then appears under each field. Publishing several items at once skips the unfinished ones and says how many.
- When your site can't send email yet, the Forgot password page says so and tells people to ask the administrator, instead of promising a link that never arrives.
- "Set up email" on the dashboard and "Connect Google" on Analytics open the right window instead of the top of Integrations.
- Email addresses for users, accounts and the site's contact address need a full domain, such as name@example.com. An address such as "tess@lindenoak" is refused.
- On a booking, the customer's email and phone number are links, and the Email button shows on every booking that has an address.
- Select several orders in the list to mark them as fulfilled or not fulfilled at once. Orders that aren't waiting to be shipped are skipped, and the message says how many.
- A content type can't take a name that another type already has, and Add no longer lists a preset whose name is in use.
- The "…" button at the end of each row stays in view in Pages, Inbox and Orders on tablets and in small windows.
- The admin search lists the closest title first, moves a group with an exact match to the top, and shows when each message arrived.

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
