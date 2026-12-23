use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

use crate::localization::t;
use crate::models::User;

const CATEGORIES: [(&str, &str, &str); 5] = [
    ("getting-started", "Getting Started", "rocket-launch"),
    ("content", "Content", "document-text"),
    ("design", "Design", "swatch"),
    ("users", "Users & Roles", "user-group"),
    ("settings", "Settings", "cog-6-tooth"),
];

const FAQS: [(&str, &str, &str); 18] = [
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
        "Open the page from Pages, then use the status control in the editor. Unpublished pages stay hidden from visitors but remain fully editable and previewable by your team.",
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
        "How do I organise content with categories?",
        "Use Categories in the sidebar to create and manage taxonomies, then assign them to records while editing. Categories help group and filter related content on the front end.",
    ),
    (
        "content",
        "Where do uploaded images and files live?",
        "Everything you upload is stored in the Media library, opened from the sidebar. You can reuse any item across pages, records, and settings, so there is no need to upload the same file twice.",
    ),
    (
        "design",
        "How do I change my site colours and fonts?",
        "Go to Settings → Design. Theme tokens for colours, typography, and spacing apply across the whole front end, so a change there updates every page consistently.",
    ),
    (
        "design",
        "Can I use my own logo and favicon?",
        "Yes — set them under Settings → Identity. They appear in the admin sidebar, the browser tab, and on your live site.",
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
        "Where do I update my own name, email, or password?",
        "Open the account menu at the top right and choose Account. From there you can edit your profile, and change your password under Account → Password.",
    ),
];

pub async fn show(auth: Auth<User>) -> laravel::Result<Page> {
    auth.user().await?.ok_or_else(|| laravel::abort(403))?;

    let mut categories: Vec<Value> = Vec::with_capacity(CATEGORIES.len());
    for (key, label, icon) in CATEGORIES {
        categories.push(json!({ "key": key, "label": t(label).await, "icon": icon }));
    }

    let mut faqs: Vec<Value> = Vec::with_capacity(FAQS.len());
    for (category, question, answer) in FAQS {
        faqs.push(json!({ "category": category, "question": t(question).await, "answer": t(answer).await }));
    }

    Ok(inertia::render(
        "Help",
        props! { categories => categories, faqs => faqs },
    ))
}
