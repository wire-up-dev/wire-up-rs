use laravel::db;
use laravel::model::create;
use serde_json::{Value, json};

use crate::blocks::BlockType;
use crate::localization;
use crate::models::behaviours::{Content, HasSlugs, HasTranslations, TranslatedTexts};
use crate::models::{Block, ContentStatus, Page};
use crate::services::settings;

pub async fn seed_if_empty() -> laravel::Result<bool> {
    if Page::query().exists().await? {
        return Ok(false);
    }

    let locale = localization::default_locale();

    db::transaction(async |_| {
        let home = add_page(&locale, "Home", "Welcome to our website!", home_blocks(&locale)).await?;
        settings::set([("home_page_id".to_owned(), json!(home.id))]).await?;

        add_page(&locale, "About", "Who we are and what we do.", about_blocks(&locale)).await?;
        add_page(&locale, "Contact", "Get in touch with us.", contact_blocks(&locale)).await?;

        Ok(())
    })
    .await?;

    Ok(true)
}

async fn add_page(
    locale: &str,
    title: &str,
    description: &str,
    blocks: Vec<(BlockType, Value)>,
) -> laravel::Result<Page> {
    let page = create!(Page {
        status: ContentStatus::Draft,
        metadata: json!({ "published_locales": [locale] }),
    })
    .await?;

    page.store_translations(&TranslatedTexts::from([
        ("title".to_owned(), [(locale.to_owned(), title.to_owned())].into()),
        (
            "description".to_owned(),
            [(locale.to_owned(), description.to_owned())].into(),
        ),
    ]))
    .await?;
    page.set_slugs().await?;

    for (position, (block_type, content)) in blocks.into_iter().enumerate() {
        create!(Block {
            blockable_type: Page::blockable(),
            blockable_id: page.id,
            r#type: block_type.value().to_owned(),
            position: u32::try_from(position).unwrap_or(u32::MAX),
            content: Some(content),
        })
        .await?;
    }

    Ok(page)
}

fn home_blocks(locale: &str) -> Vec<(BlockType, Value)> {
    vec![
        (
            BlockType::Hero,
            json!({
                "align": "center",
                "verticalAlign": "center",
                "width": "full",
                "height": "auto",
                "background": { "type": "color", "image": null, "video": null, "gradient": { "start": null, "end": null, "direction": "to-b" } },
                "heading": { locale: "Welcome to our website!" },
                "subheading": { locale: "We are glad you are here." },
            }),
        ),
        (
            BlockType::RichText,
            json!({
                "heading": {},
                "body": { locale: "<p>This is your homepage. Replace this text with a short introduction to what you do, and add more blocks to bring it to life.</p>" },
                "align": "left",
            }),
        ),
    ]
}

fn about_blocks(locale: &str) -> Vec<(BlockType, Value)> {
    vec![(
        BlockType::RichText,
        json!({
            "heading": { locale: "About us" },
            "body": { locale: "<p>Tell your story here — who you are, what you do, and why it matters. A few honest paragraphs go a long way.</p>" },
            "align": "left",
        }),
    )]
}

fn contact_blocks(locale: &str) -> Vec<(BlockType, Value)> {
    let mut content = BlockType::ContactForm.default_content();
    content["heading"] = json!({ locale: "Get in touch" });
    content["description"] =
        json!({ locale: "<p>Have a question? Send us a message and we will get back to you.</p>" });

    vec![(BlockType::ContactForm, content)]
}
