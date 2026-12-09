use std::collections::{HashMap, HashSet};

const ALLOWED_TAGS: &[&str] = &[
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
    "feblend",
    "fecolormatrix",
    "fecomponenttransfer",
    "fecomposite",
    "feconvolvematrix",
    "fediffuselighting",
    "fedisplacementmap",
    "fedistantlight",
    "feflood",
    "fefunca",
    "fefuncb",
    "fefuncg",
    "fefuncr",
    "fegaussianblur",
    "femerge",
    "femergenode",
    "femorphology",
    "feoffset",
    "fepointlight",
    "fespecularlighting",
    "fespotlight",
    "fetile",
    "feturbulence",
];

const ALLOWED_ATTRIBUTES: &[&str] = &[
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
    "filterunits",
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
    "glyph-name",
    "glyphref",
    "gradientunits",
    "gradienttransform",
    "image-rendering",
    "in",
    "k",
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
    "y",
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

const INERT_ATTRIBUTES: &[&str] = &[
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

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";
const MAX_ATTRIBUTES: usize = 4096;
const MAX_DEPTH: usize = 512;
const USE_NESTING_LIMIT: usize = 15;
const USE_THRESHOLD: u64 = 1000;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("the SVG could not be read")]
pub struct InvalidSvg;

#[derive(Debug, Clone)]
enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone)]
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

pub fn sanitize(dirty: &str) -> Result<String, InvalidSvg> {
    let text = dirty.strip_prefix('\u{feff}').unwrap_or(dirty);
    let mut root = Parser {
        input: text,
        position: 0,
    }
    .document()?;

    if root.name != "svg" {
        return Err(InvalidSvg);
    }

    clean_element(&mut root, false);
    limit_uses(&mut root);

    let mut output = String::new();
    write_element(&root, &mut output);

    Ok(output)
}

struct Parser<'a> {
    input: &'a str,
    position: usize,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.input[self.position..]
    }

    fn starts_with(&self, prefix: &str) -> bool {
        self.rest().starts_with(prefix)
    }

    fn skip_past(&mut self, end: &str) -> Result<(), InvalidSvg> {
        let offset = self.rest().find(end).ok_or(InvalidSvg)?;
        self.position += offset + end.len();

        Ok(())
    }

    fn skip_whitespace(&mut self) {
        let trimmed = self.rest().trim_start_matches([' ', '\t', '\r', '\n']);
        self.position = self.input.len() - trimmed.len();
    }

    fn document(&mut self) -> Result<Element, InvalidSvg> {
        if self.starts_with("<?xml") {
            let end = self.rest().find("?>").ok_or(InvalidSvg)?;
            let declaration = self.rest()[..end].to_ascii_lowercase();
            if let Some(index) = declaration.find("encoding") {
                let value = declaration[index + 8..]
                    .trim_start_matches([' ', '=', '"', '\''])
                    .split(['"', '\''])
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if value != "utf-8" && value != "utf8" && value != "us-ascii" {
                    return Err(InvalidSvg);
                }
            }
            self.position += end + 2;
        }

        let mut root = None;
        loop {
            self.skip_whitespace();
            if self.rest().is_empty() {
                break;
            }
            if self.starts_with("<!--") {
                self.skip_past("-->")?;
            } else if self.starts_with("<?") {
                self.skip_past("?>")?;
            } else if self.starts_with("<!DOCTYPE") || self.starts_with("<!doctype") {
                if root.is_some() {
                    return Err(InvalidSvg);
                }
                self.doctype()?;
            } else if self.starts_with("<") && !self.starts_with("</") && !self.starts_with("<!") {
                if root.is_some() {
                    return Err(InvalidSvg);
                }
                root = Some(self.element(0)?);
            } else {
                return Err(InvalidSvg);
            }
        }

        root.ok_or(InvalidSvg)
    }

    fn doctype(&mut self) -> Result<(), InvalidSvg> {
        let end = self.rest().find('>').ok_or(InvalidSvg)?;
        if self.rest()[..end].contains('[') {
            return Err(InvalidSvg);
        }
        self.position += end + 1;

        Ok(())
    }

    fn name(&mut self) -> Result<String, InvalidSvg> {
        let rest = self.rest();
        let length = rest
            .char_indices()
            .find(|(index, character)| {
                !(character.is_alphanumeric()
                    || matches!(character, '_' | ':' | '-' | '.')
                    || (*index > 0 && character.is_numeric()))
            })
            .map_or(rest.len(), |(index, _)| index);
        let name = rest[..length].to_owned();

        if name.is_empty()
            || name.starts_with(|character: char| character.is_numeric() || matches!(character, '-' | '.'))
        {
            return Err(InvalidSvg);
        }
        self.position += length;

        Ok(name)
    }

    fn element(&mut self, depth: usize) -> Result<Element, InvalidSvg> {
        if depth > MAX_DEPTH {
            return Err(InvalidSvg);
        }
        self.position += 1;
        let name = self.name()?;
        let mut attributes: Vec<(String, String)> = Vec::new();

        loop {
            let before = self.position;
            self.skip_whitespace();
            if self.starts_with("/>") {
                self.position += 2;
                return Ok(Element {
                    name,
                    attributes,
                    children: Vec::new(),
                });
            }
            if self.starts_with(">") {
                self.position += 1;
                break;
            }
            if self.position == before {
                return Err(InvalidSvg);
            }
            let attribute = self.name()?;
            self.skip_whitespace();
            if !self.starts_with("=") {
                return Err(InvalidSvg);
            }
            self.position += 1;
            self.skip_whitespace();
            let quote = self
                .rest()
                .chars()
                .next()
                .filter(|quote| matches!(quote, '"' | '\''))
                .ok_or(InvalidSvg)?;
            self.position += 1;
            let end = self.rest().find(quote).ok_or(InvalidSvg)?;
            let raw = &self.rest()[..end];
            if raw.contains('<') {
                return Err(InvalidSvg);
            }
            let value = decode(raw)?;
            self.position += end + 1;

            if attributes.iter().any(|(existing, _)| *existing == attribute) || attributes.len() >= MAX_ATTRIBUTES {
                return Err(InvalidSvg);
            }
            attributes.push((attribute, value));
        }

        let mut children = Vec::new();
        loop {
            if self.rest().is_empty() {
                return Err(InvalidSvg);
            }
            if self.starts_with("</") {
                self.position += 2;
                let closing = self.name()?;
                self.skip_whitespace();
                if closing != name || !self.starts_with(">") {
                    return Err(InvalidSvg);
                }
                self.position += 1;
                break;
            }
            if self.starts_with("<!--") {
                self.skip_past("-->")?;
            } else if self.starts_with("<![CDATA[") {
                self.position += 9;
                let end = self.rest().find("]]>").ok_or(InvalidSvg)?;
                children.push(Node::Text(self.rest()[..end].to_owned()));
                self.position += end + 3;
            } else if self.starts_with("<?") {
                self.skip_past("?>")?;
            } else if self.starts_with("<!") {
                return Err(InvalidSvg);
            } else if self.starts_with("<") {
                children.push(Node::Element(self.element(depth + 1)?));
            } else {
                let end = self.rest().find('<').unwrap_or(self.rest().len());
                children.push(Node::Text(decode(&self.rest()[..end])?));
                self.position += end;
            }
        }

        Ok(Element {
            name,
            attributes,
            children,
        })
    }
}

fn decode(raw: &str) -> Result<String, InvalidSvg> {
    let mut output = String::with_capacity(raw.len());
    let mut rest = raw;

    while let Some(index) = rest.find('&') {
        output.push_str(&rest[..index]);
        rest = &rest[index + 1..];
        let end = rest.find(';').ok_or(InvalidSvg)?;
        let entity = &rest[..end];
        let character = match entity {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = if let Some(hex) = entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X")) {
                    u32::from_str_radix(hex, 16).ok()
                } else if let Some(decimal) = entity.strip_prefix('#') {
                    decimal.parse::<u32>().ok()
                } else {
                    None
                };
                code.and_then(char::from_u32)
                    .filter(|character| *character != '\0')
                    .ok_or(InvalidSvg)?
            }
        };
        output.push(character);
        rest = &rest[end + 1..];
    }
    output.push_str(rest);

    Ok(output)
}

fn clean_element(element: &mut Element, xlink_bound: bool) {
    let mut xlink_bound = xlink_bound;
    let mut kept = Vec::with_capacity(element.attributes.len());

    for (name, value) in std::mem::take(&mut element.attributes) {
        let lower = name.to_ascii_lowercase();

        if lower == "xmlns:xlink" {
            if name == lower && value == XLINK_NAMESPACE {
                xlink_bound = true;
                kept.push((name, value));
            }
            continue;
        }
        if lower == "xmlns" {
            if name == lower && value == SVG_NAMESPACE {
                kept.push((name, value));
            }
            continue;
        }
        if !ALLOWED_ATTRIBUTES.contains(&lower.as_str()) && !lower.starts_with("aria-") && !lower.starts_with("data-") {
            continue;
        }
        if lower == "id" && name != "id" {
            continue;
        }
        let inert =
            INERT_ATTRIBUTES.contains(&lower.as_str()) || lower.starts_with("aria-") || lower.starts_with("data-");
        if !inert && has_unsafe_url_scheme(&value, lower == "srcset") {
            continue;
        }
        if lower == "attributename" && value.to_ascii_lowercase().contains("href") {
            continue;
        }
        if lower.contains("href") && !is_safe_href(&value) {
            continue;
        }
        if lower.starts_with("xlink:") && !xlink_bound {
            continue;
        }
        let canonical = if lower == "href" || lower == "xlink:href" {
            lower
        } else {
            name
        };
        kept.push((canonical, value));
    }
    let mut seen = HashSet::new();
    kept.retain(|(name, _)| seen.insert(name.clone()));
    element.attributes = kept;

    element.children.retain_mut(|child| match child {
        Node::Text(_) => true,
        Node::Element(child) => {
            let lower = child.name.to_ascii_lowercase();
            if !ALLOWED_TAGS.contains(&lower.as_str()) || (lower == "use" && child.name != "use") {
                return false;
            }
            if lower == "font"
                && child
                    .attributes
                    .iter()
                    .any(|(name, _)| matches!(name.to_ascii_lowercase().as_str(), "face" | "color" | "size"))
            {
                return false;
            }
            clean_element(child, xlink_bound);
            !(lower == "use" && href_of(child).is_some_and(|href| !href.starts_with('#')))
        }
    });
}

fn has_unsafe_url_scheme(value: &str, list: bool) -> bool {
    let cleaned: String = value
        .chars()
        .filter(|character| !character.is_ascii_control())
        .collect();
    let candidates: Vec<&str> = if list {
        cleaned.split(',').collect()
    } else {
        vec![cleaned.as_str()]
    };

    candidates.into_iter().any(|candidate| {
        let candidate = candidate.trim_start().to_ascii_lowercase();
        candidate.starts_with("javascript:")
            || candidate.starts_with("vbscript:")
            || (candidate.starts_with("data:") && !candidate.starts_with("data:image/"))
    })
}

fn is_safe_href(value: &str) -> bool {
    value.is_empty()
        || value.starts_with('#')
        || value.starts_with('/')
        || value.starts_with("https://")
        || value.starts_with("http://")
        || [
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
        ]
        .iter()
        .any(|prefix| value.starts_with(prefix))
}

fn href_of(element: &Element) -> Option<&str> {
    element
        .attributes
        .iter()
        .find(|(name, _)| name == "href")
        .or_else(|| element.attributes.iter().find(|(name, _)| name == "xlink:href"))
        .map(|(_, value)| value.as_str())
        .filter(|href| !href.is_empty())
}

fn limit_uses(root: &mut Element) {
    let mut targets: HashMap<String, Vec<String>> = HashMap::new();
    collect_targets(root, &mut targets);

    let mut memo: HashMap<String, Option<u64>> = HashMap::new();
    let ids: Vec<String> = targets.keys().cloned().collect();
    for id in ids {
        rendered_uses(&id, &targets, &mut memo, &mut Vec::new());
    }

    remove_unsafe_uses(root, &memo);
}

fn collect_targets(element: &Element, targets: &mut HashMap<String, Vec<String>>) {
    if let Some((_, id)) = element.attributes.iter().find(|(name, _)| name == "id") {
        let mut references = Vec::new();
        collect_references(element, &mut references);
        targets.entry(id.clone()).or_insert(references);
    }
    for child in &element.children {
        if let Node::Element(child) = child {
            collect_targets(child, targets);
        }
    }
}

fn collect_references(element: &Element, references: &mut Vec<String>) {
    if element.name == "use"
        && let Some(id) = href_of(element).and_then(|href| href.strip_prefix('#'))
    {
        references.push(id.to_owned());
    }
    for child in &element.children {
        if let Node::Element(child) = child {
            collect_references(child, references);
        }
    }
}

fn rendered_uses(
    id: &str,
    targets: &HashMap<String, Vec<String>>,
    memo: &mut HashMap<String, Option<u64>>,
    path: &mut Vec<String>,
) -> Option<u64> {
    if let Some(known) = memo.get(id) {
        return *known;
    }
    if path.iter().any(|visited| visited == id) || path.len() >= USE_NESTING_LIMIT {
        return None;
    }
    let Some(references) = targets.get(id) else {
        return Some(0);
    };

    path.push(id.to_owned());
    let mut count: Option<u64> = Some(0);
    for reference in references {
        let nested = rendered_uses(reference, targets, memo, path);
        count = match (count, nested) {
            (Some(total), Some(nested)) => Some(total.saturating_add(nested.saturating_add(1))),
            _ => None,
        };
        if count.is_none() {
            break;
        }
    }
    path.pop();
    memo.insert(id.to_owned(), count);

    count
}

fn remove_unsafe_uses(element: &mut Element, memo: &HashMap<String, Option<u64>>) {
    element.children.retain_mut(|child| match child {
        Node::Text(_) => true,
        Node::Element(child) => {
            if child.name == "use"
                && let Some(id) = href_of(child).and_then(|href| href.strip_prefix('#'))
                && memo
                    .get(id)
                    .is_some_and(|count| count.is_none_or(|count| count >= USE_THRESHOLD))
            {
                return false;
            }
            remove_unsafe_uses(child, memo);

            true
        }
    });
}

fn escape(text: &str, output: &mut String, attribute: bool) {
    for character in text.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' if attribute => output.push_str("&quot;"),
            '\n' if attribute => output.push_str("&#10;"),
            '\r' => output.push_str("&#13;"),
            '\t' if attribute => output.push_str("&#9;"),
            _ => output.push(character),
        }
    }
}

fn write_element(element: &Element, output: &mut String) {
    output.push('<');
    output.push_str(&element.name);
    for (name, value) in &element.attributes {
        output.push(' ');
        output.push_str(name);
        output.push_str("=\"");
        escape(value, output, true);
        output.push('"');
    }
    if element.children.is_empty() {
        output.push_str("/>");
        return;
    }
    output.push('>');
    for child in &element.children {
        match child {
            Node::Text(text) => escape(text, output, false),
            Node::Element(child) => write_element(child, output),
        }
    }
    output.push_str("</");
    output.push_str(&element.name);
    output.push('>');
}
