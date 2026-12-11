use serde::{Deserialize, Serialize};

use crate::services::bookings::site_url;
use crate::services::site_settings::SiteSettings;

pub const WIRE_UP_LOGO_PATH: &str = "/mail/wire-up-logo.png";

pub const WIRE_UP_LOGO: &[u8] = include_bytes!("../../resources/images/wire-up-mail-logo.png");

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MailFrame {
    pub name: String,
    pub url: String,
    pub logo: Option<String>,
    pub logo_height: u32,
    pub year: i16,
}

pub async fn current() -> MailFrame {
    let url = site_url();
    let year = laravel::now().year();
    let Ok(settings) = SiteSettings::current().await else {
        return MailFrame {
            name: laravel::config().app.name.clone(),
            logo: Some(format!("{url}{WIRE_UP_LOGO_PATH}")),
            logo_height: 32,
            url,
            year,
        };
    };

    let (logo, logo_height) = match settings
        .get("logo_header")
        .and_then(|logo| logo.get("source"))
        .and_then(|source| source.as_str())
    {
        None | Some("") => (Some(format!("{url}{WIRE_UP_LOGO_PATH}")), 32),
        Some(source) if source.to_lowercase().ends_with(".svg") => (None, 0),
        Some(_) => match settings.logo_url("logo_header", "default", 100) {
            Some(logo) => (Some(absolute(&url, logo.url())), 50),
            None => (None, 0),
        },
    };

    MailFrame {
        name: settings.brand_name(),
        url,
        logo,
        logo_height,
        year,
    }
}

fn absolute(origin: &str, url: String) -> String {
    if url.starts_with('/') {
        format!("{origin}{url}")
    } else {
        url
    }
}

pub fn with_frame(data: &serde_json::Value, frame: &MailFrame) -> serde_json::Value {
    let mut data = data.clone();
    if let Some(fields) = data.as_object_mut() {
        fields.insert("frame".to_owned(), serde_json::to_value(frame).unwrap_or_default());
    }

    data
}
