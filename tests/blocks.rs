use std::collections::BTreeMap;

use app::blocks::template::{parse_video_url, srcset};
use app::blocks::{BlockOwner, BlockType, SiteRequest, color, heading, page_content};
use app::localization;
use app::models::behaviours::{BlockInput, HasBlocks};
use app::models::{ContentStatus, HasSlugs, HasTranslations, Locale, Media, Page};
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
    assert_eq!(BlockType::ALL.len(), 28);
    assert_eq!(BlockType::values().len(), 28);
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
async fn a_cleared_translation_shows_the_main_language(app: Application) {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
    page_with_blocks(
        "Home",
        vec![
            input(
                "rich-text",
                json!({ "heading": { "en": "Opening hours", "fr": "" }, "body": { "en": "<p>Every day</p>", "fr": "<p></p>" } }),
            ),
            input(
                "contact-form",
                json!({
                    "heading": { "en": "Write to us", "fr": " " },
                    "fields": { "name": { "label": { "en": "Who are you", "fr": "" } } },
                    "submitText": { "en": "Send it", "fr": "" },
                }),
            ),
            input("breadcrumb", json!({ "showHome": true, "homeLabel": { "en": "Start here", "fr": "" } })),
        ],
    )
    .await;

    app.get("/fr")
        .await
        .assert_ok()
        .assert_see("Opening hours")
        .assert_see("Every day")
        .assert_see("Write to us")
        .assert_see("Who are you")
        .assert_see("Send it");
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

fn chunks(html: &str, block_type: &str) -> Vec<String> {
    html.split(&format!(r#"data-block="{block_type}""#))
        .skip(1)
        .map(|chunk| chunk.split("data-block=").next().unwrap_or_default().to_owned())
        .collect()
}

#[laravel::test]
async fn headings_in_body_copy_and_code_blocks_render_as_written(app: Application) {
    let html = render(
        &app,
        vec![
            input(
                "rich-text",
                json!({ "body": { "en": "<h2>A section inside the copy</h2><p>Body copy.</p>" } }),
            ),
            input(
                "code",
                json!({ "code": "<?php\necho 'hi <script>';", "language": "php", "filename": "app/Demo.php", "wrap": false }),
            ),
        ],
    )
    .await;

    assert!(html.contains("<h2>A section inside the copy</h2>"));
    assert!(html.contains("wire-prose"));
    let code = &chunks(&html, "code")[0];
    assert!(code.contains(r#"class="language-php""#));
    assert!(code.contains("data-highlight"));
    assert!(code.contains("app/Demo.php"));
    assert!(code.contains("&lt;?php"));
    assert!(code.contains("&lt;script&gt;"));
    assert!(!code.contains("<script>"));
    assert!(code.contains("Copy"));
}

#[laravel::test]
async fn heroes_without_images_or_working_buttons_render_cleanly(app: Application) {
    let html = render(
        &app,
        vec![
            input(
                "hero",
                json!({
                    "heading": { "en": "Imageless hero" },
                    "anchor": "contact",
                    "ctaPrimary": { "enabled": false, "text": { "en": "Hidden cta" }, "link": { "type": "anchor", "value": "x" } },
                    "ctaSecondary": { "enabled": true, "text": { "en": "Linkless cta" }, "link": { "type": "url", "value": "" } },
                }),
            ),
            input("text-image", json!({ "body": { "en": "<p>Just words</p>" } })),
        ],
    )
    .await;

    let wrapper = chunks(&html, "hero")[0].split_once('>').unwrap().0.to_owned();
    assert!(wrapper.contains(r#"id="contact""#), "{wrapper}");
    assert!(html.contains("Imageless hero"));
    assert!(html.contains("Just words"));
    let blocks = format!("{}{}", chunks(&html, "hero")[0], chunks(&html, "text-image")[0]);
    assert!(!blocks.contains("<img"));
    assert!(!blocks.contains("background-image:url("));
    assert!(!html.contains("Hidden cta"));
    assert!(!html.contains("Linkless cta"));
}

#[laravel::test]
async fn a_boxed_hero_shows_its_image_inline(app: Application) {
    let html = render(
        &app,
        vec![input(
            "hero",
            json!({
                "heading": { "en": "Boxed hero" },
                "width": "container",
                "height": "auto",
                "background": { "type": "image", "image": { "source": "uploads/box.jpg", "crop": [], "metadata": { "alt": "Boxed art" } } },
            }),
        )],
    )
    .await;

    let hero = &chunks(&html, "hero")[0];
    assert!(hero.contains("<img"));
    assert!(hero.contains(r#"alt="Boxed art""#));
    assert!(hero.contains("max-w-(--wire-container) my-12"));
}

#[laravel::test]
async fn heroes_and_photos_serve_separate_phone_crops(app: Application) {
    let html = render(
        &app,
        vec![
            input(
                "hero",
                json!({
                    "heading": { "en": "Responsive hero" },
                    "height": "screen",
                    "background": { "type": "image", "image": {
                        "source": "uploads/hero.jpg",
                        "crop": {
                            "desktop": { "crop_w": 1920, "crop_h": 1080, "crop_x": 0, "crop_y": 0 },
                            "mobile": { "crop_w": 1080, "crop_h": 1350, "crop_x": 5, "crop_y": 10 },
                        },
                    } },
                }),
            ),
            input(
                "photo",
                json!({ "image": { "source": "media/p.jpg", "crop": {
                    "desktop": { "crop_w": 1600, "crop_h": 900, "crop_x": 0, "crop_y": 0 },
                    "mobile": { "crop_w": 800, "crop_h": 1000, "crop_x": 10, "crop_y": 20 },
                } } }),
            ),
        ],
    )
    .await;

    for (block, desktop, mobile) in [
        ("hero", "crop=1920-1080-0-0", "crop=1080-1350-5-10"),
        ("photo", "crop=1600-900-0-0", "crop=800-1000-10-20"),
    ] {
        let chunk = &chunks(&html, block)[0];
        assert!(chunk.contains("<picture"), "{block}");
        assert!(chunk.contains(r#"media="(max-width: 767px)""#), "{block}");
        assert!(chunk.contains(desktop), "{block}");
        assert!(chunk.contains(mobile), "{block}");
    }
}

async fn assert_only_the_first_image_loads_right_away(app: &Application, block: &str) {
    let image = |name: &str| json!({ "image": { "source": format!("media/{name}.jpg"), "crop": [] } });
    let html = render(app, vec![input(block, image("first")), input(block, image("second"))]).await;
    let blocks = chunks(&html, block);

    assert!(blocks[0].contains("media/first.jpg"));
    assert!(blocks[0].contains(r#"fetchpriority="high""#));
    assert!(!blocks[0].contains(r#"loading="lazy""#));
    assert!(blocks[1].contains("media/second.jpg"));
    assert!(!blocks[1].contains("fetchpriority"));
    assert!(blocks[1].contains(r#"loading="lazy""#));
}

#[laravel::test]
async fn a_photo_loads_right_away_only_in_the_first_block(app: Application) {
    assert_only_the_first_image_loads_right_away(&app, "photo").await;
}

#[laravel::test]
async fn a_text_image_loads_right_away_only_in_the_first_block(app: Application) {
    assert_only_the_first_image_loads_right_away(&app, "text-image").await;
}

async fn sized_media(source: &str, width: u32, height: u32) {
    let source = source.to_owned();
    Media::factory()
        .state(move |media, _| media.source(source.clone()).width(width).height(height))
        .create()
        .await
        .unwrap();
}

#[laravel::test]
async fn images_state_their_size_so_the_page_does_not_move(app: Application) {
    sized_media("media/wide.jpg", 2400, 1500).await;
    let image = json!({ "source": "media/wide.jpg", "crop": [] });
    let html = render(
        &app,
        vec![
            input("text-image", json!({ "image": image })),
            input("photo", json!({ "image": image })),
            input("sponsors", json!({ "items": [{ "id": "a", "logo": image }] })),
            input("feature-cards", json!({ "items": [{ "id": "a", "image": image }] })),
        ],
    )
    .await;

    assert!(chunks(&html, "text-image")[0].contains(r#"width="1200" height="750""#));
    assert!(chunks(&html, "photo")[0].contains(r#"width="1600" height="1000""#));
    assert!(chunks(&html, "sponsors")[0].contains(r#"width="400" height="250""#));
    assert!(chunks(&html, "feature-cards")[0].contains(r#"width="800" height="500""#));
}

#[laravel::test]
async fn a_cropped_image_states_the_size_of_its_crop(app: Application) {
    sized_media("media/wide.jpg", 2400, 1500).await;
    let crop = |width: i64, height: i64| json!({ "crop_x": 0, "crop_y": 0, "crop_w": width, "crop_h": height });
    let html = render(
        &app,
        vec![
            input(
                "text-image",
                json!({ "image": { "source": "media/wide.jpg", "crop": { "default": crop(600, 900) } } }),
            ),
            input(
                "photo",
                json!({ "image": {
                    "source": "media/wide.jpg",
                    "crop": { "desktop": crop(2000, 500), "mobile": crop(1200, 1500) },
                } }),
            ),
        ],
    )
    .await;

    assert!(chunks(&html, "text-image")[0].contains(r#"width="600" height="900""#));
    let photo = &chunks(&html, "photo")[0];
    assert!(photo.contains(r#"sizes="100vw" width="1080" height="1350""#));
    assert!(photo.contains(r#"width="1600" height="400""#));
}

#[laravel::test]
async fn an_image_without_a_stored_size_states_none(app: Application) {
    let html = render(
        &app,
        vec![input(
            "text-image",
            json!({ "image": { "source": "media/unknown.jpg", "crop": [] } }),
        )],
    )
    .await;

    let block = &chunks(&html, "text-image")[0];
    assert!(block.contains("media/unknown.jpg"));
    assert!(!block.contains(" height=\""));
}

#[laravel::test]
async fn buttons_to_pages_visitors_cannot_open_are_left_out(app: Application) {
    let live = page("Live page").await;
    let mut hidden = page("Hidden page").await;
    update!(hidden {
        status: ContentStatus::Draft
    })
    .await
    .unwrap();
    let button = |text: &str, id: i64| {
        json!({
            "id": text, "text": { "en": text }, "variant": "primary",
            "link": { "type": "page", "value": id.to_string(), "newTab": false },
        })
    };

    let html = render(
        &app,
        vec![input(
            "buttons",
            json!({ "items": [button("Open live", live.id), button("Open hidden", hidden.id)] }),
        )],
    )
    .await;

    assert!(html.contains(r#"href="/live-page""#));
    assert!(html.contains("Open live"));
    assert!(!html.contains("/hidden-page"));
    assert!(!html.contains("Open hidden"));
}

#[laravel::test]
async fn a_photo_links_out_in_a_new_tab_at_full_width(app: Application) {
    let html = render(
        &app,
        vec![input(
            "photo",
            json!({
                "image": { "source": "media/banner.jpg", "crop": [] },
                "width": "full",
                "imageLink": { "link": { "type": "url", "value": "https://example.test", "newTab": true } },
            }),
        )],
    )
    .await;

    let photo = &chunks(&html, "photo")[0];
    assert!(photo.contains("media/banner.jpg"));
    assert!(photo.contains(r#"href="https://example.test""#));
    assert!(photo.contains(r#"target="_blank""#));
}

#[laravel::test]
async fn the_location_block_embeds_a_keyless_map_with_contact_details(app: Application) {
    let html = render(
        &app,
        vec![input(
            "location",
            json!({
                "heading": { "en": "<p>Find us</p>" },
                "map": "123 Main St, Springfield",
                "name": { "en": "Acme HQ" },
                "address": { "en": "123 Main St\nSpringfield" },
                "hours": { "en": "<ul><li><strong>Mon</strong> 9–5</li></ul>" },
                "phone": "+1 555 123 4567",
                "email": "hello@example.com",
            }),
        )],
    )
    .await;

    assert!(html.contains("Find us"));
    assert!(html.contains("Acme HQ"));
    assert!(html.contains("q=123+Main+St%2C+Springfield"));
    assert!(html.contains("output=embed"));
    assert!(html.contains(r#"href="tel:+15551234567""#));
    assert!(html.contains(r#"href="mailto:hello@example.com""#));
    assert!(html.contains("<ul><li><strong>Mon</strong> 9–5</li></ul>"));
}

#[laravel::test]
async fn a_gallery_without_a_lightbox_plays_video_inline(app: Application) {
    let html = render(
        &app,
        vec![input(
            "gallery",
            json!({ "lightbox": false, "media": [
                { "id": 1, "source": "media/clip.mp4", "mime_type": "video/mp4", "thumbnail": "media/clip-thumb.jpg" },
            ] }),
        )],
    )
    .await;

    let gallery = &chunks(&html, "gallery")[0];
    assert!(gallery.contains("<video"));
    assert!(gallery.contains(r#"src="/storage/media/clip.mp4""#));
    assert!(!gallery.contains("data-gallery-open"));
    assert!(!html.contains("bg-black/90"));
}

#[laravel::test]
async fn a_sponsor_logo_links_out_in_a_new_tab_with_its_name(app: Application) {
    let html = render(
        &app,
        vec![input(
            "sponsors",
            json!({ "showNames": true, "items": [
                { "id": "a", "logo": { "source": "media/logo-a.png", "crop": [] }, "name": { "en": "Acme Corp" }, "link": "https://acme.test" },
            ] }),
        )],
    )
    .await;

    let sponsors = &chunks(&html, "sponsors")[0];
    assert!(sponsors.contains(r#"href="https://acme.test""#));
    assert!(sponsors.contains(r#"target="_blank""#));
    assert!(sponsors.contains("<figcaption"));
    assert!(sponsors.contains("Acme Corp"));
}

fn feature_card(link_cards: bool, cta_enabled: bool) -> BlockInput {
    input(
        "feature-cards",
        json!({ "linkCards": link_cards, "items": [{
            "id": "a",
            "title": { "en": "Prairie Schooler" },
            "body": { "en": "<p>See the <a href=\"https://example.com/chart\">chart</a>.</p>" },
            "cta": {
                "enabled": cta_enabled,
                "text": { "en": "See patterns" },
                "link": { "type": "url", "value": "https://example.com/prairie-schooler", "newTab": false },
            },
        }] }),
    )
}

#[laravel::test]
async fn feature_cards_become_one_link_only_when_asked_and_they_have_a_button(app: Application) {
    let html = render(
        &app,
        vec![
            feature_card(true, true),
            feature_card(true, false),
            feature_card(false, true),
            input(
                "feature-cards",
                json!({ "items": [{
                    "id": "b",
                    "title": { "en": "Learn" },
                    "body": { "en": "<p>More</p>" },
                    "cta": { "enabled": true, "text": { "en": "Read more" }, "link": { "type": "url", "value": "https://example.test", "newTab": true } },
                }] }),
            ),
        ],
    )
    .await;
    let cards = chunks(&html, "feature-cards");
    let stretched = |chunk: &str| {
        (
            chunk.contains("after:absolute after:inset-0"),
            chunk.contains("group relative transition hover:shadow-md"),
        )
    };

    assert_eq!(stretched(&cards[0]), (true, true));
    assert!(cards[0].contains("pointer-events-none relative z-10 [&_a]:pointer-events-auto"));
    assert_eq!(stretched(&cards[1]), (false, false));
    assert_eq!(stretched(&cards[2]), (false, false));
    assert!(cards[3].contains("Read more"));
    assert!(cards[3].contains(r#"href="https://example.test""#));
    assert!(cards[3].contains(r#"target="_blank""#));
}

#[laravel::test]
async fn blocks_keep_the_hooks_custom_css_targets(app: Application) {
    let html = render(
        &app,
        vec![
            input(
                "rich-text",
                json!({ "anchor": "intro", "heading": { "en": "<p>Hi</p>" }, "body": { "en": "<p>Copy</p>" } }),
            ),
            input(
                "feature-cards",
                json!({ "items": [{ "id": "a", "title": { "en": "Fast" } }] }),
            ),
            input(
                "testimonials",
                json!({ "items": [{ "quote": { "en": "<p>Great</p>" }, "author": { "en": "Ana" } }] }),
            ),
            input(
                "stats",
                json!({ "layout": "cards", "items": [{ "value": { "en": "10" }, "label": { "en": "Years" } }] }),
            ),
        ],
    )
    .await;

    let rich_text = chunks(&html, "rich-text").remove(0);
    assert!(rich_text.contains(r#"id="intro""#));
    assert!(rich_text.contains("text-(length:--wire-heading-size) tracking-tight"));
    assert!(rich_text.contains(r#"<div class="wire-prose "#));
    for hook in [
        "wire-card wire-card--feature",
        "wire-card wire-card--testimonial",
        "wire-card wire-card--stat",
    ] {
        assert!(html.contains(hook), "{hook}");
    }
}
