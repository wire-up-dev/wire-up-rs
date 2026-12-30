use app::models::Activity;
use app::services::{design_settings, settings};
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

fn changes(values: Value) -> Map<String, Value> {
    values.as_object().cloned().unwrap()
}

async fn change(values: Value) -> Vec<String> {
    let mut saved = design_settings::change(&changes(values)).await.unwrap();
    saved.sort();

    saved
}

async fn stored(key: &str) -> Value {
    settings::get(key).await.unwrap().unwrap_or(Value::Null)
}

#[laravel::test]
async fn changing_one_design_setting_leaves_the_others_as_they_are(_app: Application) {
    settings::set([
        ("radius".to_owned(), json!("no-longer-offered")),
        ("logo_header".to_owned(), json!({ "source": "media/gone.png" })),
    ])
    .await
    .unwrap();

    assert_eq!(change(json!({ "header_layout": "split" })).await, vec!["header_layout"]);

    assert_eq!(stored("header_layout").await, json!("split"));
    assert_eq!(stored("radius").await, json!("no-longer-offered"));
    assert_eq!(stored("logo_header").await["source"], "media/gone.png");
    assert_eq!(stored("theme").await, Value::Null);
    assert_eq!(Activity::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn a_custom_theme_starts_from_the_current_colors(_app: Application) {
    assert_eq!(
        change(json!({ "theme": "custom", "colors": { "background": "#101010" } })).await,
        vec!["colors", "colors_dark", "theme"]
    );
    let colors = stored("colors").await;
    assert_eq!(colors["background"], "#101010");
    assert!(colors["text"].is_string());

    assert_eq!(change(json!({ "colors": { "text": "#fafafa" } })).await, vec!["colors"]);
    let colors = stored("colors").await;
    assert_eq!(colors["background"], "#101010");
    assert_eq!(colors["text"], "#fafafa");
}

#[laravel::test]
async fn a_design_change_follows_the_same_rules_as_the_admin(_app: Application) {
    let error = design_settings::change(&changes(json!({
        "radius": "huge",
        "gutter": 500,
        "colors": { "text": "white" },
    })))
    .await
    .unwrap_err();

    let errors = error
        .downcast_ref::<InvalidInput>()
        .map(|errors| json!(errors.errors()).to_string())
        .unwrap();
    for message in [
        "Select one of the options.",
        "Enter a side gutter between 0 and 96 pixels.",
        "Enter a color like #1a2b3c.",
    ] {
        assert!(errors.contains(message), "{errors}");
    }
    assert_eq!(stored("gutter").await, Value::Null);
}
