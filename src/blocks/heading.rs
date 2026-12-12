pub const LEVELS: [&str; 4] = ["h1", "h2", "h3", "h4"];

const AUTHORED_LEVELS: [&str; 6] = ["h1", "h2", "h3", "h4", "h5", "h6"];

const PROMOTED_ELEMENTS: [&str; 2] = ["p", "div"];

const VOID_ELEMENTS: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr", "param",
];

pub fn level(value: Option<&str>, default: &str) -> &'static str {
    let pick = |candidate: &str| LEVELS.iter().copied().find(|level| *level == candidate);

    value.and_then(pick).or_else(|| pick(default)).unwrap_or("h2")
}

enum Node<'a> {
    Text(&'a str),
    Element {
        tag: String,
        attributes: &'a str,
        inner: &'a str,
        outer: &'a str,
    },
}

pub fn html(heading: &str, level: &str) -> String {
    let level = self::level(Some(level), "h2");

    if heading.trim().is_empty() {
        return String::new();
    }

    if !heading.contains('<') {
        return wrapped(heading, level);
    }

    let mut html = String::new();
    let mut promoted = false;
    let mut run = String::new();

    for node in children(heading) {
        let (tag, attributes, inner, outer) = match node {
            Node::Element {
                tag,
                attributes,
                inner,
                outer,
            } if AUTHORED_LEVELS.contains(&tag.as_str()) || PROMOTED_ELEMENTS.contains(&tag.as_str()) => {
                (tag, attributes, inner, outer)
            }
            Node::Element { outer, .. } => {
                run.push_str(outer);
                continue;
            }
            Node::Text(text) => {
                run.push_str(text);
                continue;
            }
        };

        html.push_str(&flushed(&run, level, &mut promoted));
        run.clear();

        let is_promoted_element = PROMOTED_ELEMENTS.contains(&tag.as_str());
        let promotable = is_promoted_element && !inner.trim().is_empty() && !promoted;

        if promotable {
            html.push_str(&format!("<{level}{attributes}>{inner}</{level}>"));
        } else {
            html.push_str(outer);
        }

        promoted = promoted || promotable || !is_promoted_element;
    }

    html + &flushed(&run, level, &mut promoted)
}

fn flushed(inner: &str, level: &str, promoted: &mut bool) -> String {
    if inner.trim().is_empty() {
        return String::new();
    }

    if *promoted {
        return inner.to_owned();
    }

    *promoted = true;

    wrapped(inner, level)
}

fn wrapped(inner: &str, level: &str) -> String {
    format!("<{level}>{inner}</{level}>")
}

fn children(html: &str) -> Vec<Node<'_>> {
    let mut nodes = Vec::new();
    let mut index = 0;

    while index < html.len() {
        let Some(offset) = html[index..].find('<') else {
            nodes.push(Node::Text(&html[index..]));
            break;
        };
        let start = index + offset;

        if start > index {
            nodes.push(Node::Text(&html[index..start]));
        }

        match open_tag(html, start) {
            Some((tag, attributes, open_end, self_closing)) => {
                if self_closing || VOID_ELEMENTS.contains(&tag.as_str()) {
                    nodes.push(Node::Element {
                        tag,
                        attributes,
                        inner: "",
                        outer: &html[start..open_end],
                    });
                    index = open_end;
                    continue;
                }

                let (inner_end, close_end) = closing_tag(html, open_end, &tag);
                nodes.push(Node::Element {
                    tag,
                    attributes,
                    inner: &html[open_end..inner_end],
                    outer: &html[start..close_end],
                });
                index = close_end;
            }
            None => {
                let end = skipped_end(html, start);
                nodes.push(Node::Text(&html[start..end]));
                index = end;
            }
        }
    }

    nodes
}

fn tag_end(html: &str, start: usize) -> Option<usize> {
    if html[start..].starts_with("<!--") {
        return Some(html[start..].find("-->").map_or(html.len(), |end| start + end + 3));
    }

    let mut quote: Option<char> = None;
    for (offset, character) in html[start..].char_indices() {
        match (quote, character) {
            (Some(open), _) if character == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(character),
            (None, '>') => return Some(start + offset + 1),
            _ => {}
        }
    }

    None
}

fn skipped_end(html: &str, start: usize) -> usize {
    if html[start..].starts_with("</") || html[start..].starts_with("<!") {
        tag_end(html, start).unwrap_or(html.len())
    } else {
        start + 1
    }
}

fn open_tag(html: &str, start: usize) -> Option<(String, &str, usize, bool)> {
    let rest = &html[start + 1..];
    let name_length = rest
        .find(|character: char| !(character.is_ascii_alphanumeric() || character == '-'))
        .unwrap_or(rest.len());

    if name_length == 0 || !rest.starts_with(|character: char| character.is_ascii_alphabetic()) {
        return None;
    }

    let end = tag_end(html, start)?;
    let tag = rest[..name_length].to_ascii_lowercase();
    let attributes_end = if html[..end - 1].ends_with('/') {
        end - 2
    } else {
        end - 1
    };
    let attributes = &html[start + 1 + name_length..attributes_end.max(start + 1 + name_length)];

    Some((tag, attributes, end, html[..end - 1].ends_with('/')))
}

fn closing_tag(html: &str, from: usize, tag: &str) -> (usize, usize) {
    let mut depth = 0usize;
    let mut index = from;

    while let Some(offset) = html[index..].find('<') {
        let start = index + offset;

        if html[start..].starts_with("</") {
            let rest = &html[start + 2..];
            let name_length = rest
                .find(|character: char| !(character.is_ascii_alphanumeric() || character == '-'))
                .unwrap_or(rest.len());
            let end = tag_end(html, start).unwrap_or(html.len());

            if rest[..name_length].eq_ignore_ascii_case(tag) {
                if depth == 0 {
                    return (start, end);
                }
                depth -= 1;
            }
            index = end;
            continue;
        }

        match open_tag(html, start) {
            Some((name, _, end, self_closing)) => {
                if name == tag && !self_closing {
                    depth += 1;
                }
                index = end;
            }
            None => index = skipped_end(html, start),
        }
    }

    (html.len(), html.len())
}
