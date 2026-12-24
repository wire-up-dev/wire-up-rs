use laravel::auth::Auth;
use laravel::axum::extract::Query;
use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

use crate::localization::t;
use crate::models::User;

const CATEGORIES: [(&str, &str, &str); 7] = [
    ("getting-started", "Getting Started", "rocket-launch"),
    ("content", "Content", "document-text"),
    ("messages", "Inbox & Email", "inbox"),
    ("shop", "Shop & Bookings", "shopping-bag"),
    ("design", "Design", "swatch"),
    ("users", "Users & Roles", "user-group"),
    ("settings", "Settings", "cog-6-tooth"),
];

const FAQS: [(&str, &str, &str); 25] = [
    (
        "getting-started",
        "Where do I start after setting up my site?",
        "The Dashboard is your home base — it shows recent activity and quick links. From the left sidebar you can jump to Pages, your content types, Media, and Settings. A good first step is Settings → General to set your site title and details.",
    ),
    (
        "getting-started",
        "How do I preview my site while I work?",
        "Click the logo at the top of the sidebar to open the live site in a new tab. Individual pages and records also have a Preview action while editing, so you can review unpublished changes privately before going live.",
    ),
    (
        "content",
        "What is the difference between Pages and content types?",
        "Pages are one-off layouts you build with the block editor, like Home, About, or Contact. Content types hold repeatable records that share the same fields, such as posts or projects. You manage both from the sidebar.",
    ),
    (
        "content",
        "How do I publish or unpublish a page?",
        "Open the page from Pages and click Publish. To take a page down, change its Status to Draft and click Save. Unpublished pages stay hidden from visitors but remain fully editable and previewable by your team.",
    ),
    (
        "content",
        "How do I change a live page without publishing right away?",
        "Edit the page and click Save draft. Visitors keep seeing the live version. Use the share button in Preview to send the draft to someone, then click Publish changes when it is ready, or Discard draft to drop it. Records work the same way.",
    ),
    (
        "content",
        "What happens if I leave a page without saving?",
        "Changes to pages and records are autosaved a few seconds after you stop typing. Only you can see them, and they come back when you open the page again. They aren’t on the site until you save, and they are deleted after 30 days.",
    ),
    (
        "content",
        "How do I organize content with categories?",
        "Use Categories in the sidebar to create and manage taxonomies, then assign them to records while editing. Categories help group and filter related content on the front end.",
    ),
    (
        "content",
        "Where do uploaded images and files live?",
        "Everything you upload is stored in the Media library, opened from the sidebar. You can reuse any item across pages, records, and settings, so there is no need to upload the same file twice.",
    ),
    (
        "messages",
        "Where do contact form messages go?",
        "Every message is saved in the Inbox. Open one to read it, reply from your own email app, or delete it. Messages are also emailed to your site’s contact email, or to the addresses set in the Contact Form block.",
    ),
    (
        "messages",
        "How do I set up email?",
        "Go to Settings → Integrations and connect an email provider. Until you do, invitations, password resets and notifications are not sent.",
    ),
    (
        "shop",
        "How do I handle an order?",
        "Open it from Orders. Paid orders have a Mark as fulfilled button to click once you have sent the items. If you clicked it by mistake, use Mark as not fulfilled.",
    ),
    (
        "shop",
        "How do I refund an order?",
        "Open the order and click Refund. You can refund part of the amount, and choose whether the items go back in stock. The money goes back to the customer through Stripe.",
    ),
    (
        "shop",
        "How do I start selling products?",
        "Connect Stripe under Settings → Integrations. Then open Settings → Content Types and turn on Sell these records for the type that holds your products. Shipping and tax are under Settings → Integrations → Shop.",
    ),
    (
        "shop",
        "How do I take bookings?",
        "In Settings → Content Types, turn on Take bookings for the type that holds your services. Set your weekly hours under Settings → Availability, then add the Booking block to a page. New bookings show up under Bookings.",
    ),
    (
        "design",
        "How do I change my site colors and fonts?",
        "Go to Settings → Design. Theme tokens for colors, typography, and spacing apply across the whole front end, so a change there updates every page consistently.",
    ),
    (
        "design",
        "Can I use my own logo and favicon?",
        "Yes. Add your logo under Settings → Design. The favicon, the small icon in the browser tab, is under Settings → Site → Identity.",
    ),
    (
        "design",
        "How do I edit the site navigation menus?",
        "Settings → Menus lets you build header and footer menus, link to pages or custom URLs, and reorder items by dragging.",
    ),
    (
        "design",
        "Can I switch the admin between light and dark mode?",
        "Yes. Open the account menu at the top right, choose Account → Appearance, and pick Light, Dark, or System. Your choice is saved to your profile.",
    ),
    (
        "users",
        "How do I invite a team member?",
        "Go to Users in the sidebar and add a new user with their email and role. They will be able to sign in to the admin with the permissions their role allows.",
    ),
    (
        "users",
        "How do roles and permissions work?",
        "Each user has a role, and roles define what they can see and do. Manage roles and their permissions under Settings → Roles — for example, limiting an editor to content while reserving settings for administrators.",
    ),
    (
        "settings",
        "How do I connect Google Analytics?",
        "Add your credentials under Settings → Integrations. Once connected, visitor stats appear on the Analytics page in the sidebar.",
    ),
    (
        "settings",
        "Can I run my site in more than one language?",
        "Yes. Settings → Translations lets you manage locales and translate both your content and the interface labels your visitors see.",
    ),
    (
        "settings",
        "How do I keep Wire Up up to date?",
        "Settings → Updates shows your current version and any available release. You can review the changelog and apply updates from there.",
    ),
    (
        "settings",
        "How do I restore a backup?",
        "Settings → Backups lists every backup, and you can download any of them. Restoring replaces the whole site, so it is done on the server with the command shown on that page. Ask your developer if you don’t have access to the server.",
    ),
    (
        "settings",
        "Where do I update my own name, email, or password?",
        "Open the account menu at the top right and choose Account. From there you can edit your profile, and change your password under Account → Password.",
    ),
];

#[derive(serde::Deserialize)]
pub struct HelpFilters {
    #[serde(default)]
    topic: String,
}

pub async fn show(auth: Auth<User>, Query(filters): Query<HelpFilters>) -> laravel::Result<Page> {
    auth.user().await?.ok_or_else(|| laravel::abort(403))?;

    let mut categories: Vec<Value> = Vec::with_capacity(CATEGORIES.len());
    for (key, label, icon) in CATEGORIES {
        categories.push(json!({ "key": key, "label": t(label).await, "icon": icon }));
    }

    let mut faqs: Vec<Value> = Vec::with_capacity(FAQS.len());
    for (category, question, answer) in FAQS {
        faqs.push(json!({ "category": category, "question": t(question).await, "answer": t(answer).await }));
    }

    let topic = CATEGORIES
        .iter()
        .map(|(key, _, _)| *key)
        .find(|key| *key == filters.topic)
        .unwrap_or("all");

    Ok(inertia::render(
        "Help",
        props! { categories => categories, faqs => faqs, topic => topic },
    ))
}
