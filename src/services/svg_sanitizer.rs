use lol_html::{RewriteStrSettings, doc_comments, doctype, element, rewrite_str};

const ALLOWED_TAGS: [&str; 68] = [
    "a",
    "font",
    "image",
    "style",
    "svg",
    "altglyph",
    "altglyphdef",
    "altglyphitem",
    "animatecolor",
    "animatemotion",
    "animatetransform",
    "circle",
    "clippath",
    "defs",
    "desc",
    "ellipse",
    "filter",
    "g",
    "glyph",
    "glyphref",
    "hkern",
    "line",
    "lineargradient",
    "marker",
    "mask",
    "metadata",
    "mpath",
    "path",
    "pattern",
    "polygon",
    "polyline",
    "radialgradient",
    "rect",
    "stop",
    "switch",
    "symbol",
    "text",
    "textpath",
    "title",
    "tref",
    "tspan",
    "use",
    "view",
    "vkern",
    "feBlend",
    "feColorMatrix",
    "feComponentTransfer",
    "feComposite",
    "feConvolveMatrix",
    "feDiffuseLighting",
    "feDisplacementMap",
    "feDistantLight",
    "feFlood",
    "feFuncA",
    "feFuncB",
    "feFuncG",
    "feFuncR",
    "feGaussianBlur",
    "feMerge",
    "feMergeNode",
    "feMorphology",
    "feOffset",
    "fePointLight",
    "feSpecularLighting",
    "feSpotLight",
    "feTile",
    "feTurbulence",
    "#text",
];

const ALLOWED_ATTRIBUTES: [&str; 302] = [
    "about",
    "accept",
    "action",
    "align",
    "alt",
    "autocomplete",
    "background",
    "bgcolor",
    "border",
    "cellpadding",
    "cellspacing",
    "checked",
    "cite",
    "class",
    "clear",
    "color",
    "cols",
    "colspan",
    "coords",
    "crossorigin",
    "datetime",
    "default",
    "dir",
    "disabled",
    "download",
    "enctype",
    "encoding",
    "face",
    "for",
    "headers",
    "height",
    "hidden",
    "high",
    "href",
    "hreflang",
    "id",
    "integrity",
    "ismap",
    "label",
    "lang",
    "list",
    "loop",
    "low",
    "max",
    "maxlength",
    "media",
    "method",
    "min",
    "multiple",
    "name",
    "noshade",
    "novalidate",
    "nowrap",
    "open",
    "optimum",
    "pattern",
    "placeholder",
    "poster",
    "preload",
    "pubdate",
    "radiogroup",
    "readonly",
    "rel",
    "required",
    "rev",
    "reversed",
    "role",
    "rows",
    "rowspan",
    "spellcheck",
    "scope",
    "selected",
    "shape",
    "size",
    "sizes",
    "span",
    "srclang",
    "start",
    "src",
    "srcset",
    "step",
    "style",
    "summary",
    "tabindex",
    "title",
    "type",
    "usemap",
    "valign",
    "value",
    "version",
    "width",
    "xmlns",
    "accent-height",
    "accumulate",
    "additivive",
    "alignment-baseline",
    "ascent",
    "attributename",
    "attributetype",
    "azimuth",
    "basefrequency",
    "baseline-shift",
    "begin",
    "bias",
    "by",
    "clip",
    "clip-path",
    "clip-rule",
    "color-interpolation",
    "color-interpolation-filters",
    "color-profile",
    "color-rendering",
    "cx",
    "cy",
    "d",
    "dx",
    "dy",
    "diffuseconstant",
    "direction",
    "display",
    "divisor",
    "dominant-baseline",
    "dur",
    "edgemode",
    "elevation",
    "end",
    "fill",
    "fill-opacity",
    "fill-rule",
    "filter",
    "filterUnits",
    "flood-color",
    "flood-opacity",
    "font-family",
    "font-size",
    "font-size-adjust",
    "font-stretch",
    "font-style",
    "font-variant",
    "font-weight",
    "fx",
    "fy",
    "g1",
    "g2",
    "glyph-name",
    "glyphref",
    "gradientunits",
    "gradienttransform",
    "image-rendering",
    "in",
    "in2",
    "k",
    "k1",
    "k2",
    "k3",
    "k4",
    "kerning",
    "keypoints",
    "keysplines",
    "keytimes",
    "lengthadjust",
    "letter-spacing",
    "kernelmatrix",
    "kernelunitlength",
    "lighting-color",
    "local",
    "marker-end",
    "marker-mid",
    "marker-start",
    "markerheight",
    "markerunits",
    "markerwidth",
    "maskcontentunits",
    "maskunits",
    "mask",
    "mode",
    "numoctaves",
    "offset",
    "operator",
    "opacity",
    "order",
    "orient",
    "orientation",
    "origin",
    "overflow",
    "paint-order",
    "path",
    "pathlength",
    "patterncontentunits",
    "patterntransform",
    "patternunits",
    "points",
    "preservealpha",
    "preserveaspectratio",
    "r",
    "rx",
    "ry",
    "radius",
    "refx",
    "refy",
    "repeatcount",
    "repeatdur",
    "restart",
    "result",
    "rotate",
    "scale",
    "seed",
    "shape-rendering",
    "specularconstant",
    "specularexponent",
    "spreadmethod",
    "stddeviation",
    "stitchtiles",
    "stop-color",
    "stop-opacity",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke",
    "stroke-width",
    "surfacescale",
    "targetx",
    "targety",
    "transform",
    "text-anchor",
    "text-decoration",
    "text-rendering",
    "textlength",
    "u1",
    "u2",
    "unicode",
    "values",
    "viewbox",
    "visibility",
    "vector-effect",
    "vert-adv-y",
    "vert-origin-x",
    "vert-origin-y",
    "word-spacing",
    "wrap",
    "writing-mode",
    "xchannelselector",
    "ychannelselector",
    "x",
    "x1",
    "x2",
    "y",
    "y1",
    "y2",
    "z",
    "zoomandpan",
    "accent",
    "accentunder",
    "bevelled",
    "close",
    "columnsalign",
    "columnlines",
    "columnspan",
    "denomalign",
    "depth",
    "displaystyle",
    "fence",
    "frame",
    "largeop",
    "length",
    "linethickness",
    "lspace",
    "lquote",
    "mathbackground",
    "mathcolor",
    "mathsize",
    "mathvariant",
    "maxsize",
    "minsize",
    "movablelimits",
    "notation",
    "numalign",
    "rowalign",
    "rowlines",
    "rowspacing",
    "rspace",
    "rquote",
    "scriptlevel",
    "scriptminsize",
    "scriptsizemultiplier",
    "selection",
    "separator",
    "separators",
    "slope",
    "stretchy",
    "subscriptshift",
    "supscriptshift",
    "symmetric",
    "voffset",
    "xlink:href",
    "xml:id",
    "xlink:title",
    "xml:space",
    "xmlns:xlink",
];

const INERT_ATTRIBUTES: [&str; 14] = [
    "alt",
    "class",
    "for",
    "id",
    "label",
    "name",
    "pattern",
    "placeholder",
    "role",
    "summary",
    "title",
    "value",
    "style",
    "xmlns",
];

const SAFE_DATA_PREFIXES: [&str; 10] = [
    "data:image/png",
    "data:image/gif",
    "data:image/jpg",
    "data:image/jpe",
    "data:image/pjp",
    "data:img/png",
    "data:img/gif",
    "data:img/jpg",
    "data:img/jpe",
    "data:img/pjp",
];

pub fn sanitize(svg: &str) -> String {
    let settings = RewriteStrSettings::new()
        .append_element_content_handler(element!("*", |element| {
            let name = element.tag_name().to_lowercase();

            if !ALLOWED_TAGS.contains(&name.as_str()) {
                element.remove();

                return Ok(());
            }

            let attributes = element
                .attributes()
                .iter()
                .map(|attribute| (attribute.name_preserve_case(), attribute.value()))
                .collect::<Vec<_>>();

            if name == "font"
                && attributes
                    .iter()
                    .any(|(attribute, _)| ["face", "color", "size"].contains(&attribute.to_lowercase().as_str()))
            {
                element.remove();

                return Ok(());
            }

            if name == "use" && use_href(&attributes).is_some_and(|href| !href.is_empty() && !href.starts_with('#')) {
                element.remove();

                return Ok(());
            }

            for (attribute, value) in &attributes {
                if !is_allowed_attribute(attribute, value) {
                    element.remove_attribute(attribute);
                }
            }

            Ok(())
        }))
        .append_document_content_handler(doc_comments!(|comment| {
            comment.remove();

            Ok(())
        }))
        .append_document_content_handler(doctype!(|doctype| {
            doctype.remove();

            Ok(())
        }));

    rewrite_str(svg, settings).unwrap_or_default()
}

fn use_href(attributes: &[(String, String)]) -> Option<&str> {
    attributes
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("href") || name.eq_ignore_ascii_case("xlink:href"))
        .map(|(_, value)| value.as_str())
}

fn is_allowed_attribute(name: &str, value: &str) -> bool {
    let lower = name.to_lowercase();
    let generic = lower.starts_with("aria-") || lower.starts_with("data-");

    if !generic && !ALLOWED_ATTRIBUTES.contains(&lower.as_str()) {
        return false;
    }

    if lower == "id" && name != "id" {
        return false;
    }

    if !generic && !INERT_ATTRIBUTES.contains(&lower.as_str()) && has_unsafe_url_scheme(value, lower == "srcset") {
        return false;
    }

    if lower == "attributename" && value.to_lowercase().contains("href") {
        return false;
    }

    !lower.contains("href") || is_safe_href(value)
}

fn has_unsafe_url_scheme(value: &str, is_list: bool) -> bool {
    let cleaned = value
        .chars()
        .filter(|character| !character.is_ascii_control())
        .collect::<String>()
        .to_lowercase();

    let unsafe_candidate = |candidate: &str| {
        let candidate = candidate.trim_start();

        candidate.starts_with("javascript:")
            || candidate.starts_with("vbscript:")
            || (candidate.starts_with("data:") && !candidate.starts_with("data:image/"))
    };

    if is_list {
        cleaned.split(',').any(unsafe_candidate)
    } else {
        unsafe_candidate(&cleaned)
    }
}

fn is_safe_href(value: &str) -> bool {
    value.is_empty()
        || value.starts_with('#')
        || value.starts_with('/')
        || value.starts_with("https://")
        || value.starts_with("http://")
        || SAFE_DATA_PREFIXES.iter().any(|prefix| value.starts_with(prefix))
}
