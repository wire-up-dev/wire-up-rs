use serde::Serialize;

use crate::services::site_settings::{FontChoice, SiteSettings};
use crate::services::{font_metrics, site_fonts};
use crate::theme::{self, Palette};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ThemeHead {
    pub css: String,
    pub font_faces: String,
    pub google_fonts_url: Option<String>,
    pub dark_mode: bool,
    pub custom_css: String,
}

pub fn head(settings: &SiteSettings) -> ThemeHead {
    let mut font_faces = String::new();
    let mut remote = Vec::new();
    let mut matched = Vec::new();

    for family in font_families(settings) {
        match site_fonts::local_rules(&family) {
            Some(rules) => {
                font_faces.push_str(&rules);
                if let Some(fallback) = site_fonts::fallback_rules(&family) {
                    font_faces.push_str(&fallback);
                    matched.push(family);
                }
            }
            None => remote.push(family),
        }
    }

    ThemeHead {
        css: css_with_fallbacks(settings, &matched),
        font_faces,
        google_fonts_url: (!remote.is_empty()).then(|| google_stylesheet(&remote)),
        dark_mode: !settings.dark_theme_colors().is_empty(),
        custom_css: settings.custom_css(),
    }
}

pub fn for_style_tag(css: &str) -> String {
    css.replace('<', "\\3C ")
}

pub fn css(settings: &SiteSettings) -> String {
    css_with_fallbacks(settings, &[])
}

fn font_stack(font: FontChoice, matched: &[String]) -> String {
    if !matched.contains(&font.google) {
        return font.stack;
    }

    let names = font_metrics::fallback_names(&font.google, theme::generic_family(&font.google))
        .iter()
        .map(|name| format!(", \"{name}\""))
        .collect::<String>();

    font.stack.replacen(',', &format!("{names},"), 1)
}

fn css_with_fallbacks(settings: &SiteSettings, matched: &[String]) -> String {
    let palette = Some(settings.theme_colors())
        .filter(|palette| !palette.is_empty())
        .unwrap_or_else(theme::default_palette);

    let mut root = color_declarations(&palette);
    let accent = accent_declarations(&palette);
    root.extend(accent.iter().cloned());

    let radius = theme::value(&theme::RADII, &settings.setting_or("radius", theme::DEFAULT_RADIUS)).unwrap_or_default();
    if !radius.is_empty() {
        root.push(format!("--wire-radius:{radius}"));
        for size in ["sm", "md", "lg", "xl"] {
            root.push(format!("--radius-{size}:{radius}"));
        }
    }

    let button_radius = theme::value(
        &theme::BUTTON_RADII,
        &settings.setting_or("button_radius", theme::DEFAULT_BUTTON_RADIUS),
    )
    .unwrap_or_default();
    root.push(format!(
        "--wire-btn-radius:{}",
        if button_radius.is_empty() {
            "var(--wire-radius)"
        } else {
            button_radius
        }
    ));

    let border_width = theme::value(
        &theme::BORDER_WIDTHS,
        &settings.setting_or("border_width", theme::DEFAULT_BORDER_WIDTH),
    )
    .unwrap_or_default();
    if !border_width.is_empty() {
        root.push(format!("--wire-border-width:{border_width}"));
    }

    let heading_stack = font_stack(settings.font_for("heading"), matched);
    let body_stack = font_stack(settings.font_for("body"), matched);
    if !heading_stack.is_empty() {
        root.push(format!("--wire-heading-font:{heading_stack}"));
    }
    if !body_stack.is_empty() {
        root.push(format!("--wire-body-font:{body_stack}"));
        root.push(format!("--font-sans:{body_stack}"));
    }

    let container_key = settings.setting_or("container", theme::DEFAULT_CONTAINER);
    let container = if container_key == "custom" {
        let width = settings
            .pixel_setting(
                "container_width",
                theme::CONTAINER_WIDTH_MIN,
                theme::CONTAINER_WIDTH_MAX,
            )
            .unwrap_or(theme::DEFAULT_CONTAINER_WIDTH);
        format!("{width}px")
    } else {
        theme::value(&theme::CONTAINERS, &container_key)
            .unwrap_or_default()
            .to_owned()
    };
    if !container.is_empty() {
        root.push(format!("--wire-container:{container}"));
    }

    let gutter = settings.pixel_setting("gutter", theme::GUTTER_MIN, theme::GUTTER_MAX);
    root.push(format!(
        "--wire-gutter:{}",
        gutter.map_or_else(|| "1.5rem".to_owned(), |gutter| format!("{gutter}px"))
    ));
    let full_gutter = if container_key == "full" {
        match settings.block_spacing().as_str() {
            "small" => "3rem",
            "large" => "5rem",
            _ => "4rem",
        }
    } else {
        ""
    };

    let sizes = [
        (
            "--wire-heading-size",
            &theme::HEADING_SIZES[..],
            "heading_size",
            theme::DEFAULT_HEADING_SIZE,
        ),
        (
            "--wire-body-size",
            &theme::BODY_SIZES[..],
            "body_size",
            theme::DEFAULT_BODY_SIZE,
        ),
        (
            "--wire-body-leading",
            &theme::BODY_LEADINGS[..],
            "body_leading",
            theme::DEFAULT_BODY_LEADING,
        ),
        (
            "--wire-list-indent",
            &theme::LIST_INDENTS[..],
            "list_indent",
            theme::DEFAULT_LIST_INDENT,
        ),
    ];
    for (variable, table, key, default) in sizes {
        let size = theme::value(table, &settings.setting_or(key, default)).unwrap_or_default();
        if !size.is_empty() {
            root.push(format!("{variable}:{size}"));
        }
    }

    if let Some(height) = settings.header_height() {
        root.push(format!("--wire-header-height:{height}px"));
    }
    if let Some(height) = settings.header_logo_height() {
        root.push(format!("--wire-logo-height:{height}px"));
    }

    let mut css = format!(":root{{{}}}", root.join(";"));
    if !accent.is_empty() {
        css.push_str(&format!(".dark{{{}}}", accent.join(";")));
    }

    let dark_palette = settings.dark_theme_colors();
    if !dark_palette.is_empty() {
        let mut dark = color_declarations(&dark_palette);
        dark.extend(accent_declarations(&dark_palette));
        let dark = dark.join(";");
        css.push_str(&format!(":root.dark{{{dark}}}"));
        css.push_str(&format!(
            "@media(prefers-color-scheme:dark){{:root:where(:not(.light)){{{dark}}}}}"
        ));
    }

    if !full_gutter.is_empty() {
        css.push_str(&format!(
            "@media(min-width:768px){{:root{{--wire-gutter:{full_gutter}}}}}"
        ));
    }

    css
}

pub fn font_families(settings: &SiteSettings) -> Vec<String> {
    let mut families: Vec<String> = Vec::new();

    for slot in ["heading", "body"] {
        let key = settings.setting_or(&format!("{slot}_font"), "");
        if key.is_empty() {
            continue;
        }

        let family = if key == "custom" {
            settings.custom_font(slot)
        } else {
            theme::font(&key).map_or_else(String::new, |font| font.google.to_owned())
        };

        if !family.is_empty() && !families.contains(&family) {
            families.push(family);
        }
    }

    families
}

pub fn google_stylesheet(families: &[String]) -> String {
    let params = families
        .iter()
        .map(|family| format!("family={}:wght@400;500;600;700", family.replace(' ', "+")))
        .collect::<Vec<_>>()
        .join("&");

    format!("https://fonts.googleapis.com/css2?{params}&display=swap")
}

fn color_declarations(palette: &Palette) -> Vec<String> {
    let mut declarations: Vec<String> = palette
        .iter()
        .filter(|(_, hex)| !hex.is_empty())
        .map(|(slot, hex)| {
            let name = match slot.as_str() {
                "background" => "body-bg".to_owned(),
                "text" => "body-text".to_owned(),
                other => other.replace('_', "-"),
            };
            format!("--wire-{name}:{hex}")
        })
        .collect();

    if theme::slot(palette, "heading").unwrap_or_default().is_empty() {
        declarations.push("--wire-heading:var(--wire-body-text)".to_owned());
    }

    declarations
}

fn accent_declarations(palette: &Palette) -> Vec<String> {
    let accent = theme::slot(palette, "accent").or_else(|| theme::slot(palette, "primary_bg"));

    match (accent, theme::slot(palette, "primary_text")) {
        (Some(accent), Some(primary_text)) => vec![
            format!("--color-accent:{accent}"),
            format!("--color-accent-content:{accent}"),
            format!("--color-accent-foreground:{primary_text}"),
        ],
        _ => Vec::new(),
    }
}
