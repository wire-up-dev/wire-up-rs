use app::services::svg_sanitizer::{InvalidSvg, sanitize};

fn clean(svg: &str) -> String {
    sanitize(svg).unwrap()
}

#[test]
fn scripts_handlers_and_unsafe_links_are_removed() {
    let output = clean(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" onload="alert(1)"><script>alert(1)</script><title><style><script>alert(2)</script></style></title><a href="javascript:alert(3)"><rect width="10" fill="url(#g)"/></a><path HREF="#g" viewBox="0 0 1 1"/><image xlink:href="data:text/html,x"/><foreignObject><div/></foreignObject><linearGradient id="g"><stop offset="0"/></linearGradient></svg>"##,
    );

    assert!(!output.contains("script"), "{output}");
    assert!(!output.contains("onload"), "{output}");
    assert!(!output.contains("javascript"), "{output}");
    assert!(!output.contains("data:text"), "{output}");
    assert!(!output.contains("foreignObject"), "{output}");
    assert!(output.contains(r#"<rect width="10" fill="url(#g)"/>"#), "{output}");
    assert!(output.contains(r##"<path href="#g" viewBox="0 0 1 1"/>"##), "{output}");
    assert!(
        output.contains(r#"<linearGradient id="g"><stop offset="0"/></linearGradient>"#),
        "{output}"
    );
}

#[test]
fn documents_that_are_not_plain_svg_are_refused() {
    for svg in [
        r#"<!DOCTYPE svg [<!ENTITY a "aaaa">]><svg>&a;</svg>"#,
        "<html><svg/></html>",
        "<svg><g></svg>",
        "<svg>&nbsp;</svg>",
        r#"<?xml version="1.0" encoding="UTF-16"?><svg/>"#,
        "<svg/><svg/>",
        "not svg",
    ] {
        assert_eq!(sanitize(svg), Err(InvalidSvg), "{svg}");
    }
}

#[test]
fn comments_processing_instructions_and_cdata_become_safe_text() {
    let output = clean(
        "<?xml version=\"1.0\"?><!-- c --><svg><?php echo 1; ?><style><![CDATA[a > b { fill: red }]]></style></svg>",
    );

    assert_eq!(output, "<svg><style>a &gt; b { fill: red }</style></svg>");
}

#[test]
fn external_and_runaway_use_references_are_removed() {
    let mut nested = String::from(r#"<svg><g id="a0"><path d="M0"/></g>"#);
    for level in 1..=4 {
        nested.push_str(&format!(r#"<g id="a{level}">"#));
        for _ in 0..10 {
            nested.push_str(&format!(r##"<use href="#a{}"/>"##, level - 1));
        }
        nested.push_str("</g>");
    }
    nested.push_str(r##"<use href="#a4"/><use href="#a2"/><use href="https://example.com/x.svg#a"/><use href="#loop"/><g id="loop"><use href="#loop"/></g></svg>"##);
    let output = clean(&nested);

    assert_eq!(output.matches(r##"<use href="#a4"/>"##).count(), 0, "{output}");
    assert_eq!(output.matches(r##"<use href="#a2"/>"##).count(), 11, "{output}");
    assert!(!output.contains("example.com"), "{output}");
    assert!(!output.contains("#loop"), "{output}");
}

#[test]
fn uppercase_use_and_id_and_unbound_xlink_are_dropped() {
    let output = clean(r##"<svg><USE href="#a"/><rect ID="x" xlink:href="#a"/></svg>"##);

    assert_eq!(output, "<svg><rect/></svg>");
}

#[test]
fn malformed_markup_is_refused() {
    let deep = format!("<svg>{}{}</svg>", "<g>".repeat(600), "</g>".repeat(600));

    for svg in [
        "<svg/><!DOCTYPE svg>",
        "<svg><1a/></svg>",
        r#"<svg a="1"b="2"/>"#,
        "<svg a/>",
        r#"<svg a="<"/>"#,
        r#"<svg a="1" a="2"/>"#,
        "<svg>",
        "<svg><!ENTITY x></svg>",
        "<svg>&#0;</svg>",
        deep.as_str(),
    ] {
        assert_eq!(sanitize(svg), Err(InvalidSvg), "{svg}");
    }
}

#[test]
fn declarations_doctypes_comments_and_entities_are_read() {
    let output = clean(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><!-- c --><?xml-stylesheet href=\"a.css\"?><!DOCTYPE svg><svg><!-- inner --><text>&lt;&gt;&amp;&quot;&apos;&#x41;&#65;\r</text></svg>",
    );

    assert_eq!(output, "<svg><text>&lt;&gt;&amp;\"'AA&#13;</text></svg>");
}

#[test]
fn attribute_values_are_escaped_and_unsafe_attributes_dropped() {
    let output = clean(
        "<svg xmlns=\"http://example.com/ns\" xmlns:xlink=\"http://example.com/xlink\" class=\"a&amp;b&lt;c&gt;&quot;\n\r\t\"><font face=\"Arial\"/><font x=\"1\"/><animateTransform attributeName=\"href\" type=\"scale\"/><a href=\"mailto:a@b.co\"/><a href=\"http://example.com\"/><image href=\"data:image/png;base64,AAAA\" srcset=\"a.png 1x, javascript:alert(1) 2x\"/></svg>",
    );

    assert_eq!(
        output,
        "<svg class=\"a&amp;b&lt;c&gt;&quot;&#10;&#13;&#9;\"><font x=\"1\"/><animateTransform type=\"scale\"/><a/><a href=\"http://example.com\"/><image href=\"data:image/png;base64,AAAA\"/></svg>"
    );
}

#[test]
fn bound_xlink_uses_and_missing_targets_are_kept() {
    let output = clean(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><g id="a">label<use xlink:href="#missing"/></g><use xlink:href="#a"/></svg>"##,
    );

    assert_eq!(
        output,
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><g id="a">label<use xlink:href="#missing"/></g><use xlink:href="#a"/></svg>"##
    );
}
