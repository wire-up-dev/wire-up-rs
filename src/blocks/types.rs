use laravel::str::Str;
use serde_json::{Value, json};

use crate::models::behaviours::strip_tags;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockType {
    Hero,
    TextImage,
    Location,
    Accordion,
    Gallery,
    Video,
    Photo,
    Testimonials,
    Sponsors,
    FeatureCards,
    Collection,
    Search,
    Buttons,
    Audio,
    Downloads,
    RichText,
    Code,
    Stats,
    Team,
    Pricing,
    ContactForm,
    Newsletter,
    Booking,
    Breadcrumb,
    RecordNav,
    Spacer,
    Divider,
    Linked,
}

impl BlockType {
    pub const ALL: [Self; 28] = [
        Self::Hero,
        Self::TextImage,
        Self::Location,
        Self::Accordion,
        Self::Gallery,
        Self::Video,
        Self::Photo,
        Self::Testimonials,
        Self::Sponsors,
        Self::FeatureCards,
        Self::Collection,
        Self::Search,
        Self::Buttons,
        Self::Audio,
        Self::Downloads,
        Self::RichText,
        Self::Code,
        Self::Stats,
        Self::Team,
        Self::Pricing,
        Self::ContactForm,
        Self::Newsletter,
        Self::Booking,
        Self::Breadcrumb,
        Self::RecordNav,
        Self::Spacer,
        Self::Divider,
        Self::Linked,
    ];

    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|block_type| block_type.value() == value)
    }

    pub fn values() -> Vec<&'static str> {
        Self::ALL.iter().map(|block_type| block_type.value()).collect()
    }

    pub fn sorted() -> Vec<Self> {
        let mut types = Self::ALL.to_vec();
        types.sort_by_key(|block_type| block_type.label());

        types
    }

    pub fn value(self) -> &'static str {
        match self {
            Self::Hero => "hero",
            Self::TextImage => "text-image",
            Self::Location => "location",
            Self::Accordion => "accordion",
            Self::Gallery => "gallery",
            Self::Video => "video",
            Self::Photo => "photo",
            Self::Testimonials => "testimonials",
            Self::Sponsors => "sponsors",
            Self::FeatureCards => "feature-cards",
            Self::Collection => "collection",
            Self::Search => "search",
            Self::Buttons => "buttons",
            Self::Audio => "audio",
            Self::Downloads => "downloads",
            Self::RichText => "rich-text",
            Self::Code => "code",
            Self::Stats => "stats",
            Self::Team => "team",
            Self::Pricing => "pricing",
            Self::ContactForm => "contact-form",
            Self::Newsletter => "newsletter",
            Self::Booking => "booking",
            Self::Breadcrumb => "breadcrumb",
            Self::RecordNav => "record-nav",
            Self::Spacer => "spacer",
            Self::Divider => "divider",
            Self::Linked => "linked",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hero => "Hero",
            Self::TextImage => "Text + Image",
            Self::Location => "Location",
            Self::Accordion => "Accordion",
            Self::Gallery => "Gallery",
            Self::Video => "Video",
            Self::Photo => "Photo",
            Self::Testimonials => "Testimonials",
            Self::Sponsors => "Sponsors",
            Self::FeatureCards => "Feature Cards",
            Self::Collection => "Collection",
            Self::Search => "Search",
            Self::Buttons => "Buttons",
            Self::Audio => "Audio",
            Self::Downloads => "Downloads",
            Self::RichText => "Rich Text",
            Self::Code => "Code",
            Self::Stats => "Stats",
            Self::Team => "Team",
            Self::Pricing => "Pricing",
            Self::ContactForm => "Contact Form",
            Self::Newsletter => "Newsletter",
            Self::Booking => "Booking",
            Self::Breadcrumb => "Breadcrumb",
            Self::RecordNav => "Previous / Next",
            Self::Spacer => "Spacer",
            Self::Divider => "Divider",
            Self::Linked => "Linked block",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Hero => "gallery-thumbnails",
            Self::TextImage => "layout-list",
            Self::Location => "map",
            Self::Accordion => "list-collapse",
            Self::Gallery => "images",
            Self::Video => "video-camera",
            Self::Photo => "photo",
            Self::Testimonials => "chat-bubble-left-right",
            Self::Sponsors => "handshake",
            Self::FeatureCards => "squares-2x2",
            Self::Collection => "rectangle-stack",
            Self::Search => "magnifying-glass",
            Self::Buttons => "cursor-arrow-rays",
            Self::Audio => "musical-note",
            Self::Downloads => "arrow-down-tray",
            Self::RichText => "document-text",
            Self::Code => "code-bracket",
            Self::Stats => "chart-bar",
            Self::Team => "users",
            Self::Pricing => "currency-dollar",
            Self::ContactForm => "mail",
            Self::Newsletter => "newspaper",
            Self::Booking => "calendar-days",
            Self::Breadcrumb => "chevron-right",
            Self::Spacer => "arrows-up-down",
            Self::Divider => "minus",
            Self::Linked => "link",
            Self::RecordNav => "arrows-right-left",
        }
    }

    pub fn has_anchor(self) -> bool {
        !matches!(self, Self::Spacer | Self::Divider)
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Hero => "Full-width banner with a heading, subheading and background image.",
            Self::TextImage => "A block of text alongside an image.",
            Self::Location => "An embedded map alongside address and contact details.",
            Self::Accordion => "Collapsible sections of content, great for services or FAQs.",
            Self::Gallery => "A responsive grid of images and videos with an optional lightbox.",
            Self::Video => {
                "A video player using an uploaded file, a YouTube or Vimeo link, or a direct video URL, at a preset, custom or file-derived aspect ratio."
            }
            Self::Photo => {
                "A single image, shown at container width or full-bleed, with an optional link and an optional frame that sets product shots off the page."
            }
            Self::Testimonials => "Customer quotes shown in a grid, carousel or single column.",
            Self::Sponsors => "Sponsor and partner logos shown in a grid, marquee or grouped by tier.",
            Self::FeatureCards => {
                "A responsive grid of cards, each with an image or icon, a title and a short description."
            }
            Self::Collection => {
                "Display records from a content type as a carousel, grid or list — by latest, category or a hand-picked set."
            }
            Self::Search => "A search box that finds records across the content types you choose, grouped by type.",
            Self::Buttons => "A row of call-to-action buttons linking to pages, sections or external URLs.",
            Self::Audio => "An audio player for a single uploaded track or recording.",
            Self::Downloads => "A list of downloadable files such as PDFs, documents or archives.",
            Self::RichText => "A standalone block of formatted text with an optional heading.",
            Self::Code => "A syntax-highlighted code snippet with an optional filename and copy button.",
            Self::Stats => "Eye-catching numbers or statistics shown in a row.",
            Self::Team => "A grid of team members with a photo, role, bio and social links.",
            Self::Pricing => "Pricing plans shown side by side, each with features and a button.",
            Self::ContactForm => "A contact form that emails you and stores each submission.",
            Self::Newsletter => {
                "An email sign-up that adds people to your newsletter list and keeps each sign-up in the Inbox."
            }
            Self::Booking => {
                "Lets visitors pick one of your services and a free time, then book it, paying first if the service charges."
            }
            Self::Breadcrumb => "The trail back to the home page, built automatically from where this page sits.",
            Self::RecordNav => {
                "Links to the record published before and after this one, for reading a series in order. Shows nothing on a page."
            }
            Self::Spacer => "Adjustable vertical spacing between blocks.",
            Self::Divider => "A horizontal divider line, in your chosen thickness, style and colour.",
            Self::Linked => "Shows a block from another page. Editing the original changes it everywhere.",
        }
    }

    pub fn default_item(self) -> Option<Value> {
        let id = laravel::str::uuid().to_string();

        match self {
            Self::Accordion => Some(json!({ "id": id, "title": [], "body": [] })),
            Self::Testimonials => Some(json!({
                "id": id, "quote": [], "author": [], "role": [], "avatar": null, "rating": 0,
            })),
            Self::Sponsors => Some(json!({ "id": id, "logo": null, "name": [], "link": "", "tier": "" })),
            Self::FeatureCards => Some(json!({
                "id": id, "media": "image", "image": null, "icon": "", "title": [], "body": [], "cta": default_cta(),
            })),
            Self::Buttons => Some(json!({
                "id": id, "text": [], "variant": "primary", "link": { "type": "url", "value": "", "newTab": false },
            })),
            Self::Stats => Some(json!({ "id": id, "value": [], "label": [] })),
            Self::Team => Some(json!({
                "id": id, "photo": null, "name": [], "role": [], "bio": [],
                "socials": { "email": "", "website": "", "linkedin": "", "x": "", "instagram": "" },
            })),
            Self::Pricing => Some(json!({
                "id": id, "name": [], "price": [], "period": [], "description": [], "features": [],
                "featured": false, "badge": [], "cta": default_cta(),
            })),
            _ => None,
        }
    }

    pub fn max_items(self) -> Option<usize> {
        (self == Self::Buttons).then_some(3)
    }

    pub fn default_content(self) -> Value {
        let cta = default_cta();
        let link = json!({ "type": "url", "value": "", "newTab": false });
        let button = json!({ "enabled": false, "text": [], "link": link });
        let items = json!([self.default_item()]);

        match self {
            Self::Hero => json!({
                "heading": [],
                "headingLevel": "",
                "subheading": [],
                "align": "center",
                "verticalAlign": "center",
                "width": "full",
                "height": "auto",
                "customHeight": null,
                "headingSize": null,
                "subheadingSize": null,
                "dimSubheading": true,
                "flush": true,
                "headingColor": null,
                "subheadingColor": null,
                "background": {
                    "type": "image",
                    "image": null,
                    "video": null,
                    "gradient": { "start": null, "end": null, "direction": "to-b" },
                },
                "ctaPrimary": cta,
                "ctaSecondary": cta,
            }),
            Self::TextImage => json!({
                "heading": [],
                "headingLevel": "",
                "body": [],
                "image": null,
                "imageRatio": "auto",
                "imageRadius": "default",
                "columnSplit": "even",
                "reverseLayout": false,
                "hasBackground": false,
                "bg": null,
                "textColor": null,
                "ctaPrimary": cta,
                "ctaSecondary": cta,
            }),
            Self::Location => json!({
                "heading": [],
                "headingLevel": "",
                "name": [],
                "address": [],
                "hours": [],
                "map": "",
                "phone": "",
                "email": "",
                "columnSplit": "even",
                "reverseLayout": false,
                "hasBackground": false,
                "bg": null,
                "textColor": null,
                "directions": { "enabled": false, "text": [], "bg": null, "textColor": null },
            }),
            Self::Accordion => json!({
                "heading": [],
                "headingLevel": "",
                "icon": "chevron",
                "exclusive": true,
                "hasBackground": false,
                "items": items,
            }),
            Self::Gallery => json!({
                "heading": [],
                "headingLevel": "",
                "media": [],
                "columns": 3,
                "lightbox": true,
                "hasBackground": false,
            }),
            Self::Video => json!({
                "source": "upload",
                "video": null,
                "url": "",
                "poster": null,
                "aspect": "16:9",
                "customAspect": "",
                "autoplay": false,
                "loop": false,
                "muted": false,
                "controls": true,
                "hasBackground": false,
                "heading": [],
                "headingLevel": "",
                "intro": [],
            }),
            Self::Photo => json!({
                "image": null,
                "width": "normal",
                "frame": false,
                "hasBackground": false,
                "imageLink": { "link": link },
                "heading": [],
                "headingLevel": "",
                "intro": [],
            }),
            Self::Testimonials => json!({
                "layout": "grid",
                "columns": 3,
                "hasBackground": false,
                "amberStars": false,
                "cardBg": null,
                "cardText": null,
                "heading": [],
                "headingLevel": "",
                "intro": [],
                "items": items,
            }),
            Self::Sponsors => json!({
                "layout": "grid",
                "columns": 4,
                "hasBackground": false,
                "grayscale": false,
                "showNames": false,
                "heading": [],
                "headingLevel": "",
                "intro": [],
                "items": items,
            }),
            Self::FeatureCards => json!({
                "layout": "grid",
                "columns": 3,
                "imageHeight": "medium",
                "imageShape": "natural",
                "imageFit": "cover",
                "imageRounded": false,
                "linkCards": false,
                "hasBackground": false,
                "cardStyle": true,
                "cardBg": null,
                "cardText": null,
                "heading": [],
                "headingLevel": "",
                "intro": [],
                "button": button,
                "items": items,
            }),
            Self::Collection => json!({
                "recordTypeId": null,
                "source": "latest",
                "recordIds": [],
                "categoryId": null,
                "limit": 12,
                "layout": "grid",
                "columns": 3,
                "showImage": true,
                "imageShape": "landscape",
                "imageFit": "cover",
                "cardBg": null,
                "cardText": null,
                "dimText": true,
                "fields": [],
                "fieldPosition": "footer",
                "perPage": 6,
                "pagination": "none",
                "hasBackground": false,
                "heading": [],
                "headingLevel": "",
                "button": button,
            }),
            Self::Search => json!({
                "sources": [],
                "labels": [],
                "heading": [],
                "headingLevel": "",
                "placeholder": [],
                "layout": "grid",
                "columns": 3,
                "showImage": true,
                "imageShape": "landscape",
                "imageFit": "cover",
                "perType": 4,
                "hasBackground": false,
            }),
            Self::Buttons => json!({ "align": "center", "hasBackground": false, "items": items }),
            Self::Audio => json!({
                "audio": null,
                "hasBackground": false,
                "heading": [],
                "headingLevel": "",
                "intro": [],
            }),
            Self::Downloads => json!({
                "files": [],
                "columns": 1,
                "hasBackground": false,
                "heading": [],
                "headingLevel": "",
                "intro": [],
            }),
            Self::RichText => json!({
                "heading": [],
                "headingLevel": "",
                "body": [],
                "width": "normal",
                "align": "left",
                "hasBackground": false,
            }),
            Self::Code => json!({
                "code": "",
                "language": "php",
                "filename": "",
                "wrap": false,
                "hasBackground": false,
                "heading": [],
                "headingLevel": "",
                "intro": [],
            }),
            Self::Stats => json!({
                "columns": 4,
                "layout": "plain",
                "hasBackground": false,
                "heading": [],
                "headingLevel": "",
                "intro": [],
                "items": items,
            }),
            Self::Team => json!({
                "columns": 3,
                "layout": "circle",
                "hasBackground": false,
                "heading": [],
                "headingLevel": "",
                "intro": [],
                "items": items,
            }),
            Self::Pricing => json!({
                "columns": 3,
                "hasBackground": false,
                "heading": [],
                "headingLevel": "",
                "intro": [],
                "items": items,
            }),
            Self::ContactForm => json!({
                "formName": "",
                "layout": "stacked",
                "hasBackground": false,
                "panelBg": null,
                "panelText": null,
                "textareaRows": 5,
                "submitAlign": "left",
                "heading": [],
                "headingLevel": "",
                "description": [],
                "submitText": [],
                "successMessage": [],
                "recipient": "",
                "autoReply": false,
                "autoReplySubject": [],
                "autoReplyMessage": [],
                "fieldOrder": ["name", "email", "message"],
                "fields": {
                    "name": { "required": true, "label": [], "placeholder": [], "column": "left" },
                    "email": { "required": true, "label": [], "placeholder": [], "column": "left" },
                    "phone": { "required": false, "label": [], "placeholder": [], "column": "left" },
                    "subject": { "required": false, "label": [], "placeholder": [], "column": "left" },
                    "message": { "required": true, "label": [], "placeholder": [], "column": "right" },
                },
                "customFields": [],
            }),
            Self::Booking => json!({
                "heading": [],
                "headingLevel": "",
                "intro": [],
                "recordIds": [],
                "showPrices": true,
                "phone": "optional",
                "align": "left",
                "submitText": [],
                "successMessage": [],
                "hasBackground": false,
            }),
            Self::Newsletter => json!({
                "heading": [],
                "headingLevel": "",
                "intro": [],
                "askName": false,
                "namePlaceholder": [],
                "emailPlaceholder": [],
                "buttonText": [],
                "successMessage": [],
                "privacyNote": [],
                "layout": "inline",
                "align": "center",
                "hasBackground": false,
            }),
            Self::Breadcrumb => json!({
                "align": "center",
                "separator": "/",
                "showHome": true,
                "homeLabel": [],
                "hasBackground": false,
            }),
            Self::RecordNav => json!({
                "previousLabel": [],
                "nextLabel": [],
                "showTitles": true,
                "sameCategory": false,
                "hasBackground": false,
            }),
            Self::Spacer => json!({ "size": "medium" }),
            Self::Linked => json!({ "block": null }),
            Self::Divider => json!({ "size": "medium", "style": "solid", "color": "", "width": "normal" }),
        }
    }

    pub fn editor_title(self, content: &Value, locale: &str) -> String {
        let heading = content
            .get("heading")
            .and_then(|heading| heading.get(locale))
            .map(|heading| match heading {
                Value::String(text) => text.clone(),
                Value::Number(number) => number.to_string(),
                Value::Bool(true) => "1".to_owned(),
                _ => String::new(),
            })
            .unwrap_or_default();
        let text = strip_tags(&block_breaks_to_spaces(&heading)).squish().limit(50);

        if text.is_empty() { self.label().to_owned() } else { text }
    }

    pub fn frontend_view(self) -> String {
        format!("site.blocks.{}", self.value())
    }
}

fn default_cta() -> Value {
    json!({
        "enabled": false,
        "text": [],
        "link": { "type": "url", "value": "", "newTab": false },
        "bg": null,
        "textColor": null,
    })
}

pub fn block_breaks_to_spaces(html: &str) -> String {
    let mut output = String::with_capacity(html.len());
    let mut index = 0;

    while let Some(offset) = html[index..].find('<') {
        let start = index + offset;
        output.push_str(&html[index..start]);
        let Some(length) = html[start..].find('>') else {
            output.push_str(&html[start..]);
            return output;
        };
        let tag = html[start + 1..start + length].to_ascii_lowercase();
        let is_break = tag.strip_prefix('/').is_some_and(|name| {
            matches!(
                name.trim(),
                "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
            )
        }) || tag
            .strip_prefix("br")
            .is_some_and(|rest| rest.trim().trim_end_matches('/').trim().is_empty());

        if is_break {
            output.push(' ');
        } else {
            output.push_str(&html[start..=start + length]);
        }
        index = start + length + 1;
    }
    output.push_str(&html[index..]);

    output
}
