use std::collections::BTreeMap;

use app::blocks::template::{parse_video_url, srcset};
use app::blocks::{BlockOwner, BlockType, SiteRequest, color, heading, page_content};
use app::localization;
use app::models::behaviours::{BlockInput, HasBlocks};
use app::models::{HasSlugs, HasTranslations, Locale, Media, Page};
use app::services::settings;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

async fn page(title: &str) -> Page {
    let page = Page::factory()
        .published()
        .state(|page, _| page.metadata(Some(json!({ "published_locales": ["en", "fr"] }))))
        .create()
        .await
        .unwrap();
    page.store_translations(&BTreeMap::from([(
        "title".to_owned(),
        BTreeMap::from([("en".to_owned(), title.to_owned())]),
    )]))
    .await
    .unwrap();
    page.set_slugs().await.unwrap();

    page
}

fn input(block_type: &str, content: Value) -> BlockInput {
    BlockInput {
        id: None,
        r#type: block_type.to_owned(),
        content: content.as_object().cloned().unwrap_or_default(),
    }
}

async fn page_with_blocks(title: &str, blocks: Vec<BlockInput>) -> Page {
    let page = page(title).await;
    page.update_blocks(&blocks).await.unwrap();

    page
}

async fn render(app: &Application, blocks: Vec<BlockInput>) -> String {
    page_with_blocks("Home", blocks).await;
    let response = app.get("/").await;
    assert_eq!(response.status(), 200);

    let html = response.text();
    html.split_once("<body")
        .map_or(html.clone(), |(_, body)| body.to_owned())
}

fn list_fields(block_type: BlockType) -> Vec<(String, Map<String, Value>)> {
    block_type
        .default_content()
        .as_object()
        .unwrap()
        .iter()
        .filter_map(|(key, value)| {
            let first = value.as_array()?.first()?.as_object()?.clone();
            Some((key.clone(), first))
        })
        .collect()
}

#[laravel::test]
fn headings_promote_the_first_line_to_the_chosen_level() {
    assert_eq!(heading::html("<p>Our services</p>", "h2"), "<h2>Our services</h2>");
    assert_eq!(heading::html("Our services", "h2"), "<h2>Our services</h2>");
    assert_eq!(
        heading::html(r#"<p style="text-align: center">Centred</p>"#, "h2"),
        r#"<h2 style="text-align: center">Centred</h2>"#
    );
    assert_eq!(
        heading::html(r#"<p>Read the <a href="/docs">docs</a></p>"#, "h2"),
        r#"<h2>Read the <a href="/docs">docs</a></h2>"#
    );
    assert_eq!(
        heading::html("Hello <strong>world</strong>", "h2"),
        "<h2>Hello <strong>world</strong></h2>"
    );
    assert_eq!(
        heading::html("<h3>Authored</h3><p>Second line</p>", "h2"),
        "<h3>Authored</h3><p>Second line</p>"
    );
    assert_eq!(
        heading::html("<p>Line one</p><p>Line two</p>", "h2"),
        "<h2>Line one</h2><p>Line two</p>"
    );
    assert_eq!(
        heading::html("<p>Heading</p>trailing text", "h2"),
        "<h2>Heading</h2>trailing text"
    );
    assert_eq!(
        heading::html("<p> </p><p>The real heading</p>", "h2"),
        "<p> </p><h2>The real heading</h2>"
    );
    assert_eq!(
        heading::html("<div><p>Nested</p></div>", "h3"),
        "<h3><p>Nested</p></h3>"
    );
    assert_eq!(heading::html("<p>Small</p>", "h4"), "<h4>Small</h4>");
    assert_eq!(heading::html("   ", "h2"), "");
    assert_eq!(heading::level(None, "h2"), "h2");
    assert_eq!(heading::level(Some("h9"), "h1"), "h1");
    assert_eq!(heading::level(Some("h4"), "h1"), "h4");
    assert_eq!(heading::level(None, "h7"), "h2");
}

#[laravel::test]
fn colours_reject_anything_that_could_add_declarations() {
    assert_eq!(color::safe(Some(&json!(" #fff ")), ""), "#fff");
    assert_eq!(color::safe(Some(&json!("rgb(0, 0, 0)")), ""), "rgb(0, 0, 0)");
    assert_eq!(color::safe(Some(&json!("red;background:url(x)")), "none"), "none");
    assert_eq!(color::safe(Some(&json!(["red"])), "none"), "none");
    assert_eq!(
        color::style(&[
            ("background-color", Some(&json!("#000"))),
            ("color", Some(&json!("x;y")))
        ]),
        "background-color:#000"
    );
}

#[laravel::test]
fn video_urls_parse_into_provider_and_id() {
    let id = |url: &str| parse_video_url(url).map(|(provider, id)| format!("{provider}:{id}"));

    assert_eq!(
        id("https://www.youtube.com/watch?v=dQw4w9WgXcQ").as_deref(),
        Some("youtube:dQw4w9WgXcQ")
    );
    assert_eq!(
        id("https://youtu.be/dQw4w9WgXcQ").as_deref(),
        Some("youtube:dQw4w9WgXcQ")
    );
    assert_eq!(
        id("https://www.youtube.com/shorts/dQw4w9WgXcQ").as_deref(),
        Some("youtube:dQw4w9WgXcQ")
    );
    assert_eq!(
        id("https://www.youtube.com/watch?list=abc&v=dQw4w9WgXcQ&t=10").as_deref(),
        Some("youtube:dQw4w9WgXcQ")
    );
    assert_eq!(id("https://vimeo.com/123456789").as_deref(), Some("vimeo:123456789"));
    assert_eq!(
        id("https://player.vimeo.com/video/123456789").as_deref(),
        Some("vimeo:123456789")
    );
    assert_eq!(id("https://vimeo.com/channels/staff/42").as_deref(), Some("vimeo:42"));
    assert_eq!(id("https://example.com/clip.mp4"), None);
    assert_eq!(id(""), None);
}

#[laravel::test]
fn srcsets_stop_at_the_image_width() {
    let url = |width: i64| format!("u{width}");

    assert_eq!(srcset(&[800, 480, 1200], url, Some(700)), "u480 480w, u700 700w");
    assert_eq!(srcset(&[480, 800], url, None), "u480 480w, u800 800w");
    assert_eq!(srcset(&[480, 800], url, Some(2000)), "u480 480w, u800 800w");
}

#[laravel::test]
fn block_types_describe_themselves() {
    assert_eq!(BlockType::ALL.len(), 27);
    assert_eq!(BlockType::values().len(), 27);
    assert_eq!(
        BlockType::sorted().first().map(|block| block.label()),
        Some("Accordion")
    );
    assert!(
        BlockType::sorted()
            .windows(2)
            .all(|pair| pair[0].label() <= pair[1].label())
    );
    assert_eq!(BlockType::from_value("record-nav"), Some(BlockType::RecordNav));
    assert_eq!(BlockType::RecordNav.label(), "Previous / Next");
    assert!(!BlockType::Divider.has_anchor() && !BlockType::Spacer.has_anchor() && BlockType::Hero.has_anchor());
    assert_eq!(BlockType::Buttons.max_items(), Some(3));
    assert_eq!(
        BlockType::Divider.default_content(),
        json!({ "size": "medium", "style": "solid", "color": "", "width": "normal" })
    );
    assert_eq!(BlockType::Hero.frontend_view(), "site.blocks.hero");

    let first = BlockType::Team.default_content()["items"][0]["id"].clone();
    let second = BlockType::Team.default_content()["items"][0]["id"].clone();
    assert_ne!(first, second);
    assert_eq!(
        BlockType::Team.default_content()["items"][0]["socials"],
        json!({ "email": "", "website": "", "linkedin": "", "x": "", "instagram": "" })
    );
    assert!(BlockType::Collection.default_item().is_none());
}

#[laravel::test]
fn editor_titles_come_from_the_heading() {
    assert_eq!(
        BlockType::Hero.editor_title(&json!({ "heading": { "en": "My hero" } }), "en"),
        "My hero"
    );
    assert_eq!(
        BlockType::TextImage.editor_title(
            &json!({ "heading": { "en": "<p><span data-badge>For women</span></p><p>Hormones off</p>" } }),
            "en"
        ),
        "For women Hormones off"
    );
    assert_eq!(
        BlockType::Hero.editor_title(&json!({ "heading": { "en": "<p>Line one<br>Line two</p>" } }), "en"),
        "Line one Line two"
    );
    assert_eq!(
        BlockType::Spacer.editor_title(&json!({ "size": "large" }), "en"),
        "Spacer"
    );
    assert_eq!(
        BlockType::TextImage.editor_title(
            &json!({ "heading": { "en": format!("<p>{}</p>", "a".repeat(60)) } }),
            "en"
        ),
        format!("{}...", "a".repeat(50))
    );
}

#[laravel::test]
async fn every_block_type_renders_empty_and_with_its_defaults(app: Application) {
    let mut blocks: Vec<BlockInput> = BlockType::ALL
        .iter()
        .map(|block| input(block.value(), json!({})))
        .collect();
    blocks.extend(
        BlockType::ALL
            .iter()
            .map(|block| input(block.value(), block.default_content())),
    );
    blocks.push(input("not-a-block", json!({ "heading": { "en": "Ghost" } })));

    let html = render(&app, blocks).await;

    assert!(html.contains(r#"data-block="not-a-block""#));
    assert!(!html.contains("Ghost"));
}

#[laravel::test]
async fn blocks_survive_content_an_agent_shaped_wrongly(app: Application) {
    let hostile = [
        json!(["a", "b"]),
        json!({ "k": "v" }),
        json!(5),
        json!("text"),
        json!(true),
        json!(null),
    ];
    let mut blocks = Vec::new();

    for block_type in BlockType::ALL {
        let defaults = block_type.default_content();
        for field in defaults.as_object().unwrap().keys() {
            for value in &hostile {
                blocks.push(input(block_type.value(), json!({ field: value })));
            }
        }

        for (list, item) in list_fields(block_type) {
            blocks.push(input(block_type.value(), json!({ list.clone(): [{}] })));
            blocks.push(input(block_type.value(), json!({ list.clone(): { "first": item } })));
            for field in item.keys() {
                for value in &hostile {
                    blocks.push(input(block_type.value(), json!({ list.clone(): [{ field: value }] })));
                }
            }
        }
    }

    for heading in [
        json!({ "en": [] }),
        json!({ "en": { "k": "v" } }),
        json!({ "en": ["a", "b"] }),
    ] {
        blocks.push(input("rich-text", json!({ "heading": heading })));
    }

    render(&app, blocks).await;
}

#[laravel::test]
async fn a_page_hero_takes_the_h1_and_other_blocks_h2(app: Application) {
    let html = render(
        &app,
        vec![
            input(
                "hero",
                json!({
                    "heading": { "en": "<p>Welcome</p>" },
                    "height": "custom",
                    "customHeight": "640",
                    "headingSize": 300,
                    "headingColor": "#ff0000",
                    "background": { "type": "color", "gradient": { "start": "#111", "end": "#222", "direction": "to-r" } },
                }),
            ),
            input("rich-text", json!({ "heading": { "en": "<p>About us</p>" }, "body": { "en": "<p>Copy</p>" } })),
            input("rich-text", json!({ "headingLevel": "h3", "heading": { "en": "Sub" }, "body": { "en": "<p>Copy</p>" } })),
        ],
    )
    .await;

    assert!(html.contains("<h1>Welcome</h1>"));
    assert!(html.contains("<h2>About us</h2>"));
    assert!(html.contains("<h3>Sub</h3>"));
    assert!(html.contains("min-height:640px"));
    assert!(html.contains("background-image:linear-gradient(to right, #111, #222)"));
    assert!(html.contains(r#"style="color:#ff0000""#));
    assert!(html.contains(r#"data-block="hero" class="-mb-16""#));
    assert!(html.contains(r#"<div data-block="rich-text">"#));
}

#[laravel::test]
async fn block_spacing_follows_the_settings(app: Application) {
    settings::set(vec![
        ("block_spacing".to_owned(), json!("large")),
        ("block_space_top".to_owned(), json!(false)),
    ])
    .await
    .unwrap();

    let html = render(
        &app,
        vec![input("rich-text", json!({ "body": { "en": "<p>Copy</p>" } }))],
    )
    .await;

    assert!(html.contains(r#"<article class="flex w-full flex-col gap-20 mb-40">"#));
    assert!(html.contains(r#"<div data-block="rich-text">"#));
}

#[laravel::test]
async fn media_blocks_build_image_and_file_urls(app: Application) {
    Media::factory()
        .state(|media, _| {
            media
                .source("media/hero.jpg")
                .alt_text(Some("From the library".to_owned()))
        })
        .create()
        .await
        .unwrap();
    Media::factory()
        .state(|media, _| media.source("media/secret.pdf").is_private(true))
        .create()
        .await
        .unwrap();

    let html = render(
        &app,
        vec![
            input(
                "photo",
                json!({
                    "image": {
                        "source": "media/hero.jpg",
                        "width": 1000,
                        "crop": { "desktop": { "crop_w": 900, "crop_h": 600, "crop_x": 5, "crop_y": 0 } },
                    },
                    "imageLink": { "link": { "type": "anchor", "value": "#contact" } },
                }),
            ),
            input(
                "downloads",
                json!({ "files": [
                    { "source": "media/guide.pdf", "filename": "guide.pdf", "size": 1_572_864, "icon": "document" },
                    { "source": "media/secret.pdf", "filename": "secret.pdf" },
                ] }),
            ),
            input(
                "audio",
                json!({ "audio": { "source": "media/song.mp3", "mime_type": "audio/mpeg" } }),
            ),
        ],
    )
    .await;

    assert!(html.contains(r##"href="#contact""##));
    assert!(html.contains("/img/w=1600,q=80,fm=webp,crop=900-600-5-0/media/hero.jpg"));
    assert!(html.contains(&format!(
        "{} 800w",
        app::services::image_service::url("w=800,q=80,fm=webp,crop=900-600-5-0", "media/hero.jpg")
    )));
    assert!(html.contains("900w"));
    assert!(!html.contains("1200w"));
    assert!(html.contains(r#"alt="From the library""#));
    assert!(html.contains(r#"href="/storage/media/guide.pdf""#));
    assert!(html.contains(r#"download="guide.pdf""#));
    assert!(html.contains("1.5 MB"));
    assert!(!html.contains("secret.pdf"));
    assert!(html.contains(r#"<source src="/storage/media/song.mp3" type="audio/mpeg" />"#));
}

#[laravel::test]
async fn video_blocks_embed_providers_and_files(app: Application) {
    let html = render(
        &app,
        vec![
            input(
                "video",
                json!({ "source": "url", "url": "https://youtu.be/dQw4w9WgXcQ", "autoplay": true, "loop": true, "controls": false }),
            ),
            input("video", json!({ "source": "url", "url": "https://vimeo.com/123", "aspect": "custom", "customAspect": "21:9" })),
            input("video", json!({ "source": "url", "url": "https://example.com/clip.mp4", "aspect": "9:16" })),
        ],
    )
    .await;

    assert!(html.contains(
        "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?rel=0&amp;modestbranding=1&amp;playsinline=1&amp;autoplay=1&amp;mute=1&amp;loop=1&amp;playlist=dQw4w9WgXcQ&amp;controls=0"
    ));
    assert!(html.contains("https://player.vimeo.com/video/123?dnt=1"));
    assert!(html.contains("aspect-ratio: 21 / 9"));
    assert!(html.contains(r#"<source src="https://example.com/clip.mp4" />"#));
    assert!(html.contains("aspect-[9/16] mx-auto w-full max-w-sm"));
}

#[laravel::test]
async fn interactive_blocks_render_their_data_hooks(app: Application) {
    let html = render(
        &app,
        vec![
            input(
                "accordion",
                json!({ "items": [
                    { "title": { "en": "First" }, "body": { "en": "<p>One</p>" } },
                    { "title": { "en": "Second" }, "body": { "en": "<p>Two</p>" } },
                ] }),
            ),
            input(
                "gallery",
                json!({ "media": [
                    { "source": "media/a.jpg", "metadata": { "caption": "Sunset" } },
                    { "source": "media/clip.mp4", "mime_type": "video/mp4", "thumbnail": "media/clip.jpg" },
                ] }),
            ),
            input(
                "testimonials",
                json!({ "layout": "carousel", "amberStars": true, "items": [
                    { "quote": { "en": "<p>Great</p>" }, "author": { "en": "Ana" }, "rating": 9 },
                    { "quote": { "en": "<p>Fine</p>" }, "author": { "en": "Bo" } },
                ] }),
            ),
            input(
                "code",
                json!({ "code": "<b>hi</b>", "language": "Rust!", "filename": "main.rs" }),
            ),
        ],
    )
    .await;

    assert!(html.contains(r#"name="accordion-1""#));
    assert_eq!(html.matches("<details").count(), 2);
    assert!(html.contains("data-gallery-open=\"1\""));
    assert!(html.contains(r#"data-full="/storage/media/clip.mp4""#));
    assert!(html.contains(r#"data-caption="Sunset""#));
    assert!(html.contains("/img/w=800,h=800,q=80,fm=webp/media/clip.jpg"));
    assert!(html.contains("data-carousel-track"));
    assert_eq!(html.matches("size-5 text-amber-400").count(), 5);
    assert_eq!(html.matches("size-5 text-current/20").count(), 0);
    assert!(html.contains(r#"class="language-plaintext">&lt;b&gt;hi&lt;/b&gt;</code>"#));
}

#[laravel::test]
async fn team_sponsor_and_location_blocks_resolve_their_links(app: Application) {
    settings::set(vec![("google_maps_api_key".to_owned(), json!("key 1"))])
        .await
        .unwrap();

    let html = render(
        &app,
        vec![
            input(
                "team",
                json!({ "items": [{
                    "name": { "en": "Ana" },
                    "socials": { "x": "https://x.com/ana", "email": "ana@example.com", "website": "https://ana.dev", "myspace": "nope" },
                }] }),
            ),
            input(
                "sponsors",
                json!({ "layout": "grouped", "items": [
                    { "logo": { "source": "media/a.png" }, "name": { "en": "Acme" }, "tier": "Gold", "link": "javascript:alert(1)" },
                    { "logo": { "source": "media/b.png" }, "name": { "en": "Beta" }, "tier": "Silver" },
                    { "logo": { "source": "media/c.png" }, "name": { "en": "Gamma" }, "tier": "Gold" },
                ] }),
            ),
            input(
                "location",
                json!({ "map": "1 Main St", "phone": "+1 (555) 010-2000", "directions": { "enabled": true, "text": { "en": "Get directions" } } }),
            ),
        ],
    )
    .await;

    let email = html.find("mailto:ana@example.com").unwrap();
    let website = html.find("https://ana.dev").unwrap();
    let x = html.find("https://x.com/ana").unwrap();
    assert!(email < website && website < x);
    assert!(html.contains("/images/socials/x-twitter-solid.svg"));
    assert!(!html.contains("nope"));
    assert!(html.find(">Gold<").unwrap() < html.find(">Silver<").unwrap());
    assert!(html.find(r#"alt="Gamma""#).unwrap() < html.find(">Silver<").unwrap());
    assert!(!html.contains("javascript:alert"));
    assert!(html.contains("https://www.google.com/maps/embed/v1/place?key=key+1&amp;q=1+Main+St"));
    assert!(html.contains(r#"href="tel:+15550102000""#));
    assert!(html.contains("https://www.google.com/maps/search/?api=1&amp;query=1+Main+St"));
}

#[laravel::test]
async fn block_text_falls_back_to_the_default_locale(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    page_with_blocks(
        "Home",
        vec![input(
            "stats",
            json!({ "items": [{ "value": { "en": "10", "fr": "dix" }, "label": { "en": "Years" } }] }),
        )],
    )
    .await;

    app.get("/fr").await.assert_ok().assert_see("dix").assert_see("Years");
}

#[laravel::test]
async fn only_pages_with_a_code_block_load_the_highlighter(_: Application) {
    let with_code = page_with_blocks("Docs", vec![input("code", json!({ "code": "fn main() {}" }))]).await;
    let without_code = page_with_blocks("About", vec![input("rich-text", json!({}))]).await;

    let request = SiteRequest::default();

    assert!(
        page_content(BlockOwner::Page(&with_code), &request)
            .await
            .unwrap()
            .has_code
    );
    assert!(
        !page_content(BlockOwner::Page(&without_code), &request)
            .await
            .unwrap()
            .has_code
    );
}
