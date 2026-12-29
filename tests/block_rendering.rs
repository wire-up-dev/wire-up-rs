use std::collections::BTreeMap;

use app::blocks::markdown::BlockMarkdown;
use app::blocks::schema::BlockSchema;
use app::blocks::template::{parse_video_url, register};
use app::blocks::{
    BlockOwner, BlockRow, BlockType, BlockView, SiteRequest, block_breaks_to_spaces, heading, page_content_from,
    scalar_string,
};
use app::models::{ContentStatus, HasSlugs, HasTranslations, Page, Record, RecordType};
use app::services::settings;
use laravel::testing::prelude::*;
use laravel::view::minijinja::Environment;
use serde_json::{Value, json};

fn block(content: Value) -> Value {
    json!({
        "block": {
            "content": content,
            "locale": "en",
            "fallback_locale": "en",
            "links": { "5": "/about" },
            "alts": {},
            "private_sources": [],
            "maps_key": "maps-key",
        }
    })
}

fn render(template: &str, content: Value) -> String {
    let mut environment = Environment::new();
    register(&mut environment);

    environment.render_str(template, block(content)).unwrap()
}

fn view(block_type: &str, content: Value) -> BlockView {
    BlockView {
        r#type: block_type.to_owned(),
        content,
        locale: "en".to_owned(),
        fallback_locale: "en".to_owned(),
        created_at: "2026-12-01T10:00:00+00:00".to_owned(),
        ..BlockView::default()
    }
}

fn texts(entries: &[(&str, &str)]) -> BTreeMap<String, BTreeMap<String, String>> {
    entries
        .iter()
        .map(|(attribute, body)| {
            (
                (*attribute).to_owned(),
                BTreeMap::from([("en".to_owned(), (*body).to_owned())]),
            )
        })
        .collect()
}

async fn markdown(view: &BlockView) -> String {
    BlockMarkdown {
        origin: "https://site.test",
        current: None,
    }
    .render(view)
    .await
    .unwrap()
}

fn schema(view: &BlockView) -> Vec<Value> {
    BlockSchema {
        page_name: "Home",
        org_id: "https://site.test/#organization",
        fallback_image: Some("https://site.test/og.png"),
        origin: "https://site.test",
        currency: "USD",
    }
    .nodes(view)
}

#[laravel::test]
async fn template_numbers_follow_php_casting(_: Application) {
    let content = json!({
        "float": 2.5,
        "huge": 1e20,
        "fraction": 2.7,
        "priced": "-12.5px",
        "plus": "+7",
        "list": [1],
        "hex": "x10",
        "blank": "  ",
        "crop": { "crop": { "default": { "crop_w": null, "crop_h": 300 } }, "source": "media/a.jpg" },
    });

    assert_eq!(render("{{ plain(block, 'float') }}", content.clone()), "2.5");
    assert_eq!(
        render("{{ plain(block, 'huge') }}", content.clone()),
        "100000000000000000000"
    );
    assert_eq!(
        render(
            "{{ number(field(block, 'fraction')) }} {{ number(field(block, 'priced')) }} {{ number(field(block, 'plus')) }} {{ number(field(block, 'list')) }} {{ number(field(block, 'missing'), 4) }}",
            content.clone()
        ),
        "2 -12 7 1 4"
    );
    assert_eq!(
        render(
            "{{ whole_number(field(block, 'hex'), 0, 100) is none }} {{ whole_number(field(block, 'blank'), 0, 100) is none }}",
            content.clone()
        ),
        "True True"
    );
    assert_eq!(
        render("{{ image_url(block, 'crop', w=400) }}", content),
        app::services::image_service::url("w=400,q=80,fm=webp", "media/a.jpg")
    );
    assert_eq!(
        render("{{ 1234567 | number_format }} {{ -1234.6 | number_format }}", json!({})),
        "1,234,567 -1,235"
    );
}

#[laravel::test]
async fn template_images_files_and_links_handle_missing_pieces(_: Application) {
    let content = json!({
        "image": { "source": "media/a.jpg" },
        "clip": { "source": "media/clip.mp4", "mime_type": "video/mp4", "thumbnail": "" },
        "empty": { "source": "" },
        "untyped": { "link": { "value": "https://example.com/plain" } },
        "pageLink": { "link": { "type": "page", "value": 5 } },
        "lostPage": { "link": { "type": "page", "value": 9 } },
    });
    let url = |options: &str| app::services::image_service::url(options, "media/a.jpg");

    assert_eq!(
        render("{{ image_srcset(block, 'image', [400, 800]) }}", content.clone()),
        format!("{} 400w, {} 800w", url("w=400,q=80,fm=webp"), url("w=800,q=80,fm=webp"))
    );
    assert_eq!(
        render("{{ image_srcset(block, 'image', [0], h=300) }}", content.clone()),
        format!("{} 0w", url("w=0,q=80,fm=webp,h=0"))
    );
    assert_eq!(
        render(
            "{{ poster_url(block, 'clip') is none }} {{ file_url(block, 'empty') is none }}",
            content.clone()
        ),
        "True True"
    );
    assert_eq!(
        render(
            "{{ cta_url(block, 'untyped') }} {{ cta_url(block, 'pageLink') }} {{ cta_url(block, 'lostPage') is none }}",
            content
        ),
        "https://example.com/plain /about True"
    );
}

#[test]
fn template_video_players_size_themselves_and_pass_vimeo_options() {
    let portrait = json!({
        "source": "upload",
        "aspect": "auto",
        "video": { "source": "media/tall.mp4", "width": 1080, "height": 1920 },
    });
    let dimensionless = json!({ "source": "upload", "aspect": "auto", "video": { "source": "media/clip.mp4" } });
    let template =
        "{{ video_player(block).src }}|{{ video_player(block).aspect_class }}|{{ video_player(block).aspect_style }}";

    assert_eq!(
        render(template, portrait),
        "/storage/media/tall.mp4|mx-auto w-full max-w-sm|aspect-ratio: 1080 / 1920"
    );
    assert_eq!(
        render(template, dimensionless),
        "/storage/media/clip.mp4|aspect-video|None"
    );
    assert_eq!(
        render(
            template,
            json!({
                "source": "url",
                "url": "https://vimeo.com/123",
                "aspect": "4:3",
                "autoplay": true,
                "loop": true,
                "controls": false,
            })
        ),
        "https://player.vimeo.com/video/123?dnt=1&autoplay=1&muted=1&loop=1&controls=0|aspect-[4/3]|None"
    );
}

#[test]
fn template_maps_link_urls_and_encode_place_names() {
    let template = "{{ location_map(block).src }}|{{ location_map(block).directions_url }}";

    assert_eq!(
        render(
            template,
            json!({ "map": "https://maps.example.com/embed?pb=1", "address": { "en": "<p>1 Main St</p>" } })
        ),
        "https://maps.example.com/embed?pb=1|https://www.google.com/maps/search/?api=1&query=1+Main+St"
    );
    assert_eq!(
        render(template, json!({ "map": "Café & Co" })),
        "https://www.google.com/maps/embed/v1/place?key=maps-key&q=Caf%C3%A9+%26+Co|https://www.google.com/maps/search/?api=1&query=Caf%C3%A9+%26+Co"
    );
}

#[test]
fn video_urls_that_are_too_short_or_not_videos_are_rejected() {
    assert_eq!(parse_video_url("https://www.youtube.com/watch?v=short"), None);
    assert_eq!(parse_video_url("https://youtu.be/short"), None);
    assert_eq!(parse_video_url("https://vimeo.com/about"), None);
    assert_eq!(
        parse_video_url("https://vimeo.com/groups/staff/videos/76979871"),
        Some(("vimeo", "76979871".to_owned()))
    );
}

#[test]
fn headings_keep_void_elements_comments_and_nested_tags_intact() {
    assert_eq!(heading::html("<br>Title", "h2"), "<h2><br>Title</h2>");
    assert_eq!(heading::html("Title<br/>More", "h3"), "<h3>Title<br/>More</h3>");
    assert_eq!(
        heading::html("<p>Title</p><!-- end -->", "h2"),
        "<h2>Title</h2><!-- end -->"
    );
    assert_eq!(heading::html("<3 love", "h2"), "<h2><3 love</h2>");
    assert_eq!(heading::html("<p>a <3 b</p>", "h2"), "<h2>a <3 b</h2>");
    assert_eq!(heading::html("x <3 <em>y</em>", "h2"), "<h2>x <3 <em>y</em></h2>");
    assert_eq!(
        heading::html("<div><div>Inner</div></div>", "h2"),
        "<h2><div>Inner</div></h2>"
    );
    assert_eq!(heading::html("<p>a <!-- c --> b</p>", "h2"), "<h2>a <!-- c --> b</h2>");
    assert_eq!(heading::html("<p>unclosed", "h2"), "<h2>unclosed</h2>");
}

#[test]
fn editor_titles_and_breaks_cope_with_odd_values() {
    assert_eq!(
        BlockType::Hero.editor_title(&json!({ "heading": { "en": 2026 } }), "en"),
        "2026"
    );
    assert_eq!(
        BlockType::Hero.editor_title(&json!({ "heading": { "en": true } }), "en"),
        "1"
    );
    assert_eq!(
        BlockType::Hero.editor_title(&json!({ "heading": { "en": null } }), "en"),
        BlockType::Hero.label()
    );
    assert_eq!(block_breaks_to_spaces("Hi <b"), "Hi <b");
    assert_eq!(scalar_string(&json!(5)), "5");
    assert_eq!(scalar_string(&json!(true)), "1");
    assert_eq!(scalar_string(&json!(null)), "");
}

#[laravel::test]
async fn markdown_covers_the_optional_parts_of_each_block(_: Application) {
    assert_eq!(markdown(&view("mystery", json!({}))).await, "");
    assert_eq!(
        markdown(&view("code", json!({ "code": "int x;\n", "language": "C++" }))).await,
        "```\nint x;\n```"
    );
    let stats = markdown(&view(
        "stats",
        json!({ "items": [{ "value": { "en": "" }, "label": { "en": "Clients" } }, { "value": {}, "label": {} }] }),
    ))
    .await;
    assert_eq!(stats, "- Clients");
    assert_eq!(
        markdown(&view("pricing", json!({ "items": [{ "name": { "en": "Free" } }] }))).await,
        "### Free"
    );
    assert_eq!(
        markdown(&view(
            "hero",
            json!({ "heading": { "en": "Hi" }, "ctaPrimary": { "enabled": true, "text": { "en": "" }, "link": { "type": "url", "value": "/go" } } })
        ))
        .await,
        "## Hi"
    );
    assert_eq!(
        markdown(&view("location", json!({ "email": "hello@example.com" }))).await,
        "**Email:** hello@example.com"
    );
    assert_eq!(
        markdown(&view(
            "video",
            json!({ "source": "upload", "video": { "source": "media/clip.mp4" } })
        ))
        .await,
        "[Watch video](https://site.test/storage/media/clip.mp4)"
    );
    assert_eq!(
        markdown(&view(
            "video",
            json!({ "source": "url", "url": "https://youtu.be/dQw4w9WgXcQ" })
        ))
        .await,
        "[Watch video](https://www.youtube.com/watch?v=dQw4w9WgXcQ)"
    );
    assert_eq!(
        markdown(&view(
            "testimonials",
            json!({ "items": [{ "quote": { "en": "Great" } }] })
        ))
        .await,
        "> Great"
    );
    assert_eq!(
        markdown(&view(
            "downloads",
            json!({ "files": [{ "source": "media/guide.pdf", "filename": "guide.pdf" }, { "source": "media/notes.txt" }] })
        ))
        .await,
        "- [guide.pdf](https://site.test/storage/media/guide.pdf)\n- [Download](https://site.test/storage/media/notes.txt)"
    );
    assert_eq!(
        markdown(&view(
            "team",
            json!({ "items": [{ "name": { "en": "Ada" }, "socials": { "email": "ada@example.com", "linkedin": "https://linkedin.com/in/ada" } }] })
        ))
        .await,
        "### Ada\n\nada@example.com · [LinkedIn](https://linkedin.com/in/ada)"
    );
}

#[laravel::test]
async fn markdown_collections_skip_unlinked_records_and_link_only_detail_pages(_: Application) {
    let notes = RecordType::factory()
        .state(|record_type, _| record_type.slug_prefix("notes").has_detail_page(false))
        .create()
        .await
        .unwrap();
    let mut records = Vec::new();
    for (title, overview, description) in [
        ("First", "<p>The overview</p>", ""),
        ("Second", "", "A description"),
        ("Hidden", "", ""),
    ] {
        let record = Record::factory()
            .for_(Record::record_type, &notes)
            .state(move |record, _| {
                record
                    .status(ContentStatus::Published)
                    .published_at(laravel::now())
                    .data(Some(json!({ "overview": { "en": overview } })))
            })
            .create()
            .await
            .unwrap();
        record
            .store_translations(&texts(&[("title", title), ("description", description)]))
            .await
            .unwrap();
        if title != "Hidden" {
            record.set_slugs().await.unwrap();
        }
        records.push(record);
    }

    let output = markdown(&view(
        "collection",
        json!({ "recordTypeId": notes.id, "source": "manual", "recordIds": records.iter().map(|record| record.id).collect::<Vec<_>>() }),
    ))
    .await;

    assert_eq!(output, "- First: The overview\n- Second: A description");
}

#[laravel::test]
async fn schema_nodes_include_maps_photos_prices_and_videos(_: Application) {
    let location = schema(&view(
        "location",
        json!({ "phone": "555 0100", "map": "https://maps.example.com/embed" }),
    ));
    assert_eq!(location[0]["hasMap"], "https://maps.example.com/embed");
    assert_eq!(location[0]["name"], "Home");

    let team = schema(&view(
        "team",
        json!({ "items": [{ "name": { "en": "Ada" }, "photo": { "source": "media/ada.jpg" }, "socials": { "website": "https://ada.dev" } }] }),
    ));
    assert_eq!(
        team[0]["image"],
        format!(
            "https://site.test{}",
            app::services::image_service::url("w=400,q=80,fm=webp,h=400", "media/ada.jpg")
        )
    );
    assert_eq!(team[0]["sameAs"], json!(["https://ada.dev"]));

    let pricing = schema(&view(
        "pricing",
        json!({ "items": [{ "name": { "en": "Pro" }, "price": { "en": "$1,200.50 a year" } }] }),
    ));
    assert_eq!(pricing[0]["price"], "1200.50");
    assert_eq!(pricing[0]["priceCurrency"], "USD");

    let native = schema(&view(
        "video",
        json!({ "source": "url", "url": "https://cdn.example.com/clip.mp4" }),
    ));
    assert_eq!(native[0]["contentUrl"], "https://cdn.example.com/clip.mp4");
    assert_eq!(native[0]["thumbnailUrl"], "https://site.test/og.png");

    let vimeo = schema(&view(
        "video",
        json!({ "source": "url", "url": "https://vimeo.com/123" }),
    ));
    assert_eq!(vimeo[0]["embedUrl"], "https://player.vimeo.com/video/123");

    let gallery = schema(&view(
        "gallery",
        json!({ "media": [{ "source": "" }, { "source": "media/a.jpg" }] }),
    ));
    assert_eq!(gallery.len(), 1);
}

#[laravel::test]
async fn breadcrumbs_are_empty_on_the_sample_page(_: Application) {
    let breadcrumb = BlockRow {
        id: 1,
        r#type: "breadcrumb".to_owned(),
        content: None,
        created_at: laravel::now().timestamp(),
    };

    let content = page_content_from(BlockOwner::Sample, vec![breadcrumb], &SiteRequest::default())
        .await
        .unwrap();

    assert_eq!(content.blocks[0].data, json!({ "trail": [] }));
}

#[laravel::test]
async fn page_content_resolves_page_and_sign_in_links_and_small_spacing(_: Application) {
    settings::update([("block_spacing".to_owned(), json!("small"))])
        .await
        .unwrap();
    let about = Page::factory().published().create().await.unwrap();
    about.store_translations(&texts(&[("title", "About")])).await.unwrap();
    about.set_slugs().await.unwrap();
    let home = Page::factory().published().create().await.unwrap();
    let row = |id: i64, block_type: &str, content: Option<Value>| BlockRow {
        id,
        r#type: block_type.to_owned(),
        content,
        created_at: laravel::now().timestamp(),
    };

    let content = page_content_from(
        BlockOwner::Page(&home),
        vec![
            row(
                1,
                "buttons",
                Some(json!({
                    "anchor": " actions ",
                    "items": [
                        { "link": { "type": "page", "value": about.id } },
                        { "link": { "type": "page", "value": "auth:login" } },
                        { "link": { "type": "page", "value": "auth:unknown" } },
                        { "link": { "type": "page", "value": " " } },
                    ],
                })),
            ),
            row(2, "rich-text", Some(json!(["not", "an", "object"]))),
        ],
        &SiteRequest::default(),
    )
    .await
    .unwrap();

    assert_eq!(content.class, "flex w-full flex-col gap-12 mb-24");
    let first = &content.blocks[0];
    assert_eq!(first.anchor, "actions");
    assert!(first.wrapper_class.contains("scroll-mt-24"));
    assert_eq!(first.pad, "py-12");
    assert_eq!(
        first.links,
        BTreeMap::from([
            (about.id.to_string(), "/about".to_owned()),
            ("auth:login".to_owned(), "/login".to_owned()),
        ])
    );
    assert_eq!(content.blocks[1].content, json!({}));
}

#[test]
fn template_buttons_drop_links_that_would_run_a_script() {
    assert_eq!(
        render(
            "{{ cta_url(block, 'cta') is none }} {{ cta_url(block, 'other') }}",
            json!({
                "cta": { "link": { "type": "url", "value": "\u{a0}javascript:alert(1)" } },
                "other": { "link": { "type": "url", "value": "https://wire-up.dev" } },
            })
        ),
        "True https://wire-up.dev"
    );
}

#[laravel::test]
async fn team_blocks_describe_each_named_person(_: Application) {
    let team = schema(&view(
        "team",
        json!({ "items": [
            {
                "name": { "en": "Jane" },
                "role": { "en": "CEO" },
                "bio": { "en": "<p>Runs the place.</p>" },
                "photo": { "source": "media/jane.jpg" },
                "socials": { "email": "jane@acme.test", "linkedin": "https://linkedin.com/in/jane" },
            },
            { "role": { "en": "Nameless" } },
            "not-an-array",
        ] }),
    ));

    assert_eq!(team.len(), 1);
    assert_eq!(team[0]["@type"], "Person");
    assert_eq!(team[0]["jobTitle"], "CEO");
    assert_eq!(team[0]["description"], "Runs the place.");
    assert_eq!(team[0]["email"], "jane@acme.test");
    assert_eq!(team[0]["sameAs"], json!(["https://linkedin.com/in/jane"]));
    assert_eq!(team[0]["worksFor"], json!({ "@id": "https://site.test/#organization" }));
}

#[laravel::test]
async fn audio_videos_and_galleries_describe_their_media(_: Application) {
    let unseen = BlockSchema {
        page_name: "Home",
        org_id: "https://site.test/#organization",
        fallback_image: None,
        origin: "https://site.test",
        currency: "USD",
    }
    .nodes(&view(
        "video",
        json!({ "source": "url", "url": "https://cdn.example.com/clip.mp4" }),
    ));
    assert!(unseen.is_empty());

    let audio = schema(&view(
        "audio",
        json!({ "audio": { "source": "media/song.mp3" }, "heading": { "en": "Listen" }, "intro": { "en": "<p>Our theme.</p>" } }),
    ));
    assert_eq!(audio.len(), 1);
    assert_eq!(audio[0]["@type"], "AudioObject");
    assert_eq!(audio[0]["name"], "Listen");
    assert_eq!(audio[0]["description"], "Our theme.");
    assert!(audio[0]["contentUrl"].as_str().unwrap().ends_with("song.mp3"));

    let gallery = schema(&view(
        "gallery",
        json!({ "media": [
            { "source": "media/a.jpg", "alt_text": "Beach", "metadata": { "caption": "Sunset" } },
            { "source": "media/clip.mp4", "mime_type": "video/mp4", "type": "video" },
            { "metadata": { "caption": "Nothing" } },
        ] }),
    ));
    assert_eq!(gallery.len(), 1);
    assert_eq!(gallery[0]["@type"], "ImageObject");
    assert!(gallery[0]["contentUrl"].as_str().unwrap().contains("a.jpg"));
    assert_eq!(gallery[0]["caption"], "Sunset");
}

#[laravel::test]
async fn a_button_to_sign_up_only_links_while_registration_is_open(_: Application) {
    let home = Page::factory().published().create().await.unwrap();
    let row = BlockRow {
        id: 1,
        r#type: "buttons".to_owned(),
        content: Some(json!({ "items": [{ "link": { "type": "page", "value": "auth:register" } }] })),
        created_at: laravel::now().timestamp(),
    };
    let links = async || {
        page_content_from(BlockOwner::Page(&home), vec![row.clone()], &SiteRequest::default())
            .await
            .unwrap()
            .blocks[0]
            .links
            .clone()
    };

    assert!(!links().await.contains_key("auth:register"));

    settings::update([("allow_registration".to_owned(), json!(true))])
        .await
        .unwrap();
    assert_eq!(
        links().await.get("auth:register").map(String::as_str),
        Some("/register")
    );
}
