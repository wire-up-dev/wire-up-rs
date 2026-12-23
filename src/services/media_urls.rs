use serde::Serialize;
use serde_json::Value;

use crate::blocks::template::srcset;
use crate::models::behaviours::image_format_for;
use crate::models::{ImageRequest, Media, Mediable};
use crate::services::image_service::scaled_size;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ImageSize {
    pub width: u32,
    pub height: u32,
}

impl ImageSize {
    pub fn of(media: &Media) -> Option<Self> {
        match (media.width, media.height) {
            (Some(width), Some(height)) if width > 0 && height > 0 => Some(Self { width, height }),
            _ => None,
        }
    }

    pub fn shown(self, crop: Option<(i64, i64)>, width: Option<i64>, height: Option<i64>) -> Self {
        let side = |cropped: i64, whole: u32| u32::try_from(cropped).map_or(whole, |cropped| cropped.min(whole));
        let (cropped_width, cropped_height) = match crop {
            Some((crop_width, crop_height)) if crop_width > 0 && crop_height > 0 => {
                (side(crop_width, self.width), side(crop_height, self.height))
            }
            _ => (self.width, self.height),
        };
        let (width, height) = scaled_size(cropped_width, cropped_height, width, height);

        Self { width, height }
    }
}

pub fn media_image_size(item: &Mediable, width: i64) -> Option<ImageSize> {
    let crop = item.crop.as_ref().and_then(|crop| crop.get("default"));
    let number = |key: &str| crop.and_then(|crop| crop.get(key)).map_or(0, whole);

    ImageSize::of(&item.media).map(|size| size.shown(Some((number("crop_w"), number("crop_h"))), Some(width), None))
}

pub fn image_url(options: &str, source: &str) -> String {
    ImageRequest {
        source: source.to_owned(),
        options: options.to_owned(),
    }
    .url()
}

pub fn media_image_url(item: &Mediable, width: i64) -> String {
    let crop = item.crop.as_ref().and_then(|crop| crop.get("default"));
    let number = |key: &str| crop.and_then(|crop| crop.get(key)).map_or(0, whole);
    let mut options = vec![
        format!("w={width}"),
        "q=80".to_owned(),
        format!("fm={}", image_format_for(&item.media.source)),
    ];

    if number("crop_w") > 0 && number("crop_h") > 0 {
        options.push(format!(
            "crop={}-{}-{}-{}",
            number("crop_w"),
            number("crop_h"),
            number("crop_x"),
            number("crop_y")
        ));
    }

    image_url(&options.join(","), &item.media.source)
}

pub fn media_image_srcset(item: &Mediable, widths: &[i64]) -> String {
    let crop_width = item
        .crop
        .as_ref()
        .and_then(|crop| crop.pointer("/default/crop_w"))
        .map(whole)
        .filter(|width| *width > 0);
    let max_width = crop_width.or_else(|| item.media.width.map(i64::from));

    srcset(widths, |width| media_image_url(item, width), max_width)
}

fn whole(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .unwrap_or_else(|| number.as_f64().map_or(0, |number| number as i64)),
        Value::String(text) => text.trim().parse::<f64>().map_or(0, |number| number as i64),
        _ => 0,
    }
}
