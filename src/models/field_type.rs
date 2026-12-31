use serde_json::{Map, Value};

pub type Field = Map<String, Value>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldType {
    Text,
    Textarea,
    RichText,
    Number,
    Money,
    Date,
    Datetime,
    Boolean,
    Select,
    Photo,
    Video,
    Audio,
    Document,
    MediaGallery,
    Url,
    Email,
    Color,
    Tags,
    MultiSelect,
    Relationship,
}

impl FieldType {
    pub const ALL: [Self; 20] = [
        Self::Text,
        Self::Textarea,
        Self::RichText,
        Self::Number,
        Self::Money,
        Self::Date,
        Self::Datetime,
        Self::Boolean,
        Self::Select,
        Self::Photo,
        Self::Video,
        Self::Audio,
        Self::Document,
        Self::MediaGallery,
        Self::Url,
        Self::Email,
        Self::Color,
        Self::Tags,
        Self::MultiSelect,
        Self::Relationship,
    ];

    pub const fn value(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Textarea => "textarea",
            Self::RichText => "rich-text",
            Self::Number => "number",
            Self::Money => "money",
            Self::Date => "date",
            Self::Datetime => "datetime",
            Self::Boolean => "boolean",
            Self::Select => "select",
            Self::Photo => "photo",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Document => "document",
            Self::MediaGallery => "media-gallery",
            Self::Url => "url",
            Self::Email => "email",
            Self::Color => "color",
            Self::Tags => "tags",
            Self::MultiSelect => "multi-select",
            Self::Relationship => "relationship",
        }
    }

    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|field_type| field_type.value() == value)
    }

    pub const fn accepts_media(self) -> &'static [&'static str] {
        match self {
            Self::Photo => &["image"],
            Self::Video => &["video"],
            Self::Audio => &["audio"],
            Self::Document => &["document"],
            Self::MediaGallery => &["image", "video"],
            _ => &[],
        }
    }

    pub const fn is_media(self) -> bool {
        !self.accepts_media().is_empty()
    }

    pub const fn is_filterable(self) -> bool {
        matches!(self, Self::Boolean | Self::Select | Self::MultiSelect)
    }

    pub const fn is_list(self) -> bool {
        matches!(self, Self::Tags | Self::MultiSelect | Self::Relationship)
    }

    pub const fn can_be_translated(self) -> bool {
        !matches!(
            self,
            Self::Email | Self::Color | Self::Tags | Self::MultiSelect | Self::Relationship
        )
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Textarea => "Text area",
            Self::RichText => "Rich text",
            Self::Number => "Number",
            Self::Money => "Money",
            Self::Date => "Date",
            Self::Datetime => "Date & time",
            Self::Boolean => "Toggle",
            Self::Select => "Dropdown",
            Self::Photo => "Photo",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Document => "Document",
            Self::MediaGallery => "Media gallery",
            Self::Url => "Link",
            Self::Email => "Email",
            Self::Color => "Color",
            Self::Tags => "Tags",
            Self::MultiSelect => "Multiple choice",
            Self::Relationship => "Linked records",
        }
    }

    pub const fn group(self) -> &'static str {
        match self {
            Self::Text | Self::Textarea | Self::RichText | Self::Url | Self::Email => "Text",
            Self::Number | Self::Money | Self::Date | Self::Datetime => "Numbers and dates",
            Self::Photo | Self::Video | Self::Audio | Self::Document | Self::MediaGallery => "Media",
            Self::Boolean | Self::Select | Self::MultiSelect | Self::Tags | Self::Color | Self::Relationship => {
                "Choices and links"
            }
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Text => "bars-3-bottom-left",
            Self::Textarea => "bars-4",
            Self::RichText => "document-text",
            Self::Number => "hashtag",
            Self::Money => "banknotes",
            Self::Date => "calendar",
            Self::Datetime => "clock",
            Self::Boolean => "check-circle",
            Self::Select => "chevron-up-down",
            Self::Photo => "photo",
            Self::Video => "video-camera",
            Self::Audio => "speaker-wave",
            Self::Document => "document",
            Self::MediaGallery => "squares-2x2",
            Self::Url => "link",
            Self::Email => "envelope",
            Self::Color => "swatch",
            Self::Tags => "tag",
            Self::MultiSelect => "list-bullet",
            Self::Relationship => "arrows-right-left",
        }
    }

    pub const fn is_translatable_by_default(self) -> bool {
        matches!(self, Self::Text | Self::Textarea | Self::RichText | Self::Select)
    }

    pub const fn default_placement(self) -> FieldPlacement {
        match self {
            Self::Textarea | Self::RichText | Self::Video | Self::Audio | Self::MediaGallery | Self::Relationship => {
                FieldPlacement::Main
            }
            _ => FieldPlacement::Sidebar,
        }
    }

    pub const fn supports_options(self) -> bool {
        matches!(self, Self::Select | Self::MultiSelect)
    }

    pub const fn is_compact(self) -> bool {
        matches!(
            self,
            Self::Text
                | Self::Number
                | Self::Money
                | Self::Date
                | Self::Datetime
                | Self::Select
                | Self::Boolean
                | Self::Email
                | Self::Color
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldPlacement {
    Main,
    Sidebar,
    Hidden,
}

impl FieldPlacement {
    pub const ALL: [Self; 3] = [Self::Main, Self::Sidebar, Self::Hidden];

    pub const fn value(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Sidebar => "sidebar",
            Self::Hidden => "hidden",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::Sidebar => "Sidebar",
            Self::Hidden => "Hidden",
        }
    }

    pub fn from_value(value: &str) -> Option<Self> {
        match value {
            "main" => Some(Self::Main),
            "sidebar" => Some(Self::Sidebar),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }
}

pub fn field_key(field: &Field) -> String {
    field.get("key").map(field_string).unwrap_or_default()
}

pub fn field_type(field: &Field) -> Option<FieldType> {
    field
        .get("type")
        .map(field_string)
        .and_then(|value| FieldType::from_value(&value))
}

pub fn is_translatable(field: &Field) -> bool {
    field.get("translatable").is_some_and(crate::models::behaviours::truthy)
}

fn field_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(true) => "1".to_owned(),
        _ => String::new(),
    }
}
