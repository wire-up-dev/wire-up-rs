use laravel::view::minijinja::value::{Kwargs, Value, ValueKind};
use laravel::view::minijinja::{Environment, Error};

use super::{color, heading};
use crate::localization;
use crate::models::behaviours::{ImageRequest, image_format_for, strip_tags};
use crate::services::block_html_sanitizer;
use crate::services::media_urls::ImageSize;
use crate::services::menu_resolver::MENU_ICONS;
use crate::services::site_settings::SOCIAL_PLATFORMS;
use crate::services::text_slug;

pub fn register(env: &mut Environment<'static>) {
    env.add_function("text", text);
    env.add_function("plain", plain);
    env.add_function("field", field);
    env.add_function("items", items);
    env.add_function("image_url", image_url);
    env.add_function("image_srcset", image_srcset);
    env.add_function("image_size", image_size);
    env.add_function("image_alt", image_alt);
    env.add_function("is_video", is_video);
    env.add_function("poster_url", poster_url);
    env.add_function("file_url", file_url);
    env.add_function("cta_url", cta_url);
    env.add_function("cta_new_tab", cta_new_tab);
    env.add_function("pan_name", pan_name);
    env.add_function("heading", heading_html);
    env.add_function("heading_level", heading_level);
    env.add_function("safe_color", safe_color);
    env.add_function("color_style", color_style);
    env.add_function("flag", flag);
    env.add_function("number", number);
    env.add_function("whole_number", whole_number);
    env.add_function("choice", choice);
    env.add_function("video_player", video_player);
    env.add_function("location_map", location_map);
    env.add_function("team_socials", team_socials);
    env.add_function("code_language", code_language);
    env.add_function("group_by", group_by);
    env.add_function("safe_url", safe_url);
    env.add_function("menu_icon", menu_icon);
    env.add_filter("strip_tags", strip_tags_filter);
    env.add_filter("file_size", file_size);
    env.add_filter("number_format", number_format);
}

fn lookup(value: &Value, path: &str) -> Option<Value> {
    let mut current = value.clone();

    for segment in path.split('.') {
        current = match current.kind() {
            ValueKind::Map => current.get_item(&Value::from(segment)).ok()?,
            ValueKind::Seq => current.get_item_by_index(segment.parse().ok()?).ok()?,
            _ => return None,
        };

        if current.is_undefined() {
            return None;
        }
    }

    Some(current)
}

fn content(block: &Value) -> Value {
    block.get_attr("content").unwrap_or_default()
}

fn attribute(block: &Value, name: &str) -> String {
    block
        .get_attr(name)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub fn scalar(value: &Value) -> Option<String> {
    match value.kind() {
        ValueKind::String => value.as_str().map(str::to_owned),
        ValueKind::Bool => Some(if value.is_true() { "1".to_owned() } else { String::new() }),
        ValueKind::Number => Some(match value.as_i64() {
            Some(integer) => integer.to_string(),
            None => f64::try_from(value.clone()).map_or_else(|_| value.to_string(), |number| number.to_string()),
        }),
        _ => None,
    }
}

fn php_int(value: &Value) -> i64 {
    match value.kind() {
        ValueKind::Number => value
            .as_i64()
            .unwrap_or_else(|| f64::try_from(value.clone()).map_or(0, |number| number as i64)),
        ValueKind::Bool => i64::from(value.is_true()),
        ValueKind::String => leading_number(value.as_str().unwrap_or_default()).map_or(0, |number| number as i64),
        ValueKind::Seq | ValueKind::Map => i64::from(value.len().unwrap_or(0) > 0),
        _ => 0,
    }
}

fn leading_number(text: &str) -> Option<f64> {
    let text = text.trim_start();
    let mut end = 0;
    let mut seen_digit = false;
    let mut seen_dot = false;

    for (index, character) in text.char_indices() {
        match character {
            '+' | '-' if index == 0 => {}
            '0'..='9' => seen_digit = true,
            '.' if !seen_dot => seen_dot = true,
            _ => break,
        }
        end = index + character.len_utf8();
    }

    seen_digit.then(|| text[..end].parse().ok()).flatten()
}

fn numeric(value: &Value) -> Option<f64> {
    match value.kind() {
        ValueKind::Number => f64::try_from(value.clone()).ok(),
        ValueKind::String => {
            let text = value.as_str().unwrap_or_default();
            let trimmed = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
            let trimmed = trimmed.trim_end_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
            if trimmed.is_empty() || trimmed.starts_with(['x', 'X']) {
                return None;
            }
            trimmed.parse::<f64>().ok().filter(|number| number.is_finite())
        }
        _ => None,
    }
}

fn is_truthy(value: &Value) -> bool {
    match value.kind() {
        ValueKind::String => {
            let text = value.as_str().unwrap_or_default();
            !text.is_empty() && text != "0"
        }
        _ => value.is_true(),
    }
}

fn text(block: Value, path: String) -> String {
    let content = content(&block);
    let locale = attribute(&block, "locale");
    let fallback = attribute(&block, "fallback_locale");

    [locale, fallback]
        .iter()
        .filter_map(|code| lookup(&content, &format!("{path}.{code}")).as_ref().and_then(scalar))
        .find(|text| !localization::is_blank(text))
        .unwrap_or_default()
}

fn plain(block: Value, path: String, default: Option<String>) -> String {
    let default = default.unwrap_or_default();

    lookup(&content(&block), &path)
        .as_ref()
        .and_then(scalar)
        .unwrap_or(default)
}

fn field(block: Value, path: String) -> Value {
    lookup(&content(&block), &path)
        .filter(|value| !value.is_undefined())
        .unwrap_or(Value::from(()))
}

fn items(block: Value, path: String) -> Vec<Value> {
    let Some(list) = lookup(&content(&block), &path) else {
        return Vec::new();
    };

    match list.kind() {
        ValueKind::Seq => list
            .try_iter()
            .map(|iter| {
                iter.enumerate()
                    .map(|(index, item)| Value::from(vec![Value::from(index.to_string()), item]))
                    .collect()
            })
            .unwrap_or_default(),
        ValueKind::Map => list
            .try_iter()
            .map(|iter| {
                iter.map(|key| {
                    let item = list.get_item(&key).unwrap_or_default();
                    Value::from(vec![Value::from(scalar(&key).unwrap_or_default()), item])
                })
                .collect()
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

struct ImageParams {
    width: Option<i64>,
    height: Option<i64>,
    quality: Option<i64>,
    format: Option<String>,
    crop: String,
}

impl ImageParams {
    fn from(options: &Kwargs) -> Result<Self, Error> {
        Ok(Self {
            width: options.get("w")?,
            height: options.get("h")?,
            quality: options.get("q")?,
            format: options.get("fm")?,
            crop: options
                .get::<Option<String>>("crop")?
                .unwrap_or_else(|| "default".to_owned()),
        })
    }
}

fn image_source(image: &Value) -> Option<String> {
    if image.kind() != ValueKind::Map {
        return None;
    }

    let source = image.get_attr("source").ok().as_ref().and_then(scalar)?;

    (!source.is_empty() && source != "0").then_some(source)
}

fn build_image_url(image: &Value, params: &ImageParams) -> Option<String> {
    let source = image_source(image)?;
    let crop = lookup(image, &format!("crop.{}", params.crop)).filter(|crop| crop.kind() == ValueKind::Map);
    let dimension = |key: &str| {
        crop.as_ref()
            .and_then(|crop| lookup(crop, key))
            .map_or(0, |value| php_int(&value))
    };

    let mut options = vec![
        format!("w={}", params.width.unwrap_or(1200)),
        format!("q={}", params.quality.unwrap_or(80)),
        format!(
            "fm={}",
            params
                .format
                .clone()
                .unwrap_or_else(|| image_format_for(&source).to_owned())
        ),
    ];

    if let Some(height) = params.height {
        options.push(format!("h={height}"));
    }

    if dimension("crop_w") > 0 && dimension("crop_h") > 0 {
        options.push(format!(
            "crop={}-{}-{}-{}",
            dimension("crop_w"),
            dimension("crop_h"),
            dimension("crop_x"),
            dimension("crop_y")
        ));
    }

    Some(
        ImageRequest {
            source,
            options: options.join(","),
        }
        .url(),
    )
}

fn image_url(block: Value, path: String, options: Kwargs) -> Result<Value, Error> {
    let params = ImageParams::from(&options)?;
    options.assert_all_used()?;
    let image = lookup(&content(&block), &path).unwrap_or_default();

    Ok(build_image_url(&image, &params).map_or(Value::from(()), Value::from))
}

pub fn srcset(widths: &[i64], url: impl Fn(i64) -> String, max_width: Option<i64>) -> String {
    let mut widths = widths.to_vec();
    widths.sort_unstable();

    if let (Some(max_width), Some(&largest)) = (max_width, widths.last())
        && max_width > 0
        && max_width < largest
    {
        widths.retain(|width| *width < max_width);
        widths.push(max_width);
    }

    let mut seen = Vec::new();
    widths
        .into_iter()
        .filter(|width| {
            let fresh = !seen.contains(width);
            seen.push(*width);
            fresh
        })
        .map(|width| format!("{} {width}w", url(width)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn image_srcset(block: Value, path: String, widths: Vec<i64>, options: Kwargs) -> Result<Value, Error> {
    let params = ImageParams::from(&options)?;
    options.assert_all_used()?;
    let image = lookup(&content(&block), &path).unwrap_or_default();

    if image_source(&image).is_none() {
        return Ok(Value::from(()));
    }

    let crop_width = lookup(&image, &format!("crop.{}.crop_w", params.crop)).and_then(|value| numeric(&value));
    let max_width = match crop_width {
        Some(width) if width > 0.0 => Some(width as i64),
        _ => image
            .get_attr("width")
            .ok()
            .and_then(|value| numeric(&value))
            .map(|width| width as i64),
    };
    let base_width = params
        .width
        .unwrap_or_else(|| widths.iter().copied().max().unwrap_or(0));

    Ok(Value::from(srcset(
        &widths,
        |width| {
            let sized = ImageParams {
                width: Some(width),
                height: params.height.map(|height| {
                    if base_width == 0 {
                        0
                    } else {
                        ((height * width) as f64 / base_width as f64).round() as i64
                    }
                }),
                quality: params.quality,
                format: params.format.clone(),
                crop: params.crop.clone(),
            };
            build_image_url(&image, &sized).unwrap_or_default()
        },
        max_width,
    )))
}

fn image_size(block: Value, path: String, options: Kwargs) -> Result<Value, Error> {
    let params = ImageParams::from(&options)?;
    options.assert_all_used()?;
    let image = lookup(&content(&block), &path).unwrap_or_default();
    let number = |value: &Value, key: &str| lookup(value, key).map_or(0, |value| php_int(&value));
    let stored = image_source(&image)
        .and_then(|source| block.get_attr("sizes").ok()?.get_item(&Value::from(source)).ok())
        .map(|size| (number(&size, "width"), number(&size, "height")));

    Ok(match stored {
        Some((width, height)) if width > 0 && height > 0 => {
            let crop = |key: &str| number(&image, &format!("crop.{}.{key}", params.crop));
            let size = ImageSize {
                width: u32::try_from(width).unwrap_or(u32::MAX),
                height: u32::try_from(height).unwrap_or(u32::MAX),
            };

            Value::from_serialize(size.shown(Some((crop("crop_w"), crop("crop_h"))), params.width, params.height))
        }
        _ => Value::from(()),
    })
}

fn image_alt(block: Value, path: String) -> String {
    let Some(image) = lookup(&content(&block), &path).filter(|image| image.kind() == ValueKind::Map) else {
        return String::new();
    };

    let caption = lookup(&image, "metadata.caption")
        .as_ref()
        .and_then(scalar)
        .unwrap_or_default();
    if !caption.is_empty() {
        return caption;
    }

    if let Some(metadata) = lookup(&image, "metadata").filter(|metadata| metadata.kind() == ValueKind::Map)
        && let Some(alt) = lookup(&metadata, "alt")
    {
        return scalar(&alt).unwrap_or_default();
    }

    let source = image
        .get_attr("source")
        .ok()
        .as_ref()
        .and_then(scalar)
        .unwrap_or_default();
    let library_alt = block
        .get_attr("alts")
        .ok()
        .and_then(|alts| alts.get_item(&Value::from(source.as_str())).ok())
        .filter(|alt| !alt.is_undefined() && !alt.is_none());

    match library_alt {
        Some(alt) => scalar(&alt).unwrap_or_default(),
        None => image
            .get_attr("alt_text")
            .ok()
            .as_ref()
            .and_then(scalar)
            .unwrap_or_default(),
    }
}

fn is_video(block: Value, path: String) -> bool {
    lookup(&content(&block), &format!("{path}.mime_type"))
        .as_ref()
        .and_then(scalar)
        .is_some_and(|mime| mime.starts_with("video/"))
}

fn poster_url(block: Value, path: String, options: Kwargs) -> Result<Value, Error> {
    let params = ImageParams::from(&options)?;
    options.assert_all_used()?;

    Ok(poster_url_for(&block, &path, params).map_or(Value::from(()), Value::from))
}

fn poster_url_for(block: &Value, path: &str, params: ImageParams) -> Option<String> {
    if !is_video(block.clone(), path.to_owned()) {
        let image = lookup(&content(block), path).unwrap_or_default();
        return build_image_url(&image, &params);
    }

    let thumbnail = lookup(&content(block), &format!("{path}.thumbnail"))
        .and_then(|thumbnail| thumbnail.as_str().map(str::to_owned))
        .unwrap_or_default();

    if thumbnail.is_empty() {
        return None;
    }

    let options = format!(
        "w={},h={},q={},fm={}",
        params.width.unwrap_or(1200),
        params.height.unwrap_or(800),
        params.quality.unwrap_or(80),
        params.format.unwrap_or_else(|| image_format_for(&thumbnail).to_owned())
    );

    Some(
        ImageRequest {
            source: thumbnail,
            options,
        }
        .url(),
    )
}

pub fn media_url(source: &str) -> String {
    format!("/storage/{source}")
}

fn file_url_for(block: &Value, path: &str) -> Option<String> {
    let source = lookup(&content(block), &format!("{path}.source"))?.as_str()?.to_owned();

    if source.is_empty() {
        return None;
    }

    let private = block
        .get_attr("private_sources")
        .ok()
        .and_then(|sources| {
            sources
                .try_iter()
                .ok()
                .map(|mut iter| iter.any(|item| item.as_str() == Some(source.as_str())))
        })
        .unwrap_or(false);

    (!private).then(|| media_url(&source))
}

fn file_url(block: Value, path: String) -> Value {
    file_url_for(&block, &path).map_or(Value::from(()), Value::from)
}

fn cta_url_for(block: &Value, path: &str) -> Option<String> {
    let link = lookup(&content(block), &format!("{path}.link")).filter(|link| link.kind() == ValueKind::Map)?;
    let value = link
        .get_attr("value")
        .ok()
        .as_ref()
        .and_then(scalar)
        .unwrap_or_default();
    let value = value.trim();

    if value.is_empty() {
        return None;
    }

    let kind = link
        .get_attr("type")
        .ok()
        .filter(|kind| !kind.is_undefined() && !kind.is_none())
        .and_then(|kind| scalar(&kind))
        .unwrap_or_else(|| "url".to_owned());

    match kind.as_str() {
        "anchor" => Some(format!("#{}", value.trim_start_matches('#'))),
        "page" => block
            .get_attr("links")
            .ok()
            .and_then(|links| links.get_item(&Value::from(value)).ok())
            .and_then(|url| url.as_str().map(str::to_owned)),
        _ => Some(block_html_sanitizer::safe_url(value)).filter(|url| !url.is_empty()),
    }
}

fn cta_url(block: Value, path: String) -> Value {
    cta_url_for(&block, &path).map_or(Value::from(()), Value::from)
}

fn pan_name(text: String) -> String {
    let name = text_slug::slug(&strip_tags(&text));

    name.chars()
        .take(64)
        .collect::<String>()
        .trim_end_matches('-')
        .to_owned()
}

fn cta_new_tab(block: Value, path: String) -> bool {
    let content = content(&block);

    lookup(&content, &format!("{path}.link.type"))
        .and_then(|kind| kind.as_str().map(str::to_owned))
        .as_deref()
        == Some("url")
        && lookup(&content, &format!("{path}.link.newTab")).is_some_and(|tab| is_truthy(&tab))
}

fn heading_html(html: String, level: Option<String>) -> Value {
    Value::from_safe_string(heading::html(&html, level.as_deref().unwrap_or("h2")))
}

fn heading_level(value: Value, default: Option<String>) -> String {
    heading::level(value.as_str(), default.as_deref().unwrap_or("h2")).to_owned()
}

fn to_json(value: &Value) -> Option<serde_json::Value> {
    serde_json::to_value(value).ok()
}

fn safe_color(value: Value, default: Option<String>) -> String {
    color::safe(to_json(&value).as_ref(), default.as_deref().unwrap_or_default())
}

fn color_style(declarations: Vec<Vec<Value>>) -> String {
    let pairs: Vec<(String, Option<serde_json::Value>)> = declarations
        .iter()
        .filter_map(|pair| {
            let property = pair.first()?.as_str()?.to_owned();
            Some((property, pair.get(1).and_then(to_json)))
        })
        .collect();

    color::style(
        &pairs
            .iter()
            .map(|(property, value)| (property.as_str(), value.as_ref()))
            .collect::<Vec<_>>(),
    )
}

fn present(value: &Value) -> bool {
    !value.is_undefined() && !value.is_none()
}

fn flag(value: Value, default: Option<bool>) -> bool {
    if present(&value) {
        is_truthy(&value)
    } else {
        default.unwrap_or(false)
    }
}

fn number(value: Value, default: Option<i64>) -> i64 {
    if present(&value) {
        php_int(&value)
    } else {
        default.unwrap_or(0)
    }
}

fn whole_number(value: Value, min: i64, max: i64) -> Value {
    if !present(&value) || numeric(&value).is_none() {
        return Value::from(());
    }

    let number = php_int(&value);

    if (min..=max).contains(&number) {
        Value::from(number)
    } else {
        Value::from(())
    }
}

fn choice(value: Value, allowed: Vec<Value>, default: Value) -> Value {
    if present(&value) && allowed.contains(&value) {
        value
    } else {
        default
    }
}

pub fn parse_video_url(url: &str) -> Option<(&'static str, String)> {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    let id_from = |start: usize, valid: fn(char) -> bool, exact: Option<usize>| -> Option<String> {
        let id: String = url[start..].chars().take_while(|character| valid(*character)).collect();
        match exact {
            Some(length) if id.chars().count() >= length => Some(id.chars().take(length).collect()),
            Some(_) => None,
            None => (!id.is_empty()).then_some(id),
        }
    };
    let youtube_char = |character: char| character.is_ascii_alphanumeric() || character == '_' || character == '-';

    for (offset, _) in lower.match_indices("youtube.com/") {
        let rest = &lower[offset + "youtube.com/".len()..];
        let base = offset + "youtube.com/".len();
        let mut candidates = Vec::new();

        if let Some(query) = rest.strip_prefix("watch?") {
            let query_start = base + "watch?".len();
            if query.starts_with("v=") {
                candidates.push(query_start + 2);
            }
            for (position, _) in query.match_indices("&v=") {
                candidates.push(query_start + position + 3);
            }
        }
        for prefix in ["embed/", "shorts/", "live/"] {
            if rest.starts_with(prefix) {
                candidates.push(base + prefix.len());
            }
        }

        if let Some(id) = candidates
            .into_iter()
            .find_map(|start| id_from(start, youtube_char, Some(11)))
        {
            return Some(("youtube", id));
        }
    }

    for (offset, _) in lower.match_indices("youtu.be/") {
        if let Some(id) = id_from(offset + "youtu.be/".len(), youtube_char, Some(11)) {
            return Some(("youtube", id));
        }
    }

    for (offset, _) in lower.match_indices("vimeo.com/") {
        let base = offset + "vimeo.com/".len();
        let rest = &lower[base..];
        let mut starts = vec![base];

        if rest.starts_with("video/") {
            starts.insert(0, base + "video/".len());
        }
        if let Some(channel) = rest.strip_prefix("channels/")
            && let Some(slash) = channel.find('/')
            && slash > 0
        {
            starts.insert(0, base + "channels/".len() + slash + 1);
        }
        if let Some(group) = rest.strip_prefix("groups/")
            && let Some(slash) = group.find('/')
            && slash > 0
            && group[slash + 1..].starts_with("videos/")
        {
            starts.insert(0, base + "groups/".len() + slash + 1 + "videos/".len());
        }

        if let Some(id) = starts
            .into_iter()
            .find_map(|start| id_from(start, |character| character.is_ascii_digit(), None))
        {
            return Some(("vimeo", id));
        }
    }

    None
}

fn query(params: &[(&str, String)]) -> String {
    params
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&")
}

fn custom_aspect(text: &str) -> Option<(u32, u32)> {
    let (left, right) = text.trim().split_once([':', '/'])?;
    let parse = |part: &str| {
        let part = part.trim();
        (!part.is_empty() && part.len() <= 5 && part.chars().all(|character| character.is_ascii_digit()))
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };

    Some((parse(left)?, parse(right)?))
}

pub enum VideoEmbed {
    Native(String),
    Provider(&'static str, String),
}

fn video_embed(block: &Value) -> Option<VideoEmbed> {
    let content = content(block);
    let source = lookup(&content, "source")
        .as_ref()
        .and_then(scalar)
        .filter(|source| !source.is_empty());

    if source.as_deref().unwrap_or("upload") == "upload" {
        return file_url_for(block, "video").map(VideoEmbed::Native);
    }

    let url = lookup(&content, "url")
        .as_ref()
        .and_then(scalar)
        .unwrap_or_default()
        .trim()
        .to_owned();

    if url.is_empty() {
        None
    } else if let Some((provider, id)) = parse_video_url(&url) {
        Some(VideoEmbed::Provider(provider, id))
    } else {
        Some(VideoEmbed::Native(url))
    }
}

fn video_player(block: Value) -> Value {
    let content = content(&block);
    let get = |key: &str| lookup(&content, key).unwrap_or_default();
    let autoplay = flag(get("autoplay"), Some(false));
    let looped = flag(get("loop"), Some(false));
    let muted = autoplay || flag(get("muted"), Some(false));
    let controls = flag(get("controls"), Some(true));
    let aspect = choice(
        get("aspect"),
        ["auto", "16:9", "9:16", "4:3", "custom"].map(Value::from).to_vec(),
        Value::from("16:9"),
    )
    .as_str()
    .unwrap_or("16:9")
    .to_owned();

    let ratio = match aspect.as_str() {
        "auto" => {
            let width = php_int(&get("video").get_attr("width").unwrap_or_default());
            let height = php_int(&get("video").get_attr("height").unwrap_or_default());
            (width > 0 && height > 0).then_some((width, height))
        }
        "custom" => custom_aspect(&plain(block.clone(), "customAspect".to_owned(), None))
            .filter(|(width, height)| *width > 0 && *height > 0)
            .map(|(width, height)| (i64::from(width), i64::from(height))),
        _ => None,
    };
    let aspect_class = match (ratio, aspect.as_str()) {
        (Some((width, height)), _) => {
            if height > width {
                "mx-auto w-full max-w-sm"
            } else {
                ""
            }
        }
        (None, "9:16") => "aspect-[9/16] mx-auto w-full max-w-sm",
        (None, "4:3") => "aspect-[4/3]",
        _ => "aspect-video",
    };

    let embed = match video_embed(&block) {
        None => None,
        Some(VideoEmbed::Native(src)) => Some(("native", src)),
        Some(VideoEmbed::Provider(provider, id)) => {
            let mut params: Vec<(&str, String)> = Vec::new();
            if provider == "youtube" {
                params.extend([
                    ("rel", "0".into()),
                    ("modestbranding", "1".into()),
                    ("playsinline", "1".into()),
                ]);
                if autoplay {
                    params.push(("autoplay", "1".into()));
                }
                if muted {
                    params.push(("mute", "1".into()));
                }
                if looped {
                    params.push(("loop", "1".into()));
                    params.push(("playlist", id.clone()));
                }
                if !controls {
                    params.push(("controls", "0".into()));
                }
                Some((
                    "iframe",
                    format!("https://www.youtube-nocookie.com/embed/{id}?{}", query(&params)),
                ))
            } else {
                params.push(("dnt", "1".into()));
                if autoplay {
                    params.push(("autoplay", "1".into()));
                }
                if muted {
                    params.push(("muted", "1".into()));
                }
                if looped {
                    params.push(("loop", "1".into()));
                }
                if !controls {
                    params.push(("controls", "0".into()));
                }
                Some((
                    "iframe",
                    format!("https://player.vimeo.com/video/{id}?{}", query(&params)),
                ))
            }
        }
    };

    let Some((kind, src)) = embed else {
        return Value::from(());
    };

    Value::from_serialize(serde_json::json!({
        "kind": kind,
        "src": src,
        "autoplay": autoplay,
        "loop": looped,
        "muted": muted,
        "controls": controls,
        "aspect_class": aspect_class,
        "aspect_style": ratio.map(|(width, height)| format!("aspect-ratio: {width} / {height}")),
    }))
}

pub fn urlencode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());

    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => encoded.push(byte as char),
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }

    encoded
}

pub fn plain_text(html: &str) -> String {
    use laravel::str::Str;

    strip_tags(&super::types::block_breaks_to_spaces(html))
        .replace('\u{00A0}', " ")
        .squish()
}

fn location_map(block: Value) -> Value {
    let raw = plain(block.clone(), "map".to_owned(), None).trim().to_owned();
    let is_url = raw.starts_with("http");
    let maps_key = attribute(&block, "maps_key");
    let src = if is_url {
        raw.clone()
    } else if !maps_key.is_empty() {
        format!(
            "https://www.google.com/maps/embed/v1/place?key={}&q={}",
            urlencode(&maps_key),
            urlencode(&raw)
        )
    } else {
        format!("https://www.google.com/maps?q={}&output=embed", urlencode(&raw))
    };
    let directions_query = if is_url {
        plain_text(&text(block.clone(), "address".to_owned()))
    } else {
        raw.clone()
    };
    let phone = plain(block, "phone".to_owned(), None).trim().to_owned();

    Value::from_serialize(serde_json::json!({
        "raw": raw,
        "src": src,
        "directions_url": (!directions_query.is_empty())
            .then(|| format!("https://www.google.com/maps/search/?api=1&query={}", urlencode(&directions_query))),
        "phone_href": phone.chars().filter(|character| character.is_ascii_digit() || *character == '+').collect::<String>(),
    }))
}

fn team_socials(item: Value) -> Vec<Value> {
    let Some(socials) = lookup(&item, "socials").filter(|socials| socials.kind() == ValueKind::Map) else {
        return Vec::new();
    };
    let url_for = |key: &str| {
        socials
            .get_item(&Value::from(key))
            .ok()
            .filter(|url| matches!(url.kind(), ValueKind::String | ValueKind::Number | ValueKind::Bool))
            .and_then(|url| scalar(&url))
            .map(|url| url.trim().to_owned())
            .filter(|url| !url.is_empty())
    };

    let mut links = Vec::new();
    if let Some(email) = url_for("email") {
        links.push(serde_json::json!({ "kind": "icon", "name": "envelope", "href": format!("mailto:{email}"), "label": "Email" }));
    }
    if let Some(website) = url_for("website") {
        links.push(serde_json::json!({ "kind": "icon", "name": "globe-alt", "href": website, "label": "Website" }));
    }
    for platform in SOCIAL_PLATFORMS {
        if let Some(url) = url_for(platform) {
            let icon = if platform == "x" { "x-twitter" } else { platform };
            let mut label = platform.to_owned();
            label[..1].make_ascii_uppercase();
            links.push(serde_json::json!({
                "kind": "mask",
                "src": format!("/images/socials/{icon}-solid.svg"),
                "href": url,
                "label": label,
            }));
        }
    }

    links.into_iter().map(Value::from_serialize).collect()
}

fn code_language(value: String) -> String {
    if !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
    {
        value
    } else {
        "plaintext".to_owned()
    }
}

fn group_by(list: Vec<Value>, key: String) -> Vec<Value> {
    let mut groups: Vec<(Value, Vec<Value>)> = Vec::new();

    for item in list {
        let group = item.get_attr(&key).unwrap_or_default();
        match groups.iter_mut().find(|(existing, _)| *existing == group) {
            Some((_, members)) => members.push(item),
            None => groups.push((group, vec![item])),
        }
    }

    groups
        .into_iter()
        .map(|(group, members)| Value::from(vec![group, Value::from(members)]))
        .collect()
}

fn safe_url(value: String) -> String {
    block_html_sanitizer::safe_url(&value)
}

fn menu_icon(value: Value) -> String {
    value
        .as_str()
        .filter(|name| MENU_ICONS.contains(name))
        .map(str::to_owned)
        .unwrap_or_default()
}

fn strip_tags_filter(value: String) -> String {
    strip_tags(&value)
}

fn file_size(bytes: Value) -> String {
    let mut size = numeric(&bytes).unwrap_or(0.0);
    let units = ["B", "KB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB"];
    let mut unit = 0;

    while size / 1024.0 > 0.9 && unit < units.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }

    let formatted = format!("{size:.1}");
    let (whole, fraction) = formatted.split_once('.').unwrap_or((&formatted, "0"));

    format!("{}.{fraction} {}", group_digits(whole), units[unit])
}

fn group_digits(whole: &str) -> String {
    let digits: Vec<char> = whole.chars().collect();
    let mut grouped = String::new();
    for (index, digit) in digits.iter().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(*digit);
    }

    grouped
}

fn number_format(value: Value) -> String {
    let rounded = numeric(&value).unwrap_or(0.0).round();
    let whole = format!("{}", rounded.abs());

    format!("{}{}", if rounded < 0.0 { "-" } else { "" }, group_digits(&whole))
}

pub struct BlockReader {
    block: Value,
}

impl BlockReader {
    pub fn new(view: &super::BlockView) -> Self {
        Self {
            block: Value::from_serialize(view),
        }
    }

    pub fn text(&self, path: &str) -> String {
        text(self.block.clone(), path.to_owned())
    }

    pub fn plain(&self, path: &str) -> String {
        plain(self.block.clone(), path.to_owned(), None)
    }

    pub fn value(&self, path: &str) -> Option<serde_json::Value> {
        lookup(&content(&self.block), path).and_then(|value| to_json(&value))
    }

    pub fn item_keys(&self, path: &str) -> Vec<String> {
        items(self.block.clone(), path.to_owned())
            .into_iter()
            .filter_map(|pair| {
                let key = pair.get_item_by_index(0).ok()?;
                let item = pair.get_item_by_index(1).ok()?;
                (item.kind() == ValueKind::Map).then(|| scalar(&key).unwrap_or_default())
            })
            .collect()
    }

    fn params(width: i64, height: Option<i64>) -> ImageParams {
        ImageParams {
            width: Some(width),
            height,
            quality: None,
            format: None,
            crop: "default".to_owned(),
        }
    }

    pub fn image_url(&self, path: &str, width: i64, height: Option<i64>) -> Option<String> {
        let image = lookup(&content(&self.block), path).unwrap_or_default();

        build_image_url(&image, &Self::params(width, height))
    }

    pub fn image_alt(&self, path: &str) -> String {
        image_alt(self.block.clone(), path.to_owned())
    }

    pub fn is_video(&self, path: &str) -> bool {
        is_video(self.block.clone(), path.to_owned())
    }

    pub fn poster_url(&self, path: &str, width: i64) -> Option<String> {
        poster_url_for(&self.block, path, Self::params(width, None))
    }

    pub fn file_url(&self, path: &str) -> Option<String> {
        file_url_for(&self.block, path)
    }

    pub fn cta_url(&self, path: &str) -> Option<String> {
        cta_url_for(&self.block, path)
    }

    pub fn video_embed(&self) -> Option<VideoEmbed> {
        video_embed(&self.block)
    }
}
