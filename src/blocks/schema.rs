use serde_json::{Map, Value, json};

use super::template::{BlockReader, VideoEmbed, plain_text};
use super::{BlockType, BlockView};

const CURRENCY_SYMBOLS: [(&str, &str); 4] = [("$", "USD"), ("€", "EUR"), ("£", "GBP"), ("¥", "JPY")];

pub struct BlockSchema<'a> {
    pub page_name: &'a str,
    pub org_id: &'a str,
    pub fallback_image: Option<&'a str>,
    pub origin: &'a str,
}

impl BlockSchema<'_> {
    pub fn nodes(&self, view: &BlockView) -> Vec<Value> {
        let block = BlockReader::new(view);

        match BlockType::from_value(&view.r#type) {
            Some(BlockType::Location) => self.location(&block),
            Some(BlockType::Team) => self.team(&block),
            Some(BlockType::Pricing) => Self::pricing(&block),
            Some(BlockType::Video) => self.video(&block, &view.created_at),
            Some(BlockType::Audio) => self.audio(&block),
            Some(BlockType::Gallery) => self.gallery(&block),
            _ => Vec::new(),
        }
    }

    fn absolute(&self, url: String) -> String {
        if url.starts_with('/') {
            format!("{}{url}", self.origin)
        } else {
            url
        }
    }

    fn named(&self, block: &BlockReader, path: &str) -> String {
        let name = plain_text(&block.text(path));

        if name.is_empty() {
            self.page_name.to_owned()
        } else {
            name
        }
    }

    fn location(&self, block: &BlockReader) -> Vec<Value> {
        let address = plain_text(&block.text("address"));
        let phone = block.plain("phone").trim().to_owned();
        let email = block.plain("email").trim().to_owned();

        if address.is_empty() && phone.is_empty() && email.is_empty() {
            return Vec::new();
        }

        let mut node = node("LocalBusiness");
        node.insert("name".into(), self.named(block, "name").into());
        insert_present(&mut node, "address", address);
        insert_present(&mut node, "telephone", phone);
        insert_present(&mut node, "email", email);

        let map = block.plain("map").trim().to_owned();
        if map.starts_with("http") {
            node.insert("hasMap".into(), map.into());
        }

        vec![Value::Object(node)]
    }

    fn team(&self, block: &BlockReader) -> Vec<Value> {
        let mut nodes = Vec::new();

        for key in block.item_keys("items") {
            let path = |field: &str| format!("items.{key}.{field}");
            let name = plain_text(&block.text(&path("name")));

            if name.is_empty() {
                continue;
            }

            let mut person = node("Person");
            person.insert("name".into(), name.into());
            person.insert("worksFor".into(), json!({ "@id": self.org_id }));
            insert_present(&mut person, "jobTitle", plain_text(&block.text(&path("role"))));
            insert_present(&mut person, "description", plain_text(&block.text(&path("bio"))));

            if let Some(photo) = block.image_url(&path("photo"), 400, Some(400)) {
                person.insert("image".into(), self.absolute(photo).into());
            }

            insert_present(
                &mut person,
                "email",
                block.plain(&path("socials.email")).trim().to_owned(),
            );

            let same_as: Vec<Value> = ["website", "linkedin", "x", "instagram"]
                .iter()
                .map(|social| block.plain(&path(&format!("socials.{social}"))).trim().to_owned())
                .filter(|url| !url.is_empty())
                .map(Value::from)
                .collect();
            if !same_as.is_empty() {
                person.insert("sameAs".into(), same_as.into());
            }

            nodes.push(Value::Object(person));
        }

        nodes
    }

    fn pricing(block: &BlockReader) -> Vec<Value> {
        let mut nodes = Vec::new();

        for key in block.item_keys("items") {
            let path = |field: &str| format!("items.{key}.{field}");
            let name = plain_text(&block.text(&path("name")));

            if name.is_empty() {
                continue;
            }

            let mut offer = node("Offer");
            offer.insert("name".into(), name.into());
            insert_present(&mut offer, "description", plain_text(&block.text(&path("description"))));

            if let Some((price, currency)) = parse_price(&block.text(&path("price"))) {
                offer.insert("price".into(), price.into());
                offer.insert("priceCurrency".into(), currency.into());
            }

            nodes.push(Value::Object(offer));
        }

        nodes
    }

    fn video(&self, block: &BlockReader, created_at: &str) -> Vec<Value> {
        let Some(embed) = block.video_embed() else {
            return Vec::new();
        };

        let thumbnail = block
            .image_url("poster", 1280, None)
            .or_else(|| block.poster_url("video", 1280))
            .map(|url| self.absolute(url))
            .or_else(|| self.fallback_image.map(str::to_owned));

        let Some(thumbnail) = thumbnail else {
            return Vec::new();
        };

        let mut node = node("VideoObject");
        node.insert("name".into(), self.named(block, "heading").into());
        node.insert("thumbnailUrl".into(), thumbnail.into());
        node.insert("uploadDate".into(), created_at.into());
        insert_present(&mut node, "description", plain_text(&block.text("intro")));

        match embed {
            VideoEmbed::Native(src) => {
                node.insert("contentUrl".into(), self.absolute(src).into());
            }
            VideoEmbed::Provider(provider, id) => {
                let url = if provider == "youtube" {
                    format!("https://www.youtube.com/embed/{id}")
                } else {
                    format!("https://player.vimeo.com/video/{id}")
                };
                node.insert("embedUrl".into(), url.into());
            }
        }

        vec![Value::Object(node)]
    }

    fn audio(&self, block: &BlockReader) -> Vec<Value> {
        let Some(src) = block.file_url("audio") else {
            return Vec::new();
        };

        let mut node = node("AudioObject");
        node.insert("name".into(), self.named(block, "heading").into());
        node.insert("contentUrl".into(), self.absolute(src).into());
        insert_present(&mut node, "description", plain_text(&block.text("intro")));

        vec![Value::Object(node)]
    }

    fn gallery(&self, block: &BlockReader) -> Vec<Value> {
        let mut nodes = Vec::new();

        for key in block.item_keys("media") {
            let path = format!("media.{key}");

            if block.is_video(&path) {
                continue;
            }

            let Some(url) = block.image_url(&path, 1600, None) else {
                continue;
            };

            let mut node = node("ImageObject");
            node.insert("contentUrl".into(), self.absolute(url).into());
            insert_present(&mut node, "name", block.image_alt(&path));
            insert_present(
                &mut node,
                "caption",
                block.plain(&format!("{path}.metadata.caption")).trim().to_owned(),
            );

            nodes.push(Value::Object(node));
        }

        nodes
    }
}

fn node(kind: &str) -> Map<String, Value> {
    Map::from_iter([("@type".to_owned(), Value::from(kind))])
}

fn insert_present(node: &mut Map<String, Value>, key: &str, value: String) {
    if !value.is_empty() {
        node.insert(key.to_owned(), value.into());
    }
}

pub fn parse_price(raw: &str) -> Option<(String, &'static str)> {
    let currency = CURRENCY_SYMBOLS
        .iter()
        .find(|(symbol, _)| raw.contains(symbol))
        .map(|(_, code)| *code)?;

    let characters: Vec<char> = raw.chars().collect();
    let mut normalized = String::with_capacity(raw.len());

    for (index, character) in characters.iter().enumerate() {
        let thousands = *character == ','
            && characters
                .get(index + 1..index + 4)
                .is_some_and(|digits| digits.iter().all(char::is_ascii_digit))
            && characters.get(index + 4).is_none_or(|after| !after.is_ascii_digit());

        if !thousands {
            normalized.push(*character);
        }
    }

    let start = normalized.find(|character: char| character.is_ascii_digit())?;
    let rest = &normalized[start..];
    let whole = rest.chars().take_while(char::is_ascii_digit).count();
    let fraction = rest[whole..]
        .strip_prefix('.')
        .map(|after| after.chars().take_while(char::is_ascii_digit).count())
        .filter(|digits| *digits > 0)
        .map_or(0, |digits| digits + 1);

    Some((rest[..whole + fraction].to_owned(), currency))
}
