use std::collections::HashMap;

use serde_json::Value;

use super::template::{BlockReader, VideoEmbed, plain_text};
use super::{BlockType, BlockView};
use crate::localization::t;
use crate::models::{HasSlugs, Record, RecordType};
use crate::services::html_markdown::from_html;
use crate::services::record_collection_query;

pub struct BlockMarkdown<'a> {
    pub origin: &'a str,
    pub current: Option<&'a Record>,
}

fn join(parts: impl IntoIterator<Item = String>) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

impl BlockMarkdown<'_> {
    pub async fn render(&self, view: &BlockView) -> laravel::Result<String> {
        let block = BlockReader::new(view);
        let Some(block_type) = BlockType::from_value(&view.r#type) else {
            return Ok(String::new());
        };

        Ok(match block_type {
            BlockType::Hero => join([
                heading(&block, "heading", "##"),
                plain_text(&block.text("subheading")),
                self.ctas(&block, &["ctaPrimary", "ctaSecondary"]),
            ]),
            BlockType::TextImage => join([
                heading(&block, "heading", "##"),
                plain_text(&block.text("subheading")),
                prose(&block, "body"),
                self.image(&block, "image"),
                self.ctas(&block, &["ctaPrimary", "ctaSecondary"]),
            ]),
            BlockType::Location => self.location(&block).await,
            BlockType::Accordion => {
                let items = block.item_keys("items").into_iter().map(|key| {
                    join([
                        heading(&block, &format!("items.{key}.title"), "###"),
                        prose(&block, &format!("items.{key}.body")),
                    ])
                });
                join([heading(&block, "heading", "##")].into_iter().chain(items))
            }
            BlockType::Gallery => {
                let images = block
                    .item_keys("media")
                    .into_iter()
                    .map(|key| format!("media.{key}"))
                    .filter(|path| !block.is_video(path))
                    .map(|path| self.image(&block, &path));
                join([heading(&block, "heading", "##")].into_iter().chain(images))
            }
            BlockType::Video => self.video(&block).await,
            BlockType::Photo => {
                let mut image = self.image(&block, "image");
                if !image.is_empty()
                    && let Some(url) = block.cta_url("imageLink")
                {
                    image = format!("[{image}]({})", self.absolute(url));
                }
                join([heading(&block, "heading", "##"), prose(&block, "intro"), image])
            }
            BlockType::Testimonials => Self::testimonials(&block),
            BlockType::Sponsors => Self::sponsors(&block),
            BlockType::FeatureCards => {
                let cards = block.item_keys("items").into_iter().map(|key| {
                    join([
                        heading(&block, &format!("items.{key}.title"), "###"),
                        prose(&block, &format!("items.{key}.body")),
                        self.cta(&block, &format!("items.{key}.cta")),
                    ])
                });
                join(
                    [heading(&block, "heading", "##"), prose(&block, "intro")]
                        .into_iter()
                        .chain(cards),
                )
            }
            BlockType::Collection => self.collection(&block, &view.content).await?,
            BlockType::Search => heading(&block, "heading", "##"),
            BlockType::Buttons => block
                .item_keys("items")
                .iter()
                .filter_map(|key| {
                    let text = plain_text(&block.text(&format!("items.{key}.text")));
                    let url = block.cta_url(&format!("items.{key}"))?;
                    (!text.is_empty()).then(|| format!("- [{text}]({})", self.absolute(url)))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            BlockType::Audio => {
                let listen = match block.file_url("audio") {
                    Some(src) => format!("[{}]({})", t("Listen").await, self.absolute(src)),
                    None => String::new(),
                };
                join([heading(&block, "heading", "##"), prose(&block, "intro"), listen])
            }
            BlockType::Downloads => self.downloads(&block).await,
            BlockType::RichText => join([heading(&block, "heading", "##"), prose(&block, "body")]),
            BlockType::Code => {
                let code = block.plain("code").trim_end().to_owned();
                let language = block.plain("language");
                let language = if !language.is_empty()
                    && language
                        .chars()
                        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
                {
                    language
                } else {
                    String::new()
                };
                let fenced = if code.is_empty() {
                    String::new()
                } else {
                    format!("```{language}\n{code}\n```")
                };
                join([heading(&block, "heading", "##"), prose(&block, "intro"), fenced])
            }
            BlockType::Stats => {
                let lines = block
                    .item_keys("items")
                    .iter()
                    .filter_map(|key| {
                        let value = plain_text(&block.text(&format!("items.{key}.value")));
                        let label = plain_text(&block.text(&format!("items.{key}.label")));
                        if value.is_empty() && label.is_empty() {
                            return None;
                        }
                        let value = (!value.is_empty()).then(|| format!("**{value}**"));
                        let line = [value.unwrap_or_default(), label]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join(" ");
                        Some(format!("- {line}"))
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                join([heading(&block, "heading", "##"), prose(&block, "intro"), lines])
            }
            BlockType::Team => self.team(&block).await,
            BlockType::Pricing => {
                let plans = block.item_keys("items").into_iter().filter_map(|key| {
                    let path = |field: &str| format!("items.{key}.{field}");
                    let name = plain_text(&block.text(&path("name")));
                    if name.is_empty() {
                        return None;
                    }
                    let price = plain_text(&block.text(&path("price")));
                    let period = plain_text(&block.text(&path("period")));
                    Some(join([
                        format!("### {name}"),
                        if price.is_empty() {
                            String::new()
                        } else {
                            format!("**{price}** {period}").trim().to_owned()
                        },
                        prose(&block, &path("description")),
                        prose(&block, &path("features")),
                        self.cta(&block, &path("cta")),
                    ]))
                });
                join(
                    [heading(&block, "heading", "##"), prose(&block, "intro")]
                        .into_iter()
                        .chain(plans),
                )
            }
            BlockType::ContactForm => join([heading(&block, "heading", "##"), prose(&block, "description")]),
            BlockType::Newsletter | BlockType::Booking => {
                join([heading(&block, "heading", "##"), prose(&block, "intro")])
            }
            BlockType::Breadcrumb | BlockType::Spacer | BlockType::RecordNav | BlockType::Linked => String::new(),
            BlockType::Divider => "---".to_owned(),
        })
    }

    fn absolute(&self, url: String) -> String {
        if url.starts_with('/') {
            format!("{}{url}", self.origin)
        } else {
            url
        }
    }

    fn image(&self, block: &BlockReader, path: &str) -> String {
        match block.image_url(path, 1600, None) {
            Some(url) => format!("![{}]({})", plain_text(&block.image_alt(path)), self.absolute(url)),
            None => String::new(),
        }
    }

    fn cta(&self, block: &BlockReader, path: &str) -> String {
        let enabled = block
            .value(&format!("{path}.enabled"))
            .is_some_and(|enabled| crate::models::behaviours::truthy(&enabled));
        if !enabled {
            return String::new();
        }

        let text = plain_text(&block.text(&format!("{path}.text")));
        match block.cta_url(path) {
            Some(url) if !text.is_empty() => format!("[{text}]({})", self.absolute(url)),
            _ => String::new(),
        }
    }

    fn ctas(&self, block: &BlockReader, paths: &[&str]) -> String {
        paths
            .iter()
            .map(|path| self.cta(block, path))
            .filter(|link| !link.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    async fn location(&self, block: &BlockReader) -> String {
        let mut details = Vec::new();

        let address = plain_text(&block.text("address"));
        if !address.is_empty() {
            details.push(address);
        }

        let phone = block.plain("phone").trim().to_owned();
        if !phone.is_empty() {
            details.push(format!("**{}:** {phone}", t("Phone").await));
        }

        let email = block.plain("email").trim().to_owned();
        if !email.is_empty() {
            details.push(format!("**{}:** {email}", t("Email").await));
        }

        let map = block.plain("map").trim().to_owned();
        if map.starts_with("http") {
            details.push(format!("[{}]({map})", t("Map").await));
        }

        join([heading(block, "name", "##"), details.join("\n")])
    }

    async fn video(&self, block: &BlockReader) -> String {
        let link = match block.video_embed() {
            Some(embed) => {
                let url = match embed {
                    VideoEmbed::Native(src) => self.absolute(src),
                    VideoEmbed::Provider("youtube", id) => format!("https://www.youtube.com/watch?v={id}"),
                    VideoEmbed::Provider(_, id) => format!("https://vimeo.com/{id}"),
                };
                format!("[{}]({url})", t("Watch video").await)
            }
            None => String::new(),
        };

        join([heading(block, "heading", "##"), prose(block, "intro"), link])
    }

    fn testimonials(block: &BlockReader) -> String {
        let quotes = block.item_keys("items").into_iter().filter_map(|key| {
            let quote = plain_text(&block.text(&format!("items.{key}.quote")));
            if quote.is_empty() {
                return None;
            }
            let attribution = [
                plain_text(&block.text(&format!("items.{key}.author"))),
                plain_text(&block.text(&format!("items.{key}.role"))),
            ]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");

            Some(if attribution.is_empty() {
                format!("> {quote}")
            } else {
                format!("> {quote}\n>\n> — {attribution}")
            })
        });

        join(
            [heading(block, "heading", "##"), prose(block, "intro")]
                .into_iter()
                .chain(quotes),
        )
    }

    fn sponsors(block: &BlockReader) -> String {
        let lines = block
            .item_keys("items")
            .iter()
            .filter_map(|key| {
                let name = plain_text(&block.text(&format!("items.{key}.name")));
                if name.is_empty() {
                    return None;
                }
                let link = block.plain(&format!("items.{key}.link")).trim().to_owned();
                Some(if link.is_empty() {
                    format!("- {name}")
                } else {
                    format!("- [{name}]({link})")
                })
            })
            .collect::<Vec<_>>()
            .join("\n");

        join([heading(block, "heading", "##"), prose(block, "intro"), lines])
    }

    async fn downloads(&self, block: &BlockReader) -> String {
        let fallback = t("Download").await;
        let lines = block
            .item_keys("files")
            .iter()
            .filter_map(|key| {
                let url = block.file_url(&format!("files.{key}"))?;
                let caption = block.plain(&format!("files.{key}.metadata.caption"));
                let name = if caption.is_empty() || caption == "0" {
                    block
                        .value(&format!("files.{key}.filename"))
                        .map_or_else(|| fallback.clone(), |filename| crate::blocks::scalar_string(&filename))
                } else {
                    caption
                };
                Some(format!("- [{}]({})", plain_text(&name), self.absolute(url)))
            })
            .collect::<Vec<_>>()
            .join("\n");

        join([heading(block, "heading", "##"), prose(block, "intro"), lines])
    }

    async fn team(&self, block: &BlockReader) -> String {
        let website = t("Website").await;
        let members = block.item_keys("items").into_iter().filter_map(|key| {
            let path = |field: &str| format!("items.{key}.{field}");
            let name = plain_text(&block.text(&path("name")));
            if name.is_empty() {
                return None;
            }

            let social = |platform: &str| {
                block
                    .value(&path("socials"))
                    .filter(Value::is_object)
                    .and_then(|_| block.value(&path(&format!("socials.{platform}"))))
                    .map(|value| crate::blocks::scalar_string(&value).trim().to_owned())
                    .unwrap_or_default()
            };
            let mut links = Vec::new();
            let email = social("email");
            if !email.is_empty() {
                links.push(email);
            }
            for (platform, label) in [
                ("website", website.as_str()),
                ("linkedin", "LinkedIn"),
                ("x", "X"),
                ("instagram", "Instagram"),
            ] {
                let url = social(platform);
                if !url.is_empty() {
                    links.push(format!("[{label}]({url})"));
                }
            }

            let role = plain_text(&block.text(&path("role")));
            Some(join([
                format!("### {name}"),
                if role.is_empty() {
                    String::new()
                } else {
                    format!("*{role}*")
                },
                prose(block, &path("bio")),
                links.join(" · "),
            ]))
        });

        join(
            [heading(block, "heading", "##"), prose(block, "intro")]
                .into_iter()
                .chain(members),
        )
    }

    async fn collection(&self, block: &BlockReader, content: &Value) -> laravel::Result<String> {
        let mut types: HashMap<i64, Option<RecordType>> = HashMap::new();
        let mut lines = Vec::new();

        for record in record_collection_query::resolve(content, self.current).await? {
            if record.slug().await?.is_empty() {
                continue;
            }

            if let std::collections::hash_map::Entry::Vacant(entry) = types.entry(record.record_type_id) {
                entry.insert(
                    RecordType::query()
                        .filter(RecordType::id.eq(record.record_type_id))
                        .first()
                        .await?,
                );
            }

            let heading = record.display_heading().await?;
            let excerpt = record.display_excerpt(160).await?;
            let suffix = if excerpt.is_empty() {
                String::new()
            } else {
                format!(": {excerpt}")
            };

            lines.push(match types.get(&record.record_type_id).and_then(Option::as_ref) {
                Some(record_type) if record_type.has_detail_page => {
                    format!(
                        "- [{heading}]({}){suffix}",
                        self.absolute(record.url(record_type).await?)
                    )
                }
                _ => format!("- {heading}{suffix}"),
            });
        }

        Ok(join([
            heading(block, "heading", "##"),
            lines.join("\n"),
            self.cta(block, "button"),
        ]))
    }
}

fn heading(block: &BlockReader, path: &str, level: &str) -> String {
    let text = plain_text(&block.text(path));

    if text.is_empty() {
        String::new()
    } else {
        format!("{level} {text}")
    }
}

fn prose(block: &BlockReader, path: &str) -> String {
    from_html(&block.text(path))
}
