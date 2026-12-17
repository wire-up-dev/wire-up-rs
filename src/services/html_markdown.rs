use crate::models::behaviours::strip_tags;

const VOID_TAGS: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr",
];

const REMOVED_TAGS: [&str; 2] = ["script", "style"];

const BLOCK_TAGS: [&str; 18] = [
    "blockquote",
    "body",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "html",
    "li",
    "p",
    "ol",
    "ul",
    "pre",
    "table",
    "tr",
];

const NO_BREAK_SPACES: [char; 3] = ['\u{00A0}', '\u{2007}', '\u{202F}'];

#[derive(Debug)]
enum Node {
    Text(String),
    Element {
        tag: String,
        attributes: Vec<(String, String)>,
        children: Vec<Node>,
    },
}

impl Node {
    fn tag(&self) -> Option<&str> {
        match self {
            Self::Element { tag, .. } => Some(tag),
            Self::Text(_) => None,
        }
    }

    fn is_block(&self) -> bool {
        self.tag().is_some_and(|tag| BLOCK_TAGS.contains(&tag))
    }

    fn text_content(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Element { children, .. } => children.iter().map(Self::text_content).collect(),
        }
    }
}

pub fn from_html(html: &str) -> String {
    if strip_tags(html).trim().is_empty() {
        return String::new();
    }

    let nodes = parse(html);
    let context = Context {
        parent: "body",
        list_depth: 0,
        list_start: None,
    };

    convert_children(&nodes, &context).trim().to_owned()
}

struct Open {
    tag: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

fn attribute(attributes: &[(String, String)], name: &str) -> String {
    attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.clone())
        .unwrap_or_default()
}

fn parse(html: &str) -> Vec<Node> {
    let mut root = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    let mut rest = html;

    while !rest.is_empty() {
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }

        if rest.starts_with('<')
            && let Some(end) = rest.find('>')
            && rest[1..]
                .starts_with(|character: char| character.is_ascii_alphabetic() || character == '/' || character == '!')
        {
            let inner = &rest[1..end];
            rest = &rest[end + 1..];

            if let Some(name) = inner.strip_prefix('/') {
                close(&mut root, &mut stack, &name.trim().to_ascii_lowercase());
            } else if !inner.starts_with('!') {
                let (tag, attributes, self_closing) = parse_tag(inner);

                if REMOVED_TAGS.contains(&tag.as_str()) {
                    let closing = format!("</{tag}");
                    rest = rest
                        .to_ascii_lowercase()
                        .find(&closing)
                        .and_then(|start| rest[start..].find('>').map(|end| &rest[start + end + 1..]))
                        .unwrap_or("");
                    continue;
                }

                if matches!(tag.as_str(), "p" | "li") && stack.last().is_some_and(|open| open.tag == tag) {
                    close(&mut root, &mut stack, &tag);
                }

                if self_closing || VOID_TAGS.contains(&tag.as_str()) {
                    append(
                        &mut root,
                        &mut stack,
                        Node::Element {
                            tag,
                            attributes,
                            children: Vec::new(),
                        },
                    );
                } else {
                    stack.push(Open {
                        tag,
                        attributes,
                        children: Vec::new(),
                    });
                }
            }
            continue;
        }

        let first = rest.chars().next().map_or(1, char::len_utf8);
        let next = rest[first..].find('<').map_or(rest.len(), |offset| offset + first);
        append(&mut root, &mut stack, Node::Text(decode_entities(&rest[..next])));
        rest = &rest[next..];
    }

    while fold(&mut root, &mut stack) {}

    root
}

fn append(root: &mut Vec<Node>, stack: &mut [Open], node: Node) {
    match stack.last_mut() {
        Some(open) => open.children.push(node),
        None => root.push(node),
    }
}

fn fold(root: &mut Vec<Node>, stack: &mut Vec<Open>) -> bool {
    let Some(open) = stack.pop() else {
        return false;
    };
    append(
        root,
        stack,
        Node::Element {
            tag: open.tag,
            attributes: open.attributes,
            children: open.children,
        },
    );

    true
}

fn close(root: &mut Vec<Node>, stack: &mut Vec<Open>, tag: &str) {
    if let Some(position) = stack.iter().rposition(|open| open.tag == tag) {
        while stack.len() > position && fold(root, stack) {}
    }
}

fn parse_tag(inner: &str) -> (String, Vec<(String, String)>, bool) {
    let self_closing = inner.trim_end().ends_with('/');
    let inner = inner.trim_end().trim_end_matches('/');
    let name_end = inner
        .find(|character: char| character.is_whitespace())
        .unwrap_or(inner.len());
    let tag = inner[..name_end].to_ascii_lowercase();
    let mut attributes = Vec::new();
    let mut rest = inner[name_end..].trim_start();

    while !rest.is_empty() {
        let key_end = rest
            .find(|character: char| character == '=' || character.is_whitespace())
            .unwrap_or(rest.len());
        let key = rest[..key_end].to_ascii_lowercase();
        rest = rest[key_end..].trim_start();

        let value = if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            match after.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    let body = &after[1..];
                    let end = body.find(quote).unwrap_or(body.len());
                    rest = body.get(end + 1..).unwrap_or("").trim_start();
                    decode_entities(&body[..end])
                }
                _ => {
                    let end = after
                        .find(|character: char| character.is_whitespace())
                        .unwrap_or(after.len());
                    rest = after[end..].trim_start();
                    decode_entities(&after[..end])
                }
            }
        } else {
            String::new()
        };

        if !key.is_empty() {
            attributes.push((key, value));
        }
    }

    (tag, attributes, self_closing)
}

pub fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }

    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find('&') {
        decoded.push_str(&rest[..start]);
        rest = &rest[start..];

        let entity = rest[1..].find(';').filter(|end| *end <= 10).map(|end| &rest[1..=end]);
        let character = entity.and_then(entity_character);

        match (entity, character) {
            (Some(entity), Some(character)) => {
                decoded.push(character);
                rest = &rest[entity.len() + 2..];
            }
            _ => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }

    decoded.push_str(rest);
    decoded
}

fn entity_character(entity: &str) -> Option<char> {
    if let Some(number) = entity.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code);
    }

    Some(match entity {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{00A0}',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "laquo" => '«',
        "raquo" => '»',
        "middot" => '·',
        "bull" => '•',
        "euro" => '€',
        "pound" => '£',
        "yen" => '¥',
        "cent" => '¢',
        "deg" => '°',
        "times" => '×',
        "eacute" => 'é',
        "egrave" => 'è',
        "ecirc" => 'ê',
        "aacute" => 'á',
        "agrave" => 'à',
        "acirc" => 'â',
        "auml" => 'ä',
        "ouml" => 'ö',
        "uuml" => 'ü',
        "ccedil" => 'ç',
        "iacute" => 'í',
        "oacute" => 'ó',
        "uacute" => 'ú',
        "ntilde" => 'ñ',
        "szlig" => 'ß',
        _ => return None,
    })
}

struct Context<'a> {
    parent: &'a str,
    list_depth: usize,
    list_start: Option<i64>,
}

fn convert_children(children: &[Node], context: &Context<'_>) -> String {
    children
        .iter()
        .enumerate()
        .map(|(index, child)| convert(children, index, child, context))
        .collect()
}

fn normalized_tag(node: Option<&Node>) -> Option<&str> {
    node.and_then(Node::tag).map(|tag| match tag {
        "b" => "strong",
        "i" => "em",
        other => other,
    })
}

fn convert(siblings: &[Node], index: usize, node: &Node, context: &Context<'_>) -> String {
    let next = siblings.get(index + 1);

    let (tag, attributes, children) = match node {
        Node::Text(text) => return text_markdown(text, context.parent, next),
        Node::Element {
            tag,
            attributes,
            children,
        } => (tag.as_str(), attributes.as_slice(), children),
    };

    let list_depth = context.list_depth + usize::from(matches!(tag, "ul" | "ol"));
    let inner_context = Context {
        parent: tag,
        list_depth,
        list_start: (tag == "ol")
            .then(|| attribute(attributes, "start").trim().parse().ok())
            .flatten(),
    };

    match tag {
        "pre" => return preformatted(children),
        "code" => return code_span(&node.text_content()),
        "img" => return image(attributes),
        "br" => return "  \n".to_owned(),
        "hr" => return "---\n\n".to_owned(),
        _ => {}
    }

    let value = convert_children(children, &inner_context);

    match tag {
        "p" => paragraph(&value),
        "div" => format!("{value}\n\n"),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            if value.is_empty() {
                "\n".to_owned()
            } else {
                let level = tag[1..].parse().unwrap_or(1);
                format!("{} {}\n\n", "#".repeat(level), value.trim())
            }
        }
        "strong" | "b" | "em" | "i" => {
            let style = if matches!(tag, "em" | "i") { "*" } else { "**" };
            let own = normalized_tag(Some(node));
            let previous = index.checked_sub(1).and_then(|previous| siblings.get(previous));
            emphasis(
                &value,
                style,
                normalized_tag(previous) == own,
                normalized_tag(next) == own,
            )
        }
        "a" => link(attributes, &value),
        "ul" | "ol" => format!("{value}\n"),
        "li" => list_item(siblings, index, node, &value, context),
        "blockquote" => blockquote(&value),
        _ => value,
    }
}

fn text_markdown(text: &str, parent: &str, next: Option<&Node>) -> String {
    let text = text.trim_start_matches('\n');
    let mut markdown = String::with_capacity(text.len());
    let mut in_space = false;

    for character in text.chars() {
        if character.is_whitespace() && !NO_BREAK_SPACES.contains(&character) {
            if !in_space {
                markdown.push(' ');
            }
            in_space = true;
        } else {
            markdown.push(character);
            in_space = false;
        }
    }

    let escaped = parent != "div";
    if escaped {
        markdown = markdown
            .chars()
            .flat_map(|character| {
                let escape = matches!(character, '*' | '_' | '[' | ']' | '|' | '\\');
                escape.then_some('\\').into_iter().chain([character])
            })
            .collect();
    }

    if markdown.starts_with('#') {
        markdown.insert(0, '\\');
    }

    if markdown.chars().all(char::is_whitespace) && next.is_none_or(Node::is_block) {
        return String::new();
    }

    let markdown = markdown.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");

    if escaped {
        markdown
    } else {
        markdown.replace('|', "&#124;")
    }
}

fn paragraph(value: &str) -> String {
    let value =
        value.trim_end_matches(|character: char| character.is_whitespace() && !NO_BREAK_SPACES.contains(&character));
    let lines: Vec<String> = value.split('\n').map(escape_line_start).collect();
    let markdown = lines.join("\n");

    if markdown.trim().is_empty() {
        String::new()
    } else {
        format!("{}\n\n", markdown.trim_end())
    }
}

fn escape_line_start(line: &str) -> String {
    let trimmed = line.trim_start();
    let indent = &line[..line.len() - trimmed.len()];

    for marker in ["- ", "+ ", "= ", "--", "~~~"] {
        if trimmed.starts_with(marker) || trimmed == marker.trim_end() {
            return format!("{indent}\\{trimmed}");
        }
    }

    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        let after = &trimmed[digits..];
        if let Some(rest) = after.strip_prefix(['.', ')'])
            && (rest.is_empty() || rest.starts_with(' '))
        {
            return format!("{indent}{}\\{}", &trimmed[..digits], &trimmed[digits..]);
        }
    }

    line.to_owned()
}

fn emphasis(value: &str, style: &str, joins_previous: bool, joins_next: bool) -> String {
    let content_start = value.len() - value.trim_start().len();
    if content_start == value.len() {
        return value.to_owned();
    }

    let content_end = value.trim_end().len();
    let content = &value[content_start..content_end];
    let prefix = if content_start > 0 { " " } else { "" };
    let suffix = if content_end < value.len() { " " } else { "" };
    let open = if joins_previous { "" } else { style };
    let close = if joins_next { "" } else { style };

    format!("{prefix}{open}{content}{close}{suffix}")
}

fn unescape(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();

    while let Some(character) = characters.next() {
        if character == '\\'
            && let Some(next) = characters.peek()
            && matches!(next, '*' | '_' | '[' | ']' | '|' | '\\' | '#')
        {
            continue;
        }
        plain.push(character);
    }

    plain
}

fn is_autolink(href: &str) -> bool {
    let Some((scheme, rest)) = href.split_once(':') else {
        return false;
    };

    (2..=32).contains(&scheme.len())
        && scheme.starts_with(|character: char| character.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '+' | '.' | '-'))
        && !rest
            .chars()
            .any(|character| character == '<' || character == '>' || character <= ' ')
}

fn is_email(text: &str) -> bool {
    text.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !text.contains(char::is_whitespace)
    })
}

fn link(attributes: &[(String, String)], value: &str) -> String {
    let href = attribute(attributes, "href");
    let title = attribute(attributes, "title");
    let text = value.trim_matches(['\t', '\n', '\r', '\0', '\x0B']);

    if href.is_empty() {
        return format!("<a>{text}</a>");
    }

    let destination = if href.contains([' ', '(', ')']) {
        format!("<{href}>")
    } else {
        href.clone()
    };
    let plain = unescape(text);

    if !title.is_empty() {
        format!("[{text}]({destination} \"{title}\")")
    } else if plain == href && is_autolink(&href) {
        format!("<{href}>")
    } else if href == format!("mailto:{plain}") && is_email(&plain) && !plain.starts_with(['!', '?']) {
        format!("<{plain}>")
    } else {
        format!("[{text}]({destination})")
    }
}

fn image(attributes: &[(String, String)]) -> String {
    let source = attribute(attributes, "src");
    let alt = attribute(attributes, "alt").replace('[', "\\[").replace(']', "\\]");
    let title = attribute(attributes, "title");

    if title.is_empty() {
        format!("![{alt}]({source})")
    } else {
        format!(
            "![{alt}]({} \"{title}\")",
            if source.is_empty() { "<>" } else { &source }
        )
    }
}

fn backtick_run(code: &str) -> usize {
    let mut longest = 0;
    let mut current = 0;

    for character in code.chars() {
        if character == '`' {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }

    longest
}

fn code_span(code: &str) -> String {
    let code: String = code
        .chars()
        .filter(|character| !matches!(character, '\n' | '\r'))
        .collect();

    if code.is_empty() {
        return String::new();
    }

    let fence = "`".repeat(backtick_run(&code) + 1);
    let pad = if code.starts_with('`') || code.ends_with('`') {
        " "
    } else {
        ""
    };

    format!("{fence}{pad}{code}{pad}{fence}")
}

fn preformatted(children: &[Node]) -> String {
    let elements: Vec<&Node> = children
        .iter()
        .filter(|child| !matches!(child, Node::Text(text) if text.trim().is_empty()))
        .collect();
    let language = match elements.as_slice() {
        [Node::Element { tag, attributes, .. }] if tag == "code" => attribute(attributes, "class")
            .split_whitespace()
            .find_map(|class| class.strip_prefix("language-"))
            .unwrap_or_default()
            .replace('`', ""),
        _ => String::new(),
    };

    let code: String = children.iter().map(Node::text_content).collect();
    let code = code.strip_suffix('\n').unwrap_or(&code);
    let fence = "`".repeat((backtick_run(code) + 1).max(3));

    format!("{fence}{language}\n{code}\n{fence}\n\n")
}

fn list_item(siblings: &[Node], index: usize, node: &Node, value: &str, context: &Context<'_>) -> String {
    let position = siblings[..=index]
        .iter()
        .filter(|sibling| sibling.tag() == node.tag())
        .count();
    let level = context.list_depth.saturating_sub(1);
    let trimmed = value
        .trim_start()
        .trim_end_matches(|character: char| character.is_whitespace() && !NO_BREAK_SPACES.contains(&character));
    let mut item = trimmed.split('\n').collect::<Vec<_>>().join("\n    ").trim().to_owned();
    let prefix = if level > 0 && position == 1 { "\n" } else { "" };

    if context.parent == "ul" {
        return format!("{prefix}- {item}\n");
    }

    let number = match context.list_start {
        Some(start) => {
            let number = start + position as i64 - 1;
            if (0..=999_999_999).contains(&number) {
                number
            } else {
                position as i64
            }
        }
        None => position as i64,
    };
    let marker = format!("{number}. ");

    if marker.len() > 4 {
        item = item.replace("\n    ", &format!("\n{}", " ".repeat(marker.len())));
    }

    format!("{prefix}{marker}{item}\n")
}

fn blockquote(value: &str) -> String {
    let content = value
        .trim_start()
        .trim_end_matches(|character: char| character.is_whitespace() && !NO_BREAK_SPACES.contains(&character));
    let lines: Vec<&str> = content.lines().collect();
    let mut markdown = String::new();

    for (index, line) in lines.iter().enumerate() {
        markdown.push_str("> ");
        markdown.push_str(line);
        markdown.push('\n');
        if index + 1 == lines.len() {
            markdown.push('\n');
        }
    }

    markdown
}
