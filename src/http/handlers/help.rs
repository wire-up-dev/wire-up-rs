use laravel::auth::Auth;
use laravel::axum::extract::Query;
use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

use crate::localization::t;
use crate::models::User;
use crate::services::search_words::contained_in;
use crate::services::text_slug::slug;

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
        "The [Dashboard](/admin) shows recent activity and quick links. The sidebar leads to [Pages](/admin/pages), your content types, Media and Settings. A good first step is [Settings → Site → Identity](/admin/settings/identity), where you set your site title and favicon.",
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
        "Open the page from [Pages](/admin/pages) and click Publish. To take a page down, change its Status to Draft and click Save. Unpublished pages stay hidden from visitors but remain fully editable and previewable by your team.",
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
        "Create them under [Categories](/admin/categories), then assign them to records while editing. Categories help group and filter related content on the front end.",
    ),
    (
        "content",
        "Where do uploaded images and files live?",
        "Everything you upload is stored in the Media library, opened from the sidebar. You can reuse any item across pages, records, and settings, so there is no need to upload the same file twice.",
    ),
    (
        "messages",
        "Where do contact form messages go?",
        "Every message is saved in the [Inbox](/admin/inbox). Open one to read it, reply from your own email app, mark it as replied, or delete it. If Reply does nothing, copy the email address with the button beside it. Messages are also emailed to the communication email in [Settings → Site → General](/admin/settings/general), or to the addresses set in the Contact Form block.",
    ),
    (
        "messages",
        "How do I set up email?",
        "Go to [Settings → Integrations](/admin/settings/integrations) and connect an email provider. Until you do, invitations, password resets and notifications are not sent.",
    ),
    (
        "shop",
        "How do I handle an order?",
        "Open it from [Orders](/admin/orders). Paid orders have a Mark as fulfilled button to click once you have sent the items. The customer doesn’t get an email about it. If you clicked it by mistake, use Mark as not fulfilled.",
    ),
    (
        "shop",
        "How do I refund an order?",
        "Open the order and click Refund. You can refund part of the amount, and choose whether the items go back in stock. The money goes back to the customer through Stripe.",
    ),
    (
        "shop",
        "How do I start selling products?",
        "Connect Stripe under [Settings → Integrations](/admin/settings/integrations). Then open [Settings → Content → Content Types](/admin/settings/content-types) and turn on Sell these records for the type that holds your products. Shipping and tax are under [Settings → Integrations → Shop](/admin/settings/shop).",
    ),
    (
        "shop",
        "How do I take bookings?",
        "In [Settings → Content → Content Types](/admin/settings/content-types), turn on Take bookings for the type that holds your services. Set your weekly hours under [Settings → Availability](/admin/settings/bookings), then add the Booking block to a page. New bookings show up under [Bookings](/admin/bookings).",
    ),
    (
        "design",
        "How do I change my site colors and fonts?",
        "Go to [Settings → Design](/admin/settings/design). Colors, fonts and spacing apply to the whole site, so a change there updates every page.",
    ),
    (
        "design",
        "Can I use my own logo and favicon?",
        "Yes. Add your logo under [Settings → Design](/admin/settings/design). The favicon, the small icon in the browser tab, is under [Settings → Site → Identity](/admin/settings/identity).",
    ),
    (
        "design",
        "How do I edit the site navigation menus?",
        "In [Settings → Design → Menus](/admin/settings/menus) you can build header and footer menus, link to pages or custom URLs, and reorder items by dragging.",
    ),
    (
        "design",
        "Can I switch the admin between light and dark mode?",
        "Yes. Go to [Account → Appearance](/admin/account/appearance), from the menu at the top right, and pick Light, Dark, or System. Your choice is saved to your profile.",
    ),
    (
        "users",
        "How do I invite a team member?",
        "Go to [Users](/admin/users) and add them with their email and role. They get an invitation by email, which needs an email provider under [Settings → Integrations](/admin/settings/integrations).",
    ),
    (
        "users",
        "How do roles and permissions work?",
        "Each user has a role, and roles define what they can see and do. Manage them under [Settings → Team → User Roles](/admin/settings/roles). For example, an editor can work on content while only administrators change settings.",
    ),
    (
        "settings",
        "How do I connect Google Analytics?",
        "Add your credentials under [Settings → Integrations](/admin/settings/integrations). Once connected, visitor stats appear on the [Analytics](/admin/analytics) page.",
    ),
    (
        "settings",
        "Can I run my site in more than one language?",
        "Yes. Add languages under [Settings → Site → General](/admin/settings/general). Pages and records can then be edited in each language, and [Settings → Content → Translations](/admin/settings/translations) covers the words around your content, such as buttons and form messages.",
    ),
    (
        "settings",
        "How do I keep Wire Up up to date?",
        "[Settings → System → Updates](/admin/settings/updates) shows your current version and any available release. You can review the changelog and apply updates from there.",
    ),
    (
        "settings",
        "How do I restore a backup?",
        "[Settings → System → Backups](/admin/settings/backups) lists every backup, and you can download any of them. Restoring replaces the whole site, so it is done on the server with the command shown on that page. Ask your developer if you don’t have access to the server.",
    ),
    (
        "settings",
        "Where do I update my own name, email, or password?",
        "Edit your name and email in your [Account](/admin/account), from the menu at the top right, and your password under [Account → Password](/admin/account/password).",
    ),
];

#[derive(serde::Deserialize)]
pub struct HelpFilters {
    #[serde(default)]
    topic: String,
    #[serde(default)]
    answer: String,
}

const FILLER: [&str; 24] = [
    "how", "do", "does", "i", "a", "an", "the", "my", "can", "to", "is", "in", "on", "of", "for", "what", "where",
    "why", "change", "add", "set", "edit", "find", "make",
];

fn plain(answer: &str) -> String {
    answer
        .split('[')
        .map(|part| match part.split_once("](") {
            Some((label, rest)) => format!("{label}{}", rest.split_once(')').map_or("", |(_, after)| after)),
            None => part.to_owned(),
        })
        .collect()
}

pub async fn matching(term: &str, limit: usize) -> Vec<(String, String)> {
    let words: Vec<&str> = term.split_whitespace().collect();
    let telling: Vec<&str> = words
        .iter()
        .copied()
        .filter(|word| !FILLER.contains(&word.to_lowercase().trim_matches('?')))
        .collect();
    let wanted = if telling.is_empty() { words } else { telling }.join(" ");
    let wanted = wanted.trim_end_matches('?');
    let mut in_question = Vec::new();
    let mut in_answer = Vec::new();

    for (_, question, answer) in FAQS {
        let shown = t(question).await;
        let address = format!("/admin/help?answer={}", slug(question));
        if contained_in(&shown, wanted) {
            in_question.push((shown, address));
        } else if contained_in(&format!("{shown} {}", plain(&t(answer).await)), wanted) {
            in_answer.push((shown, address));
        }
    }

    in_question.into_iter().chain(in_answer).take(limit).collect()
}

pub async fn show(auth: Auth<User>, Query(filters): Query<HelpFilters>) -> laravel::Result<Page> {
    auth.user().await?.ok_or_else(|| laravel::abort(403))?;

    let mut categories: Vec<Value> = Vec::with_capacity(CATEGORIES.len());
    for (key, label, icon) in CATEGORIES {
        categories.push(json!({ "key": key, "label": t(label).await, "icon": icon }));
    }

    let mut faqs: Vec<Value> = Vec::with_capacity(FAQS.len());
    for (category, question, answer) in FAQS {
        faqs.push(json!({ "key": slug(question), "category": category, "question": t(question).await, "answer": t(answer).await }));
    }

    let topic = CATEGORIES
        .iter()
        .map(|(key, _, _)| *key)
        .find(|key| *key == filters.topic)
        .unwrap_or("all");

    Ok(inertia::render(
        "Help",
        props! { categories => categories, faqs => faqs, topic => topic, open => filters.answer },
    ))
}
