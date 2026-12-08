use serde_json::Value;

use crate::blocks::template::srcset;
use crate::models::behaviours::image_format_for;
use crate::models::{ImageRequest, Mediable};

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
