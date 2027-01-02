use std::collections::BTreeMap;

use app::blocks::BlockType;
use app::http::handlers::site::prefers_markdown;
use app::localization;
use app::models::behaviours::BlockInput;
use app::models::{
    ContentStatus, HasBlocks, HasMedia, HasSlugs, HasTranslations, Locale, Media, MediaItemInput, Mediable, Page,
    Record, RecordType, Slug,
};
use app::services::content_markdown::{self, Subject};
use app::services::html_markdown::from_html;
use app::services::record_schema::RecordSchema;
use app::services::{settings, structured_data, written_prices};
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

#[test]
fn unusual_html_still_converts_like_league_html_to_markdown() {
    let cases = [
        ("<p>a<!-- note -->b</p>", "ab"),
        ("<p>a<!-- never closed", "a"),
        ("<p>one<p>two", "one\n\ntwo"),
        ("<!DOCTYPE html><p>x</p>", "x"),
        ("<p>x</span>y</p>", "xy"),
        (
            "<p><a href=/plain title='T'>x</a> <span data-x>y</span> <span =x>z</span></p>",
            "[x](/plain \"T\") y z",
        ),
        (
            "<p>&#169; &#x41; &#X42; &#xZZ; &#abc; &#99999999; &bogus; &amp</p>",
            "© A B &amp;#xZZ; &amp;#abc; &amp;#99999999; &amp;bogus; &amp;amp",
        ),
        (
            "<p>&apos;&nbsp;&copy;&reg;&trade;&hellip;&mdash;&ndash;&lsquo;&rsquo;&ldquo;&rdquo;&laquo;&raquo;&middot;&bull;&euro;&pound;&yen;&cent;&deg;&times;&eacute;&egrave;&ecirc;&aacute;&agrave;&acirc;&auml;&ouml;&uuml;&ccedil;&iacute;&oacute;&uacute;&ntilde;&szlig;</p>",
            "'\u{a0}©®™…—–‘’“”«»·•€£¥¢°×éèêáàâäöüçíóúñß",
        ),
        ("<p><i>x</i><i>y</i></p>", "*xy*"),
        (
            "<p>Text <img src=\"/a.jpg\" alt=\"A [b]\"> <img src=\"/b.jpg\" alt=\"B\" title=\"Tb\"> <img alt=\"C\" title=\"Tc\"></p>",
            "Text ![A \\[b\\]](/a.jpg) ![B](/b.jpg \"Tb\") ![C](<> \"Tc\")",
        ),
        ("<h2></h2><p>x</p>", "x"),
        ("<p>2024 was good</p>", "2024 was good"),
        ("<p>a <em> </em> b</p>", "a  b"),
        (
            "<p><a href=\"https://x.com/a*b\">https://x.com/a*b</a> <a href=\"/about\">/about</a> <a href=\"/a b(c)\">x</a></p>",
            "<https://x.com/a*b> [/about](/about) [x](</a b(c)>)",
        ),
        (
            "<p><code></code>x <code>a`b</code> <code>`tick</code></p>",
            "x ``a`b`` `` `tick ``",
        ),
        ("<pre><code>a</code><span>b</span></pre>", "```\nab\n```"),
        ("<ol start=\"-5\"><li>x</li></ol>", "1. x"),
        ("<ol start=\"100\"><li>a<br>b</li></ol>", "100. a  \n     b"),
        (
            "<p>Settings &rarr; Identity &mdash; caf&eacute; &NotEqualTilde; &amp;rarr; &CounterClockwiseContourIntegral; &bogus;</p>",
            "Settings → Identity — café ≂̸ &amp;rarr; ∳ &amp;bogus;",
        ),
        (
            "<p>🔥 Hot deal</p><p><strong>Sold</strong>é and ü</p>",
            "🔥 Hot deal\n\n**Sold**é and ü",
        ),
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
    assert_eq!(
        types(r#"{"@graph": {"course": {"@type": "Course"}, "org": {"@type": "Organization"}}}"#),
        [json!("Course"), json!("Organization")]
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
fn prices_typed_by_hand_are_read_in_every_format() {
    for (site, written, price, currency) in [
        ("USD", "$1,299.50 / month", "1299.50", "USD"),
        ("USD", "From €12", "12", "EUR"),
        ("USD", "from$20", "20", "USD"),
        ("USD", "£1,00", "1.00", "GBP"),
        ("EUR", "19,90 €", "19.90", "EUR"),
        ("EUR", "1.234,50 €", "1234.50", "EUR"),
        ("EUR", "1 234,50 €", "1234.50", "EUR"),
        ("EUR", "1\u{a0}234\u{a0}567,50\u{a0}€", "1234567.50", "EUR"),
        ("EUR", "1.200 €", "1200", "EUR"),
        ("EUR", "1.234.567 €", "1234567", "EUR"),
        ("EUR", "€1,234,567.89", "1234567.89", "EUR"),
        ("EUR", "€ 1 234", "1234", "EUR"),
        ("EUR", "€0,125", "0.125", "EUR"),
        ("EUR", "€5.5", "5.5", "EUR"),
        ("EUR", "€ 19,-", "19", "EUR"),
        ("EUR", "€12-15", "12", "EUR"),
        ("EUR", "€10, €20", "10", "EUR"),
        ("EUR", "2 users for €20", "20", "EUR"),
        ("EUR", "Plan 2 €20", "20", "EUR"),
        ("EUR", "3 séances, 45,50 €", "45.50", "EUR"),
        ("EUR", "3 45,50 €", "45.50", "EUR"),
        ("EUR", "€ per month: 9", "9", "EUR"),
        ("USD", "1200.$", "1200", "USD"),
        ("CAD", "$50", "50", "CAD"),
        ("USD", "CA$50", "50", "CAD"),
        ("USD", "C$50", "50", "CAD"),
        ("CAD", "US$50", "50", "USD"),
        ("CAD", "AU$50", "50", "AUD"),
        ("CAD", "A$50", "50", "AUD"),
        ("USD", "$50 CAD", "50", "CAD"),
        ("EUR", "$50", "50", "USD"),
        ("USD", "NT$50", "50", "USD"),
        ("USD", "FROM€50", "50", "EUR"),
        ("JPY", "¥500", "500", "JPY"),
        ("CNY", "¥500", "500", "CNY"),
        ("CHF", "CHF 1'234.50", "1234.50", "CHF"),
        ("CHF", "1’200 CHF", "1200", "CHF"),
        ("SEK", "1 234,50 kr", "1234.50", "SEK"),
        ("RON", "99 lei / lună", "99", "RON"),
        ("RON", "99 RON", "99", "RON"),
    ] {
        assert_eq!(
            written_prices::parse(written, site),
            Some((price.to_owned(), currency)),
            "{written} on a {site} site"
        );
    }

    for (site, written) in [
        ("USD", "Free"),
        ("USD", "$"),
        ("USD", "20"),
        ("USD", "99 kr"),
        ("ZZZ", "20"),
    ] {
        assert_eq!(written_prices::parse(written, site), None, "{written} on a {site} site");
    }
}

#[test]
fn accept_headers_parse_like_php() {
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
        "currency": "CAD",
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
            { "@type": "ListItem", "position": 1, "name": "Home", "item": "http://localhost" },
            { "@type": "ListItem", "position": 2, "name": "About", "item": "http://localhost/about" },
        ])
    );
    let business = graph_node(&graph, "LocalBusiness").unwrap();
    assert_eq!(business["name"], "About");
    assert_eq!(business["address"], "1 Main Street");
    let offer = graph_node(&graph, "Offer").unwrap();
    assert_eq!(
        (&offer["price"], &offer["priceCurrency"]),
        (&json!("1200"), &json!("CAD"))
    );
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
        ),
        input("accordion", json!({
            "heading": { "en": "<h2>Questions</h2>" },
            "items": [{ "id": "a", "title": { "en": "What does it cost?" }, "body": { "en": "<p>Nothing.</p>" } }],
        })),
        input("code", json!({ "language": "bash", "code": "./wireup" }))])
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
    assert!(full.contains("# About\nhttp://localhost/about\n\n> Who we are.\n\nOur **story**.\n\n## Questions\n\n### What does it cost?\n\nNothing.\n\n```bash\n./wireup\n```\n\n---\n"));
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

#[laravel::test]
async fn record_markdown_lists_each_field_as_plain_text(app: Application) {
    let people = record_type("people", "people", json!([])).await;
    let ana = record(&people, "Ana", json!({}), json!({})).await;
    let events = record_type(
        "event",
        "events",
        json!([
            { "key": "overview", "type": "rich-text", "translatable": true, "placement": "hidden" },
            { "key": "count", "type": "number", "label": { "en": "Count" } },
            { "key": "fee", "type": "money", "label": { "en": "Fee" } },
            { "key": "deposit", "type": "money", "label": { "en": "Deposit" } },
            { "key": "day", "type": "date", "label": { "en": "Day" } },
            { "key": "starts", "type": "datetime", "label": { "en": "Starts" } },
            { "key": "notes", "type": "rich-text", "label": { "en": "Notes" } },
            { "key": "blank", "type": "rich-text", "label": { "en": "Blank" } },
            { "key": "free", "type": "boolean", "label": { "en": "Free" } },
            { "key": "tags", "type": "tags", "label": { "en": "Tags" } },
            { "key": "extra", "type": "text", "label": { "en": "Extra" } },
            { "key": "empty", "type": "text", "label": { "en": "Empty" } },
            { "key": "hosts", "type": "relationship", "record_type": "people", "label": { "en": "Hosts" } },
        ]),
    )
    .await;
    let fair = record(
        &events,
        "Summer fair",
        json!({
            "overview": { "en": "<p>Hidden overview</p>" },
            "count": 3,
            "fee": "12.5",
            "deposit": "abc",
            "day": "2026-07-04T10:00",
            "starts": "2026-07-04T10:00:00",
            "notes": "<p>A &amp; B</p>",
            "blank": "<p></p>",
            "free": false,
            "tags": ["a", 2, true, null, { "x": 1 }],
            "extra": { "x": 1 },
            "empty": "",
            "hosts": [ana.id],
        }),
        json!({}),
    )
    .await;
    fair.store_translations(&texts(&[
        ("title", "en", "Summer fair"),
        ("description", "en", "Shown instead"),
    ]))
    .await
    .unwrap();
    record(&events, "Quiet", json!({}), json!({})).await;

    let markdown = async |path: &str| app.get(path).header("accept", "text/markdown").await.text();

    assert_eq!(
        markdown("/events/summer-fair").await,
        "# Summer fair\n\nShown instead\n\n- **Count:** 3\n- **Fee:** $12.50\n- **Day:** 2026-07-04\n- **Starts:** 2026-07-04 10:00\n- **Notes:** A & B\n- **Free:** No\n- **Tags:** a, 2, 1\n- **Hosts:** Ana\n"
    );
    assert_eq!(markdown("/events/quiet").await, "# Quiet\n");
}

#[laravel::test]
async fn untitled_pages_take_the_site_name_as_their_markdown_heading(_: Application) {
    configure(json!({ "title": { "en": "Acme" } })).await;
    let page = Page::factory().create().await.unwrap();

    assert_eq!(
        content_markdown::render(Subject::Page(&page), &[], "http://localhost")
            .await
            .unwrap(),
        "# Acme\n"
    );
}

async fn attach_media(record: &Record, role: &str, kind: &str, source: &str, crop: Option<Value>) {
    let (kind, source, role) = (kind.to_owned(), source.to_owned(), role.to_owned());
    let media = Media::factory()
        .state(move |media, _| media.r#type(kind.clone()).source(source.clone()))
        .create()
        .await
        .unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, record)
        .for_(Mediable::media, &media)
        .state(move |item, _| item.role(role.clone()).locale("en").crop(crop.clone()))
        .create()
        .await
        .unwrap();
}

async fn schema_node(record: &Record, record_type: &RecordType, description: &str) -> Option<Value> {
    RecordSchema {
        org_id: "http://localhost#organization",
        fallback_image: Some("http://localhost/og.jpg"),
        origin: "http://localhost",
    }
    .nodes(record, record_type, "http://localhost/item", description)
    .await
    .unwrap()
    .into_iter()
    .next()
}

#[laravel::test]
async fn each_record_type_preset_maps_to_its_schema_org_kind(_: Application) {
    let products = record_type(
        "product",
        "shop",
        json!([
            { "key": "current_price", "type": "money" },
            { "key": "regular_price", "type": "money" },
            { "key": "sold", "type": "boolean" },
        ]),
    )
    .await;
    let sold_out = record(
        &products,
        "Mug",
        json!({ "regular_price": 20, "sold": true }),
        json!({}),
    )
    .await;
    let unpriced = record(&products, "Cup", json!({ "current_price": "abc" }), json!({})).await;
    attach_media(
        &sold_out,
        "photo",
        "image",
        "media/mug.jpg",
        Some(json!({ "default": { "crop_w": 400, "crop_h": 300, "crop_x": 10, "crop_y": 20 } })),
    )
    .await;
    attach_media(&sold_out, "gallery", "image", "media/side.jpg", None).await;
    attach_media(&sold_out, "gallery", "video", "media/clip.mp4", None).await;

    let product = schema_node(&sold_out, &products, "A sturdy mug").await.unwrap();
    assert_eq!(product["@type"], "Product");
    assert_eq!(product["description"], "A sturdy mug");
    assert_eq!(product["offers"]["price"], "20");
    assert_eq!(product["offers"]["availability"], "https://schema.org/OutOfStock");
    let images: Vec<&str> = product["image"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(images.len(), 2);
    assert!(images[0].starts_with("http://localhost/img/w=1600,crop=400-300-10-20/media/mug.jpg"));
    assert!(images[1].starts_with("http://localhost/img/w=1600/media/side.jpg"));
    let plain = schema_node(&unpriced, &products, "").await.unwrap();
    assert!(plain.get("offers").is_none() && plain.get("description").is_none());
    assert_eq!(plain["image"], json!(["http://localhost/og.jpg"]));

    let posts = record_type("post", "blog", json!([])).await;
    let post = record(&posts, "Launch notes", json!({}), json!({})).await;
    let article = schema_node(&post, &posts, "").await.unwrap();
    assert_eq!(article["@type"], "Article");
    assert_eq!(article["headline"], "Launch notes");
    assert_eq!(article["mainEntityOfPage"], "http://localhost/item");
    assert_eq!(article["author"]["@id"], "http://localhost#organization");
    assert!(article["datePublished"].is_string());
    let mut draft = record(&posts, "Draft notes", json!({}), json!({})).await;
    update!(draft { published_at: None }).await.unwrap();
    assert!(
        schema_node(&draft, &posts, "")
            .await
            .unwrap()
            .get("datePublished")
            .is_none()
    );

    let team = record_type("team-member", "team", json!([{ "key": "role", "type": "text" }])).await;
    let chair = record(&team, "Ana", json!({ "role": "Chair" }), json!({})).await;
    let member = record(&team, "Bo", json!({ "role": "" }), json!({})).await;
    let person = schema_node(&chair, &team, "").await.unwrap();
    assert_eq!(
        (person["@type"].as_str(), person["jobTitle"].as_str()),
        (Some("Person"), Some("Chair"))
    );
    assert_eq!(person["worksFor"]["@id"], "http://localhost#organization");
    assert!(schema_node(&member, &team, "").await.unwrap().get("jobTitle").is_none());

    let projects = record_type("project", "work", json!([{ "key": "link", "type": "url" }])).await;
    let site = record(&projects, "Site", json!({ "link": "https://example.com" }), json!({})).await;
    let archive = record(&projects, "Archive", json!({ "link": "ftp://example.com" }), json!({})).await;
    let work = schema_node(&site, &projects, "").await.unwrap();
    assert_eq!(
        (work["@type"].as_str(), work["url"].as_str()),
        (Some("CreativeWork"), Some("https://example.com"))
    );
    assert!(schema_node(&archive, &projects, "").await.unwrap().get("url").is_none());

    let services = record_type("service", "services", json!([])).await;
    let massage = record(&services, "Massage", json!({}), json!({})).await;
    let service = schema_node(&massage, &services, "").await.unwrap();
    assert_eq!(service["@type"], "Service");
    assert_eq!(service["provider"]["@id"], "http://localhost#organization");

    let jobs = record_type(
        "job",
        "jobs",
        json!([{ "key": "employment_type", "type": "text" }, { "key": "location", "type": "text" }]),
    )
    .await;
    let opening = record(
        &jobs,
        "Baker",
        json!({ "employment_type": "FULL_TIME", "location": "Toronto" }),
        json!({}),
    )
    .await;
    let mut closed = record(&jobs, "Cook", json!({}), json!({})).await;
    update!(closed { published_at: None }).await.unwrap();
    let posting = schema_node(&opening, &jobs, "").await.unwrap();
    assert_eq!(posting["@type"], "JobPosting");
    assert_eq!(posting["title"], "Baker");
    assert_eq!(posting["employmentType"], "FULL_TIME");
    assert_eq!(
        posting["jobLocation"],
        json!({ "@type": "Place", "address": "Toronto" })
    );
    assert!(posting["datePosted"].is_string());
    let bare = schema_node(&closed, &jobs, "").await.unwrap();
    assert!(
        bare.get("datePosted").is_none() && bare.get("employmentType").is_none() && bare.get("jobLocation").is_none()
    );
}

#[laravel::test]
async fn share_images_logos_and_content_without_slugs_shape_the_seo_output(app: Application) {
    configure(json!({
        "title": { "en": "Acme" },
        "default_og_image": { "source": "media/share.jpg" },
        "logo_header": { "source": "media/logo.png" },
    }))
    .await;
    page("About").await;
    let cover = page("Cover").await;
    let photo = Media::factory().create().await.unwrap();
    cover
        .sync_media_for_role(
            "og_image",
            "en",
            &[MediaItemInput {
                id: photo.id,
                crop: Some(json!({ "desktop": { "crop_w": 1200, "crop_h": 630, "crop_x": 0, "crop_y": 0 } })),
                metadata: None,
            }],
        )
        .await
        .unwrap();
    let untitled = page("Untitled").await;
    untitled
        .store_translations(&texts(&[("title", "en", "")]))
        .await
        .unwrap();
    let ghost = Page::factory().published().create().await.unwrap();
    ghost
        .store_translations(&texts(&[("title", "en", "Ghost")]))
        .await
        .unwrap();
    let notes = record_type("note", "notes", json!([])).await;
    record(&notes, "First note", json!({}), json!({})).await;
    record(&notes, "Second note", json!({}), json!({})).await;
    let unlisted = Record::factory()
        .for_(Record::record_type, &notes)
        .state(|record, _| {
            record
                .status(ContentStatus::Published)
                .published_at(laravel::now() - laravel::time::ToSpan::hours(1))
        })
        .create()
        .await
        .unwrap();
    unlisted
        .store_translations(&texts(&[("title", "en", "Unlisted")]))
        .await
        .unwrap();

    let og_image = |html: &str| {
        let start = html.find(r#"<meta property="og:image" content=""#).unwrap() + 35;
        html[start..start + html[start..].find('"').unwrap()].to_owned()
    };
    let about = app.get("/about").await.text();
    assert!(og_image(&about).starts_with("http://localhost/img/w=1200,h=630"));
    assert!(og_image(&about).contains("/media/share.jpg"));
    let cover_html = app.get("/cover").await.text();
    assert!(og_image(&cover_html).contains(&format!("/{}", photo.source)));
    let logo = graph_node(&json_ld(&about), "Organization").unwrap()["logo"].clone();
    assert!(
        logo.as_str().unwrap().starts_with("http://localhost/img/h=320"),
        "{logo}"
    );
    assert!(
        app.get("/untitled")
            .await
            .text()
            .contains(r#"<meta property="og:title" content="Acme">"#)
    );

    let llms = app.get("/llms.txt").await.text();
    assert!(
        llms.contains("- [First note](http://localhost/notes/first-note)"),
        "{llms}"
    );
    assert!(
        llms.contains("- [Second note](http://localhost/notes/second-note)"),
        "{llms}"
    );
    assert_eq!(llms.matches("## note").count(), 1, "{llms}");
    assert!(!llms.contains("Ghost") && !llms.contains("Unlisted"), "{llms}");
    let full = app.get("/llms-full.txt").await.text();
    assert!(full.contains("# About\n") && !full.contains("Ghost"), "{full}");

    configure(json!({ "noindex": true })).await;
    let hidden = app.get("/llms-full.txt").await.text();
    assert!(!hidden.contains("# About"), "{hidden}");
}

#[laravel::test]
async fn languages_without_a_slug_get_no_alternate_link(app: Application) {
    activate_french().await;
    let about = page_with(
        &[("title", "en", "About")],
        json!({ "published_locales": ["en", "fr"] }),
    )
    .await;
    Slug::query()
        .filter(Slug::sluggable_id.eq(about.id) & Slug::locale.eq("fr"))
        .delete()
        .await
        .unwrap();

    let html = app.get("/about").await.text();

    assert!(html.contains(r#"<link rel="alternate" hreflang="en" href="http://localhost/about">"#));
    assert!(html.contains(r#"<link rel="alternate" hreflang="x-default" href="http://localhost/about">"#));
    assert!(!html.contains(r#"<link rel="alternate" hreflang="fr""#));

    page_with(
        &[("title", "en", "Bonjour"), ("title", "fr", "Bonjour")],
        json!({ "published_locales": ["fr"] }),
    )
    .await;
    let french = app.get("/fr/bonjour").await.text();
    assert!(french.contains(r#"<link rel="alternate" hreflang="x-default" href="http://localhost/fr/bonjour">"#));
}

#[laravel::test]
async fn drafts_hidden_and_members_only_records_stay_out_of_the_sitemap(app: Application) {
    page("Home").await;
    let events = record_type("event", "events", json!([])).await;
    record(&events, "Summer fair", json!({}), json!({})).await;
    let hidden = record(&events, "Hidden fair", json!({}), json!({ "noindex": true })).await;
    record(&events, "Members fair", json!({}), json!({ "members_only": true })).await;
    let draft = record(&events, "Draft fair", json!({}), json!({})).await;
    update!(Record::query().filter(Record::id.eq(draft.id)) { status: ContentStatus::Draft })
        .await
        .unwrap();

    let xml = app.get("/sitemap.xml").await.text();
    assert!(xml.contains("/events/summer-fair"));
    for missing in ["hidden-fair", "members-fair", "draft-fair"] {
        assert!(!xml.contains(missing), "{missing}");
    }

    let html = app
        .get(format!("/events/{}", hidden.slug().await.unwrap()))
        .await
        .assert_ok()
        .text();
    assert!(html.contains(r#"<meta name="robots" content="noindex, nofollow">"#));
}

#[laravel::test]
async fn pages_live_only_in_another_language_stay_out_of_llms_txt(app: Application) {
    activate_french().await;
    page_with(&[("title", "en", "Home")], json!({ "published_locales": ["en"] })).await;
    page_with(
        &[("title", "en", "Rentree"), ("title", "fr", "Rentrée")],
        json!({ "published_locales": ["fr"] }),
    )
    .await;

    let llms = app.get("/llms.txt").await.assert_ok().text();
    assert!(llms.contains("[Home]"));
    assert!(!llms.contains("Rentree") && !llms.contains("Rentrée"), "{llms}");
}

#[laravel::test]
async fn a_product_with_nothing_left_in_stock_is_out_of_stock(_: Application) {
    let products = record_type("product", "shop", json!([{ "key": "current_price", "type": "money" }])).await;
    let mut empty = record(&products, "Mug", json!({ "current_price": "10" }), json!({})).await;
    update!(empty { stock: Some(0) }).await.unwrap();

    let product = schema_node(&empty, &products, "A mug").await.unwrap();

    assert_eq!(product["offers"]["availability"], "https://schema.org/OutOfStock");
}

#[laravel::test]
async fn members_only_pages_are_never_indexed_and_members_can_read_them_as_markdown(app: Application) {
    page_with(&[("title", "en", "Members area")], json!({ "members_only": true })).await;
    let member = app::models::User::factory().create().await.unwrap();

    let html = app.get("/members-area").acting_as(&member).await.assert_ok().text();
    assert!(html.contains(r#"<meta name="robots" content="noindex, nofollow">"#));

    app.get("/members-area")
        .header("accept", "text/markdown")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_header("content-type", "text/markdown; charset=UTF-8")
        .assert_see("# Members area");
}
