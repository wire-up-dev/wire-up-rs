use std::collections::BTreeMap;

use app::blocks::BlockType;
use app::blocks::schema::parse_price;
use app::http::handlers::site::prefers_markdown;
use app::localization;
use app::models::behaviours::BlockInput;
use app::models::{ContentStatus, HasBlocks, HasSlugs, HasTranslations, Locale, Page, Record, RecordType};
use app::services::html_markdown::from_html;
use app::services::{settings, structured_data};
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

#[test]
fn html_converts_to_markdown_like_league_html_to_markdown() {
    let cases = [
        (
            "<p>Hello <strong>bold</strong> and <em>it</em> &amp; more</p>",
            "Hello **bold** and *it* &amp; more",
        ),
        (
            "<h2>Our story</h2><h3>Chapter one</h3><p>Text with <a href=\"https://example.com\">link</a>.</p>",
            "## Our story\n\n### Chapter one\n\nText with [link](https://example.com).",
        ),
        (
            "<ul><li>First</li><li>Second <b>b</b></li></ul><ol><li>One</li><li>Two</li></ol>",
            "- First\n- Second **b**\n\n1. One\n2. Two",
        ),
        (
            "<ul><li>Parent<ul><li>Child</li><li>Child 2</li></ul></li><li>Next</li></ul>",
            "- Parent\n    - Child\n    - Child 2\n- Next",
        ),
        (
            "<blockquote><p>Quoted line</p><p>Second</p></blockquote>",
            "> Quoted line\n> \n> Second",
        ),
        ("<p>Line one<br>Line two</p>", "Line one  \nLine two"),
        (
            "<p>Inline <code>code()</code> here</p><pre><code class=\"language-php\">echo 1;\necho 2;</code></pre>",
            "Inline `code()` here\n\n```php\necho 1;\necho 2;\n```",
        ),
        ("<hr><p>after</p>", "---\n\nafter"),
        (
            "<p><a href=\"https://example.com\">https://example.com</a> and <a href=\"mailto:a@b.co\">a@b.co</a></p>",
            "<https://example.com> and <a@b.co>",
        ),
        (
            "<p>Stars * and _under_ and [brackets] and # hash</p>",
            "Stars \\* and \\_under\\_ and \\[brackets\\] and # hash",
        ),
        (
            "<p># heading-like</p><p>- dash start</p><p>1. numbered</p><p>&gt; quote</p>",
            "\\# heading-like\n\n\\- dash start\n\n1\\. numbered\n\n&gt; quote",
        ),
        ("<p><img src=\"/img/x.jpg\" alt=\"Alt\"></p>", ""),
        ("<p>  spaced   <em> words </em>  </p>", "spaced  *words*"),
        ("<div>Div text * star</div>", "Div text * star"),
        (
            "<p>Tom &amp; Jerry &lt;3 &quot;q&quot; caf&eacute;</p>",
            "Tom &amp; Jerry &lt;3 \"q\" café",
        ),
        (
            "<p>Bring <script>alert(1)</script>friends</p><style>p{}</style>",
            "Bring friends",
        ),
        ("plain text only", "plain text only"),
        (
            "<p><u>under</u> <s>strike</s> <span>span</span></p>",
            "under strike span",
        ),
        ("<table><tr><td>a</td><td>b</td></tr></table>", "ab"),
        (
            "<h1>Big</h1><h4>Small</h4><h6>Tiny</h6>",
            "# Big\n\n#### Small\n\n###### Tiny",
        ),
        ("<p><strong>Bold <em>both</em></strong></p>", "**Bold *both***"),
        ("<ol start=\"3\"><li>Three</li></ol>", "3. Three"),
        (
            "<p><a href=\"/about\">About</a> <a>nohref</a></p>",
            "[About](/about) <a>nohref</a>",
        ),
        ("<p></p><p> </p><p>x</p>", "x"),
        ("<li>orphan</li>", "1. orphan"),
        ("<p>a|b</p>", "a\\|b"),
    ];

    for (html, markdown) in cases {
        assert_eq!(from_html(html), markdown, "{html}");
    }
}

fn texts(entries: &[(&str, &str, &str)]) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut texts: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (attribute, locale, body) in entries {
        texts
            .entry((*attribute).to_owned())
            .or_default()
            .insert((*locale).to_owned(), (*body).to_owned());
    }
    texts
}

async fn page_with(entries: &[(&str, &str, &str)], metadata: Value) -> Page {
    let page = Page::factory()
        .published()
        .state(move |page, _| page.metadata(Some(metadata.clone())))
        .create()
        .await
        .unwrap();
    page.store_translations(&texts(entries)).await.unwrap();
    page.set_slugs().await.unwrap();

    page
}

async fn page(title: &str) -> Page {
    page_with(&[("title", "en", title)], json!({})).await
}

fn input(block_type: &str, content: Value) -> BlockInput {
    BlockInput {
        id: None,
        r#type: block_type.to_owned(),
        content: content.as_object().cloned().unwrap_or_default(),
    }
}

async fn configure(values: Value) {
    settings::set(values.as_object().cloned().unwrap().into_iter().collect::<Vec<_>>())
        .await
        .unwrap();
}

async fn activate_french() {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
}

async fn record_type(key: &str, prefix: &str, fields: Value) -> RecordType {
    let (key, prefix) = (key.to_owned(), prefix.to_owned());

    RecordType::factory()
        .state(move |record_type, _| {
            record_type
                .key(key.clone())
                .slug_prefix(prefix.clone())
                .name(prefix.clone())
                .fields(Some(fields.clone()))
                .has_detail_page(true)
                .breadcrumbs(true)
        })
        .create()
        .await
        .unwrap()
}

async fn record(record_type: &RecordType, title: &str, data: Value, metadata: Value) -> Record {
    let record = Record::factory()
        .for_(Record::record_type, record_type)
        .state(move |record, _| {
            record
                .status(ContentStatus::Published)
                .published_at(laravel::now() - laravel::time::ToSpan::hours(1))
                .data(Some(data.clone()))
                .metadata(Some(metadata.clone()))
        })
        .create()
        .await
        .unwrap();
    record
        .store_translations(&texts(&[("title", "en", title)]))
        .await
        .unwrap();
    record.set_slugs().await.unwrap();

    record
}

fn json_ld(html: &str) -> Value {
    let start = html.find(r#"<script type="application/ld+json">"#).unwrap() + 35;
    let end = start + html[start..].find("</script>").unwrap();

    serde_json::from_str(&html[start..end]).unwrap()
}

fn graph_node<'a>(graph: &'a Value, kind: &str) -> Option<&'a Value> {
    graph["@graph"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["@type"] == kind)
}

#[test]
fn structured_data_accepts_json_ld_nodes_only() {
    let types = |json: &str| {
        structured_data::nodes(json)
            .unwrap()
            .into_iter()
            .map(|node| {
                assert!(!node.contains_key("@context"));
                node["@type"].clone()
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(
        types(r#"{"@context": "https://schema.org", "@type": "SoftwareApplication", "name": "Wire Up"}"#),
        [json!("SoftwareApplication")]
    );
    assert_eq!(
        types(
            r#"[{"@type": "SoftwareApplication"}, {"@context": "https://schema.org", "@type": "SoftwareSourceCode"}]"#
        ),
        [json!("SoftwareApplication"), json!("SoftwareSourceCode")]
    );
    assert_eq!(
        types(r#"{"@context": "https://schema.org", "@graph": [{"@type": "Course"}, {"@type": "Organization"}]}"#),
        [json!("Course"), json!("Organization")]
    );
    assert_eq!(
        types(r#"{"@type": ["SoftwareApplication", "WebApplication"]}"#),
        [json!(["SoftwareApplication", "WebApplication"])]
    );
    assert_eq!(structured_data::nodes("  \n "), Some(Vec::new()));

    for refused in [
        r#"{"@type": "Thing",}"#,
        r#""SoftwareApplication""#,
        "{}",
        r#"{"@graph": []}"#,
        r#"{"name": "Wire Up"}"#,
        r#"{"@type": ""}"#,
        r#"{"@type": ["SoftwareApplication", ""]}"#,
        r#"[{"@type": "Thing"}, 3]"#,
        r#"[["@type"]]"#,
    ] {
        assert_eq!(structured_data::nodes(refused), None, "{refused}");
    }
}

#[test]
fn prices_and_accept_headers_parse_like_php() {
    assert_eq!(parse_price("$1,299.50 / month"), Some(("1299.50".to_owned(), "USD")));
    assert_eq!(parse_price("From €12"), Some(("12".to_owned(), "EUR")));
    assert_eq!(parse_price("£1,00"), Some(("1".to_owned(), "GBP")));
    assert_eq!(parse_price("Free"), None);
    assert_eq!(parse_price("$"), None);

    assert!(prefers_markdown(Some("text/markdown")));
    assert!(prefers_markdown(Some("text/html;q=0.5, text/markdown")));
    assert!(!prefers_markdown(Some("text/html, text/markdown")));
    assert!(!prefers_markdown(Some("*/*")));
    assert!(!prefers_markdown(Some("text/*")));
    assert!(!prefers_markdown(None));
}

#[laravel::test]
async fn pages_carry_seo_meta_tags_and_a_json_ld_graph(app: Application) {
    configure(json!({
        "title": { "en": "Acme" },
        "description": { "en": "We make things." },
        "social": { "x": "https://x.com/acme" },
    }))
    .await;
    page("Home").await;
    let about = page_with(
        &[("title", "en", "About"), ("description", "en", "Who we are.")],
        json!({ "layout": { "structuredData": r#"{"@context": "https://schema.org", "@type": "Course", "name": "</script>"}"# } }),
    )
    .await;
    about
        .update_blocks(&[
            input("location", json!({ "address": { "en": "<p>1 Main Street</p>" }, "phone": "+1 555 0100" })),
            input("pricing", json!({ "items": [{ "name": { "en": "Pro" }, "price": { "en": "$1,200" } }] })),
            input("video", json!({ "source": "url", "url": "https://youtu.be/dQw4w9WgXcQ", "heading": { "en": "Watch" }, "poster": { "source": "media/poster.jpg" } })),
            input("team", json!({ "items": [{ "name": { "en": "Ana" }, "role": { "en": "Chair" }, "socials": { "website": "https://ana.dev" } }] })),
        ])
        .await
        .unwrap();
    let quiet = page("Quiet").await;
    quiet
        .update_blocks(&[input(
            "rich-text",
            json!({ "body": { "en": "<p>Quiet words here.</p>" } }),
        )])
        .await
        .unwrap();
    page("Empty").await;

    let response = app.get("/about").await;
    response.assert_ok().assert_header("vary", "Accept");
    let html = response.text();

    assert!(html.contains(r#"<meta name="robots" content="index, follow, max-image-preview:large">"#));
    assert!(html.contains(r#"<link rel="canonical" href="http://localhost/about">"#));
    assert!(html.contains(r#"<meta name="description" content="Who we are.">"#));
    assert!(html.contains(r#"<meta property="og:site_name" content="Acme">"#));
    assert!(html.contains(r#"<meta property="og:title" content="About">"#));
    assert!(html.contains(r#"<meta property="og:locale" content="en">"#));
    assert!(html.contains(r#"<meta name="twitter:card" content="summary">"#));
    assert!(html.contains(r#"<meta name="theme-color""#));
    assert!(!html.contains("hreflang"));
    assert!(!html.contains(r#""name":"</script>"#));

    let graph = json_ld(&html);
    assert_eq!(graph["@context"], "https://schema.org");
    assert_eq!(
        graph_node(&graph, "Organization").unwrap()["sameAs"],
        json!(["https://x.com/acme"])
    );
    assert_eq!(
        graph_node(&graph, "WebSite").unwrap()["publisher"]["@id"],
        "http://localhost#organization"
    );
    let webpage = graph_node(&graph, "WebPage").unwrap();
    assert_eq!(webpage["@id"], "http://localhost/about#webpage");
    assert_eq!(webpage["description"], "Who we are.");
    assert_eq!(
        graph_node(&graph, "BreadcrumbList").unwrap()["itemListElement"],
        json!([
            { "@type": "ListItem", "position": 1, "name": "Home", "item": "http://localhost/" },
            { "@type": "ListItem", "position": 2, "name": "About", "item": "http://localhost/about" },
        ])
    );
    let business = graph_node(&graph, "LocalBusiness").unwrap();
    assert_eq!(business["name"], "About");
    assert_eq!(business["address"], "1 Main Street");
    assert_eq!(graph_node(&graph, "Offer").unwrap()["price"], "1200");
    let video = graph_node(&graph, "VideoObject").unwrap();
    assert_eq!(video["embedUrl"], "https://www.youtube.com/embed/dQw4w9WgXcQ");
    assert!(
        video["thumbnailUrl"]
            .as_str()
            .unwrap()
            .starts_with("http://localhost/img/w=1280")
    );
    assert_eq!(
        graph_node(&graph, "Person").unwrap()["sameAs"],
        json!(["https://ana.dev"])
    );
    assert_eq!(graph_node(&graph, "Course").unwrap()["name"], "</script>");

    let quiet_html = app.get("/quiet").await.text();
    assert!(quiet_html.contains(r#"<meta name="description" content="Quiet words here.">"#));
    let empty_html = app.get("/empty").await.text();
    assert!(empty_html.contains(r#"<meta name="description" content="We make things.">"#));

    let home_html = app.get("/").await.text();
    assert!(home_html.contains(r#"<link rel="canonical" href="http://localhost">"#));
    assert!(graph_node(&json_ld(&home_html), "BreadcrumbList").is_none());
}

#[laravel::test]
async fn hidden_content_and_hidden_sites_are_not_indexed(app: Application) {
    page_with(&[("title", "en", "Private")], json!({ "noindex": true })).await;
    page("Open").await;

    let robots = |html: String| html.contains(r#"<meta name="robots" content="noindex, nofollow">"#);
    assert!(robots(app.get("/private").await.text()));
    assert!(!robots(app.get("/open").await.text()));

    let response = app.get("/robots.txt").await;
    response
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=UTF-8");
    assert_eq!(
        response.text(),
        "User-agent: *\nDisallow:\n\nSitemap: http://localhost/sitemap.xml\n"
    );

    configure(json!({ "noindex": true })).await;
    assert!(robots(app.get("/open").await.text()));
    assert_eq!(app.get("/robots.txt").await.text(), "User-agent: *\nDisallow: /\n");
    assert!(!app.get("/sitemap.xml").await.text().contains("<url>"));
    assert!(!app.get("/llms.txt").await.text().contains("## Pages"));
}

#[laravel::test]
async fn translated_pages_link_their_other_languages(app: Application) {
    activate_french().await;
    page_with(
        &[("title", "en", "About"), ("title", "fr", "A propos")],
        json!({ "published_locales": ["en", "fr"] }),
    )
    .await;
    page_with(
        &[("title", "en", "English only")],
        json!({ "published_locales": ["en"] }),
    )
    .await;

    let html = app.get("/about").await.text();
    assert!(html.contains(r#"<link rel="alternate" hreflang="en" href="http://localhost/about">"#));
    assert!(html.contains(r#"<link rel="alternate" hreflang="fr" href="http://localhost/fr/a-propos">"#));
    assert!(html.contains(r#"<link rel="alternate" hreflang="x-default" href="http://localhost/about">"#));
    assert!(html.contains(r#"href="http://localhost/fr/a-propos""#));

    let sitemap = app.get("/sitemap.xml").await;
    sitemap
        .assert_ok()
        .assert_header("content-type", "application/xml; charset=UTF-8");
    let xml = sitemap.text();
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset"));
    assert!(xml.contains("<url><loc>http://localhost/about</loc><lastmod>"));
    assert!(xml.contains("<url><loc>http://localhost/fr/a-propos</loc>"));
    assert!(xml.contains(r#"<xhtml:link rel="alternate" hreflang="fr" href="http://localhost/fr/a-propos"/>"#));
    assert_eq!(xml.matches("<loc>http://localhost/english-only</loc>").count(), 1);
    assert!(!xml.contains("/fr/english-only"));
}

#[laravel::test]
async fn records_describe_themselves_in_json_ld(app: Application) {
    configure(json!({ "currency": "CAD" })).await;
    let events = record_type(
        "event",
        "events",
        json!([
            { "key": "starts_at", "type": "datetime" },
            { "key": "location", "type": "text" },
        ]),
    )
    .await;
    record(
        &events,
        "Summer fair",
        json!({ "starts_at": "2026-07-04T10:00", "location": "Town hall" }),
        json!({}),
    )
    .await;
    let products = record_type(
        "product",
        "shop",
        json!([{ "key": "current_price", "type": "money" }, { "key": "sku", "type": "text" }]),
    )
    .await;
    record(
        &products,
        "Mug",
        json!({ "current_price": "12.50", "sku": "MUG-1" }),
        json!({}),
    )
    .await;

    let event = json_ld(&app.get("/events/summer-fair").await.text());
    let node = graph_node(&event, "Event").unwrap();
    assert_eq!(node["@id"], "http://localhost/events/summer-fair#event");
    assert_eq!(node["name"], "Summer fair");
    assert_eq!(node["startDate"], "2026-07-04T10:00:00+00:00");
    assert_eq!(node["location"], json!({ "@type": "Place", "name": "Town hall" }));
    assert_eq!(node["organizer"]["@id"], "http://localhost#organization");

    let product = json_ld(&app.get("/shop/mug").await.text());
    let offer = &graph_node(&product, "Product").unwrap()["offers"];
    assert_eq!(graph_node(&product, "Product").unwrap()["sku"], "MUG-1");
    assert_eq!(offer["price"], "12.5");
    assert_eq!(offer["priceCurrency"], "CAD");
    assert_eq!(offer["availability"], "https://schema.org/InStock");
}

#[laravel::test]
async fn sitemaps_and_llms_files_list_public_content(app: Application) {
    configure(json!({ "title": { "en": "Acme" }, "description": { "en": "We make things." } })).await;
    page("Home").await;
    let about = page_with(
        &[("title", "en", "About"), ("description", "en", "Who we are.")],
        json!({}),
    )
    .await;
    about
        .update_blocks(&[input(
            "rich-text",
            json!({ "body": { "en": "<p>Our <b>story</b>.</p>" } }),
        )])
        .await
        .unwrap();
    page_with(&[("title", "en", "Members")], json!({ "members_only": true })).await;
    page_with(&[("title", "en", "Hidden")], json!({ "noindex": true })).await;
    let draft = page("Draft").await;
    update!(Page::query().filter(Page::id.eq(draft.id)) { status: ContentStatus::Draft })
        .await
        .unwrap();
    let events = record_type("event", "events", json!([])).await;
    record(&events, "Summer fair", json!({}), json!({})).await;
    let people = RecordType::factory()
        .state(|record_type, _| record_type.slug_prefix("people").has_detail_page(false))
        .create()
        .await
        .unwrap();
    record(&people, "Ana", json!({}), json!({})).await;

    let xml = app.get("/sitemap.xml").await.text();
    assert!(xml.contains("<loc>http://localhost/</loc>"));
    assert!(xml.contains("<loc>http://localhost/about</loc>"));
    assert!(xml.contains("<loc>http://localhost/events/summer-fair</loc>"));
    for missing in ["members", "hidden", "draft", "ana", "xhtml:link rel"] {
        assert!(!xml.contains(missing), "{missing}");
    }

    let llms = app.get("/llms.txt").await;
    llms.assert_ok()
        .assert_header("content-type", "text/plain; charset=UTF-8");
    assert_eq!(
        llms.text(),
        "# Acme\n\n> We make things.\n\n## Pages\n\n- [Home](http://localhost): We make things.\n- [About](http://localhost/about): Who we are.\n\n## events\n\n- [Summer fair](http://localhost/events/summer-fair): We make things.\n"
    );

    let full = app.get("/llms-full.txt").await.text();
    assert!(full.starts_with("# Acme\n\n> We make things.\n\n# Home\nhttp://localhost\n"));
    assert!(full.contains("# About\nhttp://localhost/about\n\nOur story.\n\n---\n"));
    assert!(full.contains("# Summer fair\nhttp://localhost/events/summer-fair\n"));
    assert!(!full.contains("Members"));
}

#[laravel::test]
async fn agents_asking_for_markdown_get_markdown(app: Application) {
    let about = page_with(
        &[("title", "en", "About us"), ("description", "en", "Who we are.")],
        json!({}),
    )
    .await;
    about
        .update_blocks(&[
            input("hero", json!({ "heading": { "en": "Big title" }, "ctaPrimary": { "enabled": true, "text": { "en": "Start now" }, "link": { "type": "url", "value": "https://example.com/start" } } })),
            input("rich-text", json!({ "heading": { "en": "Our story" }, "body": { "en": "<h3>Chapter one</h3><p>A <a href=\"https://example.com\">link</a> and <strong>bold</strong>.</p><ul><li>First</li></ul>" } })),
            input("divider", json!({})),
            input("code", json!({ "language": "bash", "code": "composer install\n" })),
            input("spacer", json!({})),
        ])
        .await
        .unwrap();
    page_with(&[("title", "en", "Members")], json!({ "members_only": true })).await;
    let events = record_type(
        "event",
        "events",
        json!([
            { "key": "overview", "type": "rich-text", "translatable": true },
            { "key": "location", "type": "text", "label": { "en": "Location" } },
            { "key": "free", "type": "boolean", "label": { "en": "Free" } },
            { "key": "secret", "type": "text", "placement": "hidden" },
        ]),
    )
    .await;
    record(
        &events,
        "Summer fair",
        json!({ "overview": { "en": "<p>Fun for <em>all</em>.</p>" }, "location": "Town hall", "free": true, "secret": "shh" }),
        json!({}),
    )
    .await;

    let response = app.get("/about-us").header("accept", "text/markdown").await;
    response
        .assert_ok()
        .assert_header("content-type", "text/markdown; charset=UTF-8")
        .assert_header("vary", "Accept");
    assert_eq!(
        response.text(),
        "# About us\n\n> Who we are.\n\n## Big title\n\n[Start now](https://example.com/start)\n\n## Our story\n\n### Chapter one\n\nA [link](https://example.com) and **bold**.\n\n- First\n\n---\n\n```bash\ncomposer install\n```\n"
    );

    app.get("/members")
        .header("accept", "text/markdown")
        .await
        .assert_not_found();
    app.get("/events")
        .header("accept", "text/markdown")
        .await
        .assert_not_found();
    app.get("/about-us")
        .header("accept", "text/html, */*")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/html");

    assert_eq!(
        app.get("/events/summer-fair")
            .header("accept", "text/markdown")
            .await
            .text(),
        "# Summer fair\n\nFun for *all*.\n\n- **Location:** Town hall\n- **Free:** Yes\n"
    );
}

#[laravel::test]
async fn every_block_type_has_a_markdown_form(app: Application) {
    let events = record_type("event", "events", json!([])).await;
    record(&events, "Summer fair", json!({}), json!({})).await;
    let everything = page("Everything").await;
    let mut blocks: Vec<BlockInput> = BlockType::ALL
        .iter()
        .map(|block_type| input(block_type.value(), block_type.default_content()))
        .collect();
    blocks.extend([
        input("text-image", json!({ "heading": { "en": "Side by side" }, "body": { "en": "<p>Body copy</p>" }, "image": { "source": "media/pic.jpg", "metadata": { "alt": "A pic" } } })),
        input("gallery", json!({ "media": [{ "source": "media/one.jpg", "metadata": { "alt": "First photo" } }, { "source": "media/clip.mp4", "mime_type": "video/mp4" }] })),
        input("photo", json!({ "image": { "source": "media/framed.jpg", "metadata": { "alt": "Framed shot" } }, "imageLink": { "link": { "type": "url", "value": "https://example.com/full" } } })),
        input("video", json!({ "source": "url", "url": "https://vimeo.com/123456", "heading": { "en": "Watch this" } })),
        input("audio", json!({ "heading": { "en": "Podcast" }, "audio": { "source": "audio/episode.mp3" } })),
        input("downloads", json!({ "files": [{ "source": "files/brochure.pdf", "metadata": { "caption": "Brochure" } }] })),
        input("buttons", json!({ "items": [{ "text": { "en": "Click me" }, "link": { "type": "url", "value": "https://example.com/go" } }, { "text": { "en": "Broken" } }] })),
        input("accordion", json!({ "items": [{ "title": { "en": "What is it?" }, "body": { "en": "<p>An answer.</p>" } }] })),
        input("testimonials", json!({ "heading": { "en": "Praise" }, "items": [{ "quote": { "en": "Simply great" }, "author": { "en": "Jane" }, "role": { "en": "CEO" } }, { "author": { "en": "Ghost" } }] })),
        input("sponsors", json!({ "items": [{ "name": { "en": "Acme" }, "link": "https://acme.test" }, { "name": { "en": "NoLink" } }, { "link": "https://nameless.test" }] })),
        input("stats", json!({ "items": [{ "value": { "en": "40+" }, "label": { "en": "Clients" } }] })),
        input("team", json!({ "items": [{ "name": { "en": "Ana" }, "role": { "en": "Chair" }, "socials": { "email": "ana@example.com", "linkedin": "https://linkedin.com/in/ana" } }] })),
        input("pricing", json!({ "items": [{ "name": { "en": "Pro" }, "price": { "en": "$20" }, "period": { "en": "/month" } }] })),
        input("location", json!({ "name": { "en": "Head office" }, "address": { "en": "1 Main Street" }, "phone": "+1 555 0100", "map": "https://maps.example.com/office" })),
        input("collection", json!({ "heading": { "en": "Upcoming" }, "recordTypeId": events.id })),
        input("search", json!({ "heading": { "en": "Find records" } })),
    ]);
    everything.update_blocks(&blocks).await.unwrap();

    let markdown = app.get("/everything").header("accept", "text/markdown").await.text();

    for expected in [
        "## Side by side",
        "Body copy",
        "![A pic](http://localhost/img/w=1600",
        "![First photo](",
        "[![Framed shot](",
        "](https://example.com/full)",
        "## Watch this",
        "[Watch video](https://vimeo.com/123456)",
        "## Podcast",
        "[Listen](http://localhost/storage/audio/episode.mp3)",
        "- [Brochure](http://localhost/storage/files/brochure.pdf)",
        "- [Click me](https://example.com/go)",
        "### What is it?\n\nAn answer.",
        "## Praise",
        "> Simply great\n>\n> — Jane, CEO",
        "- [Acme](https://acme.test)\n- NoLink",
        "- **40+** Clients",
        "### Ana\n\n*Chair*\n\nana@example.com · [LinkedIn](https://linkedin.com/in/ana)",
        "### Pro\n\n**$20** /month",
        "## Head office\n\n1 Main Street\n**Phone:** +1 555 0100\n[Map](https://maps.example.com/office)",
        "## Upcoming\n\n- [Summer fair](http://localhost/events/summer-fair)",
        "## Find records",
    ] {
        assert!(markdown.contains(expected), "{expected}\n\n{markdown}");
    }
    for missing in ["clip.mp4", "[Broken]", "Ghost", "nameless.test", "<p>"] {
        assert!(!markdown.contains(missing), "{missing}");
    }
}
