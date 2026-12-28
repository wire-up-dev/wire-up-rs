# Changelog

Release notes for Wire Up for Rust. Each release is a `## vX.Y.Z` section; the release workflow publishes it as the release's notes, and **Settings → Updates** shows the notes of every release newer than the installed one.

## Unreleased

- A page that opens with a Text + Image or Photo block loads that image right away, so the main image shows sooner.
- Text no longer jumps down when an image finishes loading. Images in Text + Image, Photo, Sponsors and Feature cards blocks, record photos and the site logo tell the browser their size in advance.
- An uploaded image no longer gets its file name as its description, which screen readers read aloud. The media library marks images without one, and team photos, customer photos and feature cards use the name or title instead.
- A changed image description shows on the site right away. It could take up to an hour before.
- A button that points to an unpublished page is hidden, as it already is in menus. Visitors who clicked it got a “Page not found” error.
- Show one block on several pages. In **Add block → From another page**, choose **Link here**: editing the original changes it everywhere. If the original is deleted, each page keeps its own copy.
- On phones, a block with a long title no longer makes the page editor, or the list of blocks to copy, wider than the screen.
- Pages and records can come down on a date. Set **Take down on** under the status: the item leaves the site at the start of that day and shows as **Ended** in its list. Clear the date to bring it back. Job postings tell Google the date too.
- The page and record lists show when an item goes live or comes down, under its status. The new **Coming down** filter lists items with a take-down date, soonest first, and **Scheduled** lists the next to go live first. The CSV export of records has a “Take down on” column.
- The **Published** filter no longer includes scheduled items.
- Columns in the page and record lists no longer print over each other on smaller screens. The title shortens, and the list scrolls sideways when there are many columns.
- Dates and times in the admin and its CSV exports are in your time zone. Most were in UTC, so something saved in the evening in America showed the next day. The last visit on a user’s page was hours off too.
- Every content type with its own pages has an RSS feed, for example `/posts/feed.xml`, with its 20 newest items. The address is in the content type's settings.
- Scheduled pages and records now go live at midnight in your time zone. They went live at midnight UTC, the evening before in America. Anything already scheduled keeps its old time until you pick the date again.
- The sitemap shows scheduled items as soon as they go live. It could be an hour late.
- Restore a deleted record within 30 days. Choose **Deleted** in the filter menu of its list, then **Restore**: its content, photos, web address, history and links from other records come back. **Delete for good** removes it at once.
- The Search block finds words anywhere in the text of a page or record, in any order, with or without accents. Matches in the title come first, and each result shows the sentence that matched.
- Search results have a “Show all” link when there are more than the block shows.
- A Search block can name a content type by its key as well as its number.
- Fixed an error on pages with certain letters, such as the Turkish “İ”, in formatted text.
- The page and record editors say what saving does. A draft has **Publish** and **Save draft**, a live page has **Publish changes** and **Save draft**, and the message afterwards says whether visitors can see it, with a link to the page. On phones the buttons stay at the bottom of the screen.
- Title is the first field in the editors. SEO Settings and Layout are closed until you need them, and closed blocks show their type next to their title.
- When a save fails, the editor opens the section with the problem, scrolls to the field and puts the cursor in it.
- Move blocks up and down from their menu, without dragging. The block picker is sorted into groups.
- Typing a space in a web address turns it into a dash instead of an error.
- Dialogs start in their first field, so you can type a title and press Enter. Delete dialogs start on Cancel.
- Lists on phones show the status and date under each title. Lists start with the last updated item first, and an empty search result has a **Clear search and filters** button.
- Cancelling an unpaid order asks first. An order marked as fulfilled by mistake can go back with **Mark as not fulfilled**.
- **Reply** on a message fills in the subject and quotes the message, and the message itself is easier to read.
- Every settings page has a **Save** button that stays on screen on long pages. ⌘S or Ctrl+S saves, and opening a content type no longer counts as an unsaved change.
- The media library on phones keeps Edit, Download, Delete and Close at the bottom of the screen.
- Help is in the sidebar and covers messages, email, orders, refunds, bookings and restoring a backup.
- Owners and administrators see a plain message on the dashboard when backups, updates or emails have stopped. The technical details still go to developers.
- Text in the admin has more contrast, the keyboard focus outline is visible everywhere, and form errors, row menus and page titles are announced by screen readers.
- The revenue chart no longer dips below zero between days.
- The price field of new shop and booking content types is called “Price” instead of “Current price”. Existing types keep the name they have; change it in **Settings → Content Types**.
- A message appears when the connection to the site is lost, and another when it’s back. Saving without a connection says it didn’t go through.
- When you’ve been signed out, saving keeps your changes on the page and offers a sign-in page in a new tab.
- Enter in the title of a live page saves a draft. Only **Publish changes** makes it live.
- The time zone in **Settings → Availability** starts as yours instead of UTC until you save one. If yours was saved as UTC by mistake, change it there.
- Cancelling a booking from the list says when the customer gets an email and when a payment still needs a refund, as the booking’s own page does. Moving a booking says so too.
- Adding a booking asks for the service first. Blocking time is its own choice and no longer asks for customer details.
- A price that isn’t a number shows an error instead of being saved as no price, and “25,00” is read as 25.00 instead of 2500.
- The admin is easier to use with a keyboard or a screen reader:
  - The phone menu takes the focus, closes with Escape and returns to the menu button. Opening another page moves the focus to its content.
  - With the sidebar collapsed, its links have names and the Settings menu opens and closes from the keyboard.
  - Select menus and the date, time and color pickers are announced with their label and value.
  - A form with an error moves to the first field that needs attention, in dialogs too, and the error is read out with its field.
  - The fields on the sign-in and account pages show which one is focused.
- Text in the admin is easier to read, in light and dark mode. Error messages, example text in fields, chart numbers, menu headings, calendar dates and the red Delete buttons and menu items have more contrast. In dark mode, what you type is brighter than a field’s example text.
- The number of errors in the **Error log** tab is readable when the tab is selected. It was dark text on a dark tab.
- The form, newsletter, cart, quantity and booking fields on the site show which one is focused.
- The menu at the end of each row stays in view when a list of records is wider than the screen. On tablets you had to scroll sideways to reach it.
- Buttons, checkboxes, switches, links in lists and menu items are easier to tap on a phone or tablet.
- The dashboard and Analytics fit very narrow phones without scrolling sideways.
- The admin no longer shifts while it loads. It was most noticeable in **Settings → Backups** on a phone.
- The admin search (⌘K or Ctrl+K) finds orders and messages, for example by order number, customer name or a word in the message.
- The inbox shows the subject or the start of each message under the sender's name. Its search also looks in the subject, message and phone number.
- Searches in the admin find words in any order: “walnut lamp” finds “Walnut desk lamp”.
- A new block opens at its start, with the cursor in its first field. The editor used to stay at the end of the new block.
- On a phone or tablet, tapping anywhere in a list row opens it. Before, only its title or order number did.
- The unused “AI Assistant” permission is gone from user roles.
- The Hero block keeps its colors, pixel sizes and spacing under **More options**, which opens by itself when one of them has been changed.
- On phones, **Settings → Design** has a **Preview** button next to Save. The preview was below all the settings.
- Required fields in the record editor are marked **Required**, such as a service's length. You found out only when publishing.
- Adding a booking opens the time list at your first opening hour of that day. The `n` shortcut adds a booking, `g` then `b` goes to Bookings, and `g` then `o` goes to Orders.
- After you delete a block, the keyboard focus moves to the next block. Screen readers hear which block an Options button belongs to, and the file name of images without a description.
- Dashboard trend lines no longer cross their labels, and button hints no longer stay on screen on phones.
- If your settings can't be read, the settings pages say so instead of showing empty forms that could be saved over the real values.
- Required two-factor sign-in stays required while the settings can't be read. The rule was skipped until they could be.
- Help answers link to the page they describe and use the names in the sidebar. The answer about languages now says where to add one.
- **Settings → Translations** explains that English texts can be reworded, instead of counting them as left to translate.
- New content types call their second title field “Heading on the page”, and it uses the title when left empty. Existing types keep the name they have.
- Clearer names: “Open Graph Image” is now “Share image”, an order nobody has paid for says “Not paid yet” instead of “Started”, and the button to add a user says “Add user” when no email provider is set up.
- The admin search finds Integrations when you type “stripe”, and Availability when you type “timezone”.
- Times look the same across the admin: “Dec 3, 2026, 11:19 PM” when the site’s main language is English, and 23:19 otherwise.
- The users list shows “Invited” or “Not invited yet” for people who have not signed in, instead of “Active”.
- A wrong address in the admin stays in the admin, with a link to the dashboard, instead of showing the site’s “Page not found” page.
- Web addresses typed without https:// get it added, and a wrong social link shows its error under the field.
- The tabs on **Redirects** match the ones in Settings, and the customer’s email on an order is the same size as the text around it.
- A price below zero is refused instead of being published.
- **Back** and the link above the title return to the list as you left it, with its filters, search and page.
- The admin search finds Help answers and opens the one you pick.
- Buttons keep the keyboard focus while they save.
- **Settings → System → Backups** says when a backup can’t start because the scheduler isn’t running.
- Cancelling or moving a booking says when the customer won’t get an email.
- The notices about autosaved changes and about someone else’s changes say correctly what happens to your own.
- The sidebar is grouped, with **Pages** and the rest of the content first, then the inbox, orders and bookings, then users, redirects and settings.
- On a site with a shop, the dashboard shows how many orders are waiting to ship, in place of the storage used. It opens the orders list with the new **To ship** filter, which leaves out paid bookings.
- The preview in **Settings → Design** shows your real homepage with the design you haven’t saved yet, on a desktop or phone, light or dark, and at full size. You can also preview the sign-in page, and a sample page with buttons, cards and a form. Visitors see nothing until you save.
- **Settings → Design** is split into folding sections: Colors, Type and spacing, Header, Footer, Sign-in page and Custom CSS. The logos are now under Header and Footer.
- The layout pictures in **Settings → Design** work with the arrow keys and show which one has the keyboard focus.
- Moving through a form with the Tab key no longer leaves the field you’re on hidden behind the **Save** bar in the settings, or behind the buttons at the bottom of the page and record editors on a phone.
- Section titles in the admin are real headings, so screen reader users can jump between them. This covers the dashboard, analytics, help, settings, account and order pages, the folding sections, and the blocks in the page and record editors.
- In the dark theme, the outline around the field or button you’re on is a lighter orange, so it’s easy to see inside blocks.
- The Tab key no longer stops on two empty spots on pages with searchable lists or tag fields, such as the page editor and **Settings → General**.
- Screen readers can read the options in searchable lists and tag fields. The list was hidden from them while it was open.
- Screen readers hear which item a button belongs to in lists of content types, fields, menu items, roles, opening hours, shipping rates, images and linked records, such as “Remove Products” instead of “Remove”.
- Search **Settings → Translations** by the original phrase or your own wording, and use **Only show changed** to list the phrases you have reworded. With **Hide translated** on, a phrase no longer disappears while you type its translation.
- Connecting email in **Settings → Integrations** says what each provider needs, with a link to the page where you create it. Gmail asks for an app password, and one pasted with spaces works.
- Closed days in **Settings → Availability** and date fields on records use the same calendar as the rest of the admin, instead of the browser’s own date box. Closed days are picked as one range.
- Weekly hours in **Settings → Availability** use the time picker from bookings, so you choose a time in 15-minute steps instead of typing it, and see it on the same 12 or 24-hour clock.
- Reorder menu items, content types, fields, images, linked records, contact form fields and the items inside a block with the keyboard: go to the handle with Tab and press the up or down arrow key. Screen readers hear the new position.
- The dashboard no longer jumps when its number tiles load, and **Help** in the sidebar keeps its size when the menu is taller than the window.
- **Preview** in the page and record editors no longer counts as a visit in Google Analytics.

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
