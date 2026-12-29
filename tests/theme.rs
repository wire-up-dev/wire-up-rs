use app::models::behaviours::ImageRequest;
use app::services::settings::SettingsMap;
use app::services::site_settings::{FontChoice, SiteSettings};
use app::services::theme_css;
use app::theme::{self, PRESETS, SLOTS};
use laravel::prelude::*;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn site(entries: Value) -> SiteSettings {
    SiteSettings::from_map(
        entries
            .as_object()
            .cloned()
            .unwrap()
            .into_iter()
            .collect::<SettingsMap>(),
    )
}

fn css(entries: Value) -> String {
    theme_css::css(&site(entries))
}

fn luminance(hex: &str) -> f64 {
    let channel = |index: usize| {
        let value = f64::from(u8::from_str_radix(&hex[index..index + 2], 16).unwrap()) / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };

    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

fn contrast(first: &str, second: &str) -> f64 {
    let (first, second) = (luminance(first), luminance(second));

    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

fn hex(colors: &[(&str, &str)], slot: &str) -> &'static str {
    let palette = theme::palette(colors);
    let value = theme::slot(&palette, slot).unwrap().to_owned();

    Box::leak(value.into_boxed_str())
}

#[test]
fn every_preset_covers_the_required_slots_with_six_digit_hex() {
    assert_eq!(PRESETS.len(), 10);

    for preset in &PRESETS {
        for colors in [preset.colors, preset.colors_dark] {
            for slot in SLOTS.iter().filter(|slot| !slot.optional) {
                assert!(
                    colors.iter().any(|(key, _)| *key == slot.key),
                    "{} misses {}",
                    preset.key,
                    slot.key
                );
            }
            for slot in SLOTS.iter().filter(|slot| slot.optional) {
                assert!(
                    !colors.iter().any(|(key, _)| *key == slot.key),
                    "{} sets {}",
                    preset.key,
                    slot.key
                );
            }
            for (slot, value) in colors {
                assert!(
                    value.len() == 7
                        && value.starts_with('#')
                        && value[1..]
                            .chars()
                            .all(|character| matches!(character, '0'..='9' | 'a'..='f')),
                    "{}.{slot} = {value}",
                    preset.key
                );
            }
        }
    }
}

#[test]
fn presets_keep_dark_palettes_darker_and_heroes_readable() {
    for preset in &PRESETS {
        assert!(
            luminance(hex(preset.colors_dark, "background")) < luminance(hex(preset.colors, "background")),
            "{}",
            preset.key
        );

        for colors in [preset.colors, preset.colors_dark] {
            assert!(
                contrast(hex(colors, "hero_text"), hex(colors, "hero_bg")) >= 4.5,
                "{}",
                preset.key
            );
            assert!(
                contrast(hex(colors, "primary_bg"), hex(colors, "hero_bg")) >= 1.6,
                "{}",
                preset.key
            );
        }
    }

    assert_eq!(
        hex(theme::preset("blueprint").unwrap().colors_dark, "accent"),
        "#38b6ff"
    );
    assert!(theme::preset("midnight").is_none());
}

#[test]
fn the_default_theme_emits_the_default_tokens() {
    let css = css(json!({}));

    for token in [
        "--wire-body-bg:#ffffff",
        "--wire-heading:var(--wire-body-text)",
        "--wire-btn-radius:var(--wire-radius)",
        "--wire-radius:0.5rem",
        "--radius-xl:0.5rem",
        "--wire-gutter:1.5rem",
        "--wire-container:72rem",
        "--wire-body-leading:1.625",
        "--wire-list-indent:1.5rem",
        "--wire-heading-size:1.5rem",
        "--wire-body-size:1rem",
        "--wire-primary-border:#18181b",
        "--wire-secondary-border:#e4e4e7",
        "--wire-border-width:1px",
        "--wire-accent:#18181b",
        "--color-accent:#18181b",
        "--color-accent-foreground:#ffffff",
        r#"--wire-heading-font:"Instrument Sans", sans-serif"#,
        r#"--font-sans:"Instrument Sans", sans-serif"#,
        ".dark{--color-accent:#18181b",
        "@media(prefers-color-scheme:dark){:root:where(:not(.light)){",
    ] {
        assert!(css.contains(token), "missing {token} in {css}");
    }
    assert!(
        css.starts_with(":root{--wire-body-bg:#ffffff;--wire-body-text:#18181b;"),
        "{css}"
    );
    assert!(!css.contains("--wire-header-height"));
    assert!(!css.contains("--wire-logo-height"));
}

#[test]
fn sizes_radii_and_widths_follow_the_settings() {
    let css = css(json!({
        "button_radius": "full",
        "border_width": "thick",
        "body_leading": "tight",
        "list_indent": "large",
        "gutter": 40,
        "header_height": "88",
        "header_logo_height": 40,
    }));

    for token in [
        "--wire-btn-radius:9999px",
        "--wire-border-width:3px",
        "--wire-body-leading:1.4",
        "--wire-list-indent:2rem",
        "--wire-gutter:40px",
        "--wire-header-height:88px",
        "--wire-logo-height:40px",
    ] {
        assert!(css.contains(token), "missing {token}");
    }

    let out_of_range = self::css(json!({ "gutter": 500, "header_height": 9, "header_logo_height": 900 }));
    assert!(out_of_range.contains("--wire-gutter:1.5rem"));
    assert!(!out_of_range.contains("--wire-header-height"));
    assert!(!out_of_range.contains("--wire-logo-height"));
    assert_eq!(site(json!({ "header_logo_height": 40 })).header_logo_height(), Some(40));
}

#[test]
fn unknown_size_and_font_choices_leave_their_tokens_out() {
    let css = css(json!({
        "radius": "huge",
        "border_width": "chunky",
        "container": "vast",
        "heading_size": "giant",
        "body_font": "custom",
        "heading_font": "custom",
    }));

    for token in [
        "--wire-radius:",
        "--radius-sm:",
        "--wire-border-width:",
        "--wire-container:",
        "--wire-heading-size:",
        "--wire-body-font:",
        "--wire-heading-font:",
    ] {
        assert!(!css.contains(token), "unexpected {token}");
    }
    assert!(css.contains("--wire-btn-radius:"));
}

#[test]
fn the_container_width_is_numeric_only_for_the_custom_preset() {
    assert!(css(json!({ "container": "custom", "container_width": 1380 })).contains("--wire-container:1380px"));
    assert!(css(json!({ "container": "medium", "container_width": 1380 })).contains("--wire-container:72rem"));
    assert!(css(json!({ "container": "custom" })).contains("--wire-container:1200px"));
    assert!(
        css(json!({ "container": "full", "block_spacing": "small" }))
            .ends_with("@media(min-width:768px){:root{--wire-gutter:3rem}}")
    );
    assert!(css(json!({ "container": "full" })).ends_with("@media(min-width:768px){:root{--wire-gutter:4rem}}"));
    assert!(!css(json!({})).contains("min-width:768px"));
}

#[test]
fn custom_palettes_drive_the_heading_and_accent_tokens() {
    let custom = css(json!({
        "theme": "custom",
        "colors": { "background": "#ffffff", "text": "#111111", "heading": "#727d5f", "accent": "#727d5f", "primary_text": "#ffffff" },
        "colors_dark": { "background": "#000000", "text": "#eeeeee", "accent": "#aabb88", "primary_text": "#000000" },
    }));
    assert!(custom.contains("--wire-heading:#727d5f"));
    assert!(custom.contains(":root.dark{"));
    assert!(custom.contains("--wire-heading:var(--wire-body-text)"));
    assert!(custom.contains("--color-accent:#aabb88"));

    let cleared = css(json!({
        "theme": "custom",
        "colors": { "background": "#ffffff", "text": "#111111", "heading": "", "accent": "#111111", "primary_text": "#ffffff" },
    }));
    assert!(cleared.contains("--wire-heading:var(--wire-body-text)"));
    assert!(!cleared.contains("--wire-heading:;"));

    let bare = css(json!({ "theme": "custom", "colors": { "background": "#010203" }, "theme_dark": "none" }));
    assert!(bare.contains("--wire-body-bg:#010203"));
    assert!(!bare.contains("--color-accent"));
}

#[test]
fn dark_mode_follows_the_theme_dark_setting() {
    assert!(!css(json!({ "theme_dark": "none" })).contains("prefers-color-scheme"));

    let blueprint = css(json!({ "theme": "blueprint", "theme_dark": "on" }));
    assert!(blueprint.contains("--wire-body-bg:#060a11"));
    assert!(blueprint.contains("--color-accent:#38b6ff"));

    let legacy = css(json!({ "theme": "sunset", "theme_dark": "midnight" }));
    assert!(legacy.contains(&format!(
        "--wire-body-bg:{}",
        hex(theme::preset("sunset").unwrap().colors_dark, "background")
    )));

    let mut custom_dark = theme::palette(theme::preset("blueprint").unwrap().colors_dark)
        .into_iter()
        .map(|(slot, value)| (slot, Value::String(value)))
        .collect::<serde_json::Map<_, _>>();
    custom_dark.insert("accent".to_owned(), json!("#fedcba"));
    let custom = css(json!({ "theme_dark": "custom", "colors_dark": custom_dark }));
    assert!(custom.contains("--wire-accent:#fedcba"));
    assert!(custom.contains("--color-accent:#fedcba"));

    let fallback = site(json!({ "theme": "custom", "colors": { "text": "#000000" } })).dark_theme_colors();
    assert_eq!(fallback, theme::palette(theme::preset("default").unwrap().colors_dark));
}

#[test]
fn the_theme_toggle_needs_a_dark_theme_and_the_setting() {
    assert!(site(json!({ "theme_dark": "on", "header_theme_toggle": true })).theme_toggle_enabled());
    assert!(!site(json!({ "theme_dark": "on", "header_theme_toggle": false })).theme_toggle_enabled());
    assert!(!site(json!({ "theme_dark": "none", "header_theme_toggle": true })).theme_toggle_enabled());
}

#[test]
fn fonts_resolve_from_the_registry_or_a_custom_family() {
    assert_eq!(
        site(json!({})).font_for("body"),
        FontChoice {
            stack: r#""Instrument Sans", sans-serif"#.to_owned(),
            google: "Instrument Sans".to_owned()
        }
    );
    assert_eq!(
        site(json!({ "heading_font": "custom", "heading_font_custom": " Zilla Slab " })).font_for("heading"),
        FontChoice {
            stack: r#""Zilla Slab", sans-serif"#.to_owned(),
            google: "Zilla Slab".to_owned()
        }
    );
    assert_eq!(
        site(json!({ "heading_font": "custom" })).font_for("heading"),
        FontChoice::default()
    );
    assert!(!css(json!({ "heading_font": "custom" })).contains("--wire-heading-font"));
    assert!(
        css(json!({ "heading_font": "custom", "heading_font_custom": "Zilla Slab" }))
            .contains(r#"--wire-heading-font:"Zilla Slab", sans-serif"#)
    );
    assert!(css(json!({ "body_font": "system" })).contains("--font-sans:ui-sans-serif, system-ui, sans-serif"));
}

#[test]
fn the_google_stylesheet_lists_each_chosen_family_once() {
    let families = |values| theme_css::font_families(&site(values));

    assert_eq!(families(json!({ "theme": "ocean" })), ["Instrument Sans"]);
    assert_eq!(
        families(json!({ "heading_font": "custom", "body_font": "inter" })),
        ["Inter"]
    );
    assert_eq!(
        families(json!({ "heading_font": "inter" })),
        ["Inter", "Instrument Sans"]
    );
    assert!(families(json!({ "heading_font": "system", "body_font": "system" })).is_empty());
    assert_eq!(
        families(json!({ "heading_font": "inter", "body_font": "inter" })),
        ["Inter"]
    );

    let chosen =
        families(json!({ "heading_font": "custom", "heading_font_custom": "Zilla Slab", "body_font": "inter" }));
    assert_eq!(
        theme_css::google_stylesheet(&chosen),
        "https://fonts.googleapis.com/css2?family=Zilla+Slab:wght@400;500;600;700&family=Inter:wght@400;500;600;700&display=swap"
    );
}

#[test]
fn slot_colours_spacing_and_layouts_fall_back_to_the_defaults() {
    assert_eq!(
        site(json!({ "theme": "slate" })).color("primary_bg").as_deref(),
        Some("#2563eb")
    );
    assert_eq!(
        site(json!({ "theme": "custom", "colors": { "primary_bg": "#123456" } }))
            .color("primary_bg")
            .as_deref(),
        Some("#123456")
    );
    assert_eq!(site(json!({})).color("primary_bg").as_deref(), Some("#18181b"));
    assert_eq!(site(json!({})).color("nope"), None);

    assert_eq!(site(json!({ "block_spacing": "large" })).block_spacing(), "large");
    assert_eq!(site(json!({ "block_spacing": "huge" })).block_spacing(), "default");
    assert!(site(json!({})).block_space_top());
    assert!(!site(json!({ "block_space_top": false })).block_space_top());
    assert_eq!(site(json!({ "auth_layout": "split-card" })).auth_layout(), "split-card");
    assert_eq!(site(json!({ "auth_layout": "nope" })).auth_layout(), "simple");
}

#[test]
fn surface_logos_switch_to_the_dark_variant_on_dark_surfaces() {
    let logo = |source: &str| json!({ "source": source });
    let request = |source: &str| {
        Some(ImageRequest {
            source: source.to_owned(),
            options: "h=320,q=80,fm=png".to_owned(),
        })
    };

    let ocean = site(json!({ "theme": "ocean", "logo": logo("light.png"), "logo_dark": logo("dark.png") }));
    let header = ocean.logos_for_surface("logo", "header_bg");
    assert_eq!(header.light, request("dark.png"));
    assert_eq!(header.dark, request("dark.png"));
    let body = ocean.logos_for_surface("logo", "background");
    assert_eq!(body.light, request("light.png"));
    assert_eq!(body.dark, request("dark.png"));

    let only_light =
        site(json!({ "theme": "ocean", "logo": logo("light.png") })).logos_for_surface("logo", "header_bg");
    assert_eq!(only_light.light, request("light.png"));
    assert_eq!(only_light.dark, request("light.png"));
}

#[test]
fn custom_css_cannot_close_the_style_tag() {
    assert_eq!(
        site(json!({ "custom_css": "  body { color: red; }  " })).custom_css(),
        "body { color: red; }"
    );
    assert_eq!(theme_css::for_style_tag("a</style>"), "a\\3C /style>");
}

async fn themed(site: SiteSettings) -> laravel::view::View {
    view("site.theme", data! { theme => theme_css::head(&site) })
}

fn theme_app() -> Application {
    app::testing::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/theme-dark", async || {
                    themed(site(
                        json!({ "heading_font": "inter", "body_font": "inter", "custom_css": "p{color:red}" }),
                    ))
                    .await
                });
                route.get("/theme-light", async || {
                    themed(site(
                        json!({ "theme_dark": "none", "heading_font": "system", "body_font": "system" }),
                    ))
                    .await
                });
            });
        })
        .create()
}

#[laravel::test(app = theme_app)]
async fn the_head_partial_loads_fonts_tokens_and_the_scheme_script(app: Application) {
    app.get("/theme-dark")
        .await
        .assert_ok()
        .assert_see("https://fonts.googleapis.com/css2?family=Inter")
        .assert_see(r#"<style>:root{--wire-body-bg:#ffffff"#)
        .assert_see("wireup-scheme")
        .assert_see("<style>p{color:red}</style>");

    app.get("/theme-light")
        .await
        .assert_ok()
        .assert_dont_see("wireup-scheme")
        .assert_dont_see("fonts.googleapis.com");
}

#[test]
fn the_css_matches_the_php_output_for_the_same_settings() {
    let sets = [
        json!({}),
        json!({
            "theme": "ocean", "container": "full", "block_spacing": "large", "heading_font": "custom",
            "heading_font_custom": "Zilla Slab", "body_font": "inter", "radius": "none", "button_radius": "full",
            "header_height": 88, "gutter": 40,
        }),
        json!({
            "theme": "custom",
            "colors": { "background": "#010203", "primary_bg": "#222222", "primary_text": "#ffffff" },
            "theme_dark": "none", "container": "custom", "container_width": "1380",
        }),
    ];
    let expected = include_str!("fixtures/theme/php-theme-css.txt")
        .lines()
        .collect::<Vec<_>>();

    for (index, set) in sets.into_iter().enumerate() {
        let settings = site(set);
        let families = theme_css::font_families(&settings);
        assert_eq!(theme_css::css(&settings), expected[index * 2], "set {index}");
        match expected[index * 2 + 1] {
            "none" => assert_eq!(families, ["Instrument Sans"], "set {index}"),
            url => assert_eq!(theme_css::google_stylesheet(&families), url, "set {index}"),
        }
    }
}
