pub const SAMPLE: &str = "The quick brown fox jumps over the lazy dog and builds useful websites for people near you";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    pub line_gap: f64,
}

struct Local {
    suffix: &'static str,
    regular: (&'static [&'static str], f64),
    bold: (&'static [&'static str], f64),
}

const SANS_SERIF: [Local; 2] = [
    Local {
        suffix: "Fallback",
        regular: (&["Arial", "ArialMT", "Liberation Sans", "LiberationSans"], 0.45149),
        bold: (
            &[
                "Arial Bold",
                "Arial-BoldMT",
                "Liberation Sans Bold",
                "LiberationSans-Bold",
            ],
            0.48835,
        ),
    },
    Local {
        suffix: "Fallback Android",
        regular: (&["Roboto", "Roboto-Regular"], 0.45141),
        bold: (&["Roboto Bold", "Roboto-Bold"], 0.45769),
    },
];

const SERIF: [Local; 2] = [
    Local {
        suffix: "Fallback",
        regular: (
            &[
                "Times New Roman",
                "TimesNewRomanPSMT",
                "Liberation Serif",
                "LiberationSerif",
            ],
            0.41225,
        ),
        bold: (
            &[
                "Times New Roman Bold",
                "TimesNewRomanPS-BoldMT",
                "Liberation Serif Bold",
                "LiberationSerif-Bold",
            ],
            0.43585,
        ),
    },
    Local {
        suffix: "Fallback Android",
        regular: (&["Noto Serif", "NotoSerif-Regular", "NotoSerif"], 0.48892),
        bold: (&["Noto Serif Bold", "NotoSerif-Bold"], 0.51746),
    },
];

fn locals(generic: &str) -> &'static [Local] {
    match generic {
        "sans-serif" => &SANS_SERIF,
        "serif" => &SERIF,
        _ => &[],
    }
}

pub fn has_fallback(generic: &str) -> bool {
    !locals(generic).is_empty()
}

pub fn fallback_names(family: &str, generic: &str) -> Vec<String> {
    locals(generic)
        .iter()
        .map(|local| format!("{family} {}", local.suffix))
        .collect()
}

pub fn fallback_rules(family: &str, generic: &str, regular: Option<Metrics>, bold: Option<Metrics>) -> String {
    let rule = |suffix: &str, weight: &str, (names, width): (&[&str], f64), real: Metrics| {
        let scale = real.width / width;
        let sources = names
            .iter()
            .map(|name| format!("local(\"{name}\")"))
            .collect::<Vec<_>>()
            .join(",");
        let percent = |value: f64| format!("{:.2}%", value * 100.0);

        format!(
            "@font-face{{font-family:\"{family} {suffix}\";font-weight:{weight};src:{sources};size-adjust:{};ascent-override:{};descent-override:{};line-gap-override:{}}}",
            percent(scale),
            percent(real.ascent / scale),
            percent(real.descent / scale),
            percent(real.line_gap / scale),
        )
    };

    locals(generic)
        .iter()
        .flat_map(|local| {
            [
                regular.map(|real| rule(local.suffix, "400 500", local.regular, real)),
                bold.map(|real| rule(local.suffix, "600 700", local.bold, real)),
            ]
        })
        .flatten()
        .collect()
}

struct Table<'a>(&'a [u8]);

impl<'a> Table<'a> {
    fn unsigned(&self, offset: usize) -> Option<u16> {
        let bytes = self.0.get(offset..offset.checked_add(2)?)?;

        Some(u16::from_be_bytes(bytes.try_into().ok()?))
    }

    fn signed(&self, offset: usize) -> Option<i16> {
        self.unsigned(offset).map(u16::cast_signed)
    }

    fn long(&self, offset: usize) -> Option<usize> {
        let bytes = self.0.get(offset..offset.checked_add(4)?)?;

        usize::try_from(u32::from_be_bytes(bytes.try_into().ok()?)).ok()
    }

    fn from(&self, offset: usize) -> Option<Table<'a>> {
        self.0.get(offset..).map(Table)
    }
}

fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<Table<'a>> {
    let directory = Table(font);

    (0..usize::from(directory.unsigned(4)?))
        .map(|index| 12 + index * 16)
        .find(|record| font.get(*record..record + 4) == Some(tag.as_slice()))
        .and_then(|record| directory.from(directory.long(record + 8)?))
}

fn glyph(map: &Table<'_>, character: u16) -> Option<u16> {
    let segments = usize::from(map.unsigned(6)?) / 2;

    for index in 0..segments {
        if character > map.unsigned(14 + index * 2)? {
            continue;
        }

        let start = map.unsigned(16 + (segments + index) * 2)?;
        let delta = map.unsigned(16 + (segments * 2 + index) * 2)?;
        let position = 16 + (segments * 3 + index) * 2;
        let range = usize::from(map.unsigned(position)?);
        if character < start {
            return None;
        }
        if range == 0 {
            return Some(character.wrapping_add(delta));
        }

        return map
            .unsigned(position + range + usize::from(character - start) * 2)
            .filter(|glyph| *glyph != 0)
            .map(|glyph| glyph.wrapping_add(delta));
    }

    None
}

pub fn read(font: &[u8]) -> Option<Metrics> {
    let units = f64::from(table(font, b"head")?.unsigned(18)?);
    let header = table(font, b"hhea")?;
    let widths = table(font, b"hmtx")?;
    let last = header.unsigned(34)?.checked_sub(1)?;
    let maps = table(font, b"cmap")?;
    let map = (0..usize::from(maps.unsigned(2)?))
        .filter_map(|index| maps.from(maps.long(4 + index * 8 + 4)?))
        .find(|map| map.unsigned(0) == Some(4))?;

    let mut total = 0.0;
    for character in SAMPLE.encode_utf16() {
        let index = usize::from(glyph(&map, character)?.min(last));
        total += f64::from(widths.unsigned(index * 4)?);
    }

    let metrics = Metrics {
        width: total / units / SAMPLE.len() as f64,
        ascent: f64::from(header.signed(4)?) / units,
        descent: f64::from(header.signed(6)?).abs() / units,
        line_gap: f64::from(header.signed(8)?).max(0.0) / units,
    };

    (units > 0.0 && (0.1..2.0).contains(&metrics.width) && (0.1..4.0).contains(&metrics.ascent)).then_some(metrics)
}
