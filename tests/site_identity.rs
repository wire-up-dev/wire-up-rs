use app::models::Media;
use app::services::site_identity::{self, IdentityChanges};
use app::services::{settings, social_links};
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

fn map(values: Value) -> Map<String, Value> {
    values.as_object().cloned().unwrap()
}

fn messages(error: &laravel::Error) -> Value {
    error
        .downcast_ref::<InvalidInput>()
        .map(|errors| json!(errors.errors()))
        .unwrap()
}

async fn stored(key: &str) -> Value {
    settings::get(key).await.unwrap().unwrap_or(Value::Null)
}

#[laravel::test]
async fn changing_the_title_in_one_language_keeps_the_rest(_app: Application) {
    settings::set([
        ("title".to_owned(), json!({ "en": "Old name", "fr": "Ancien nom" })),
        ("description".to_owned(), json!({ "en": "Tagline", "fr": "Slogan" })),
        ("noindex".to_owned(), json!(true)),
    ])
    .await
    .unwrap();
    let image = Media::factory().create().await.unwrap();

    let mut saved = site_identity::change(&IdentityChanges {
        title: Some(map(json!({ "en": " New name " }))),
        description: Some(map(json!({ "en": "" }))),
        default_og_image: Some(json!({ "id": image.id })),
        ..IdentityChanges::default()
    })
    .await
    .unwrap();
    saved.sort();

    assert_eq!(saved, vec!["default_og_image", "description", "title"]);
    assert_eq!(stored("title").await, json!({ "en": "New name", "fr": "Ancien nom" }));
    assert_eq!(stored("description").await, json!({ "fr": "Slogan" }));
    assert_eq!(stored("default_og_image").await["source"], json!(image.source));
    assert_eq!(stored("noindex").await, json!(true));

    site_identity::change(&IdentityChanges {
        default_og_image: Some(Value::Null),
        noindex: Some(false),
        ..IdentityChanges::default()
    })
    .await
    .unwrap();
    assert_eq!(stored("default_og_image").await, Value::Null);
    assert_eq!(stored("noindex").await, json!(false));
}

#[laravel::test]
async fn identity_changes_are_checked_like_in_the_admin(_app: Application) {
    let video = Media::factory()
        .state(|media, _| media.r#type("video"))
        .create()
        .await
        .unwrap();

    let error = site_identity::change(&IdentityChanges {
        title: Some(map(json!({ "en": "Ab" }))),
        description: Some(map(json!({ "en": "a".repeat(256) }))),
        favicon: Some(json!({ "id": video.id })),
        ..IdentityChanges::default()
    })
    .await
    .unwrap_err();

    assert_eq!(
        messages(&error),
        json!({
            "title.en": ["Use at least 3 characters."],
            "description.en": ["Use 255 characters or fewer."],
            "favicon": ["The selected favicon is no longer available."],
        })
    );
    assert_eq!(stored("title").await, Value::Null);
}

#[laravel::test]
async fn changing_one_social_link_keeps_the_others_and_the_icon_style(_app: Application) {
    settings::set([
        (
            "social".to_owned(),
            json!({ "facebook": "https://facebook.com/acme", "github": "https://github.com/acme" }),
        ),
        ("social_icon_variant".to_owned(), json!("outline")),
    ])
    .await
    .unwrap();

    social_links::change(&map(json!({ "github": "", "x": " https://x.com/acme " })))
        .await
        .unwrap();

    let links = json!({ "facebook": "https://facebook.com/acme", "x": "https://x.com/acme" });
    assert_eq!(stored("social").await, links);
    assert_eq!(stored("social_icon_variant").await, json!("outline"));

    let error = social_links::change(&map(json!({ "x": "x.com/acme" })))
        .await
        .unwrap_err();
    assert_eq!(
        messages(&error),
        json!({ "links.x": ["Enter a valid X (Twitter) URL."] })
    );
    assert_eq!(stored("social").await, links);
}
