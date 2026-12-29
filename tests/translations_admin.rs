use app::localization::{self, OLDER_REQUIRED};
use app::models::{Activity, Locale, Role, User};
use app::services::{settings, ui_strings};
use laravel::db::Json;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn user_with_abilities(abilities: &[&str]) -> User {
    let abilities: Vec<String> = abilities.iter().map(|ability| (*ability).to_owned()).collect();
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(abilities.clone())))
        .create()
        .await
        .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn with_french() {
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;
}

async fn stored() -> Value {
    settings::uncached(&["ui_translations"])
        .await
        .unwrap()
        .remove("ui_translations")
        .unwrap_or(Value::Null)
}

#[laravel::test]
async fn the_translations_page_lists_the_catalog_per_language(app: Application) {
    let viewer = user_with_abilities(&["settings.view"]).await;
    let outsider = user_with_abilities(&["pages.view"]).await;
    let string = ui_strings::strings()[0].clone();
    with_french().await;
    settings::set([(
        "ui_translations".to_owned(),
        json!({ "fr": { string.clone(): "Bonjour", "Gone from the catalog": "Parti" } }),
    )])
    .await
    .unwrap();

    app.get("/admin/settings/translations")
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    app.get("/admin/settings/translations")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Translations")
        .equals("locales.0.code", "fr")
        .equals("locales.1.code", "en")
        .equals(format!("translations.fr.{string}").as_str(), "Bonjour")
        .missing("translations.fr.Gone from the catalog")
        .equals("built_in.fr.July", "juillet")
        .missing("built_in.en.July")
        .equals("can_edit", false);

    app.put("/admin/settings/translations")
        .acting_as(&viewer)
        .json(json!({ "locale": "fr", "string": string, "value": "Salut" }))
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn editors_save_one_string_at_a_time(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let strings = ui_strings::strings();
    let (first, second) = (strings[0].clone(), strings[1].clone());
    with_french().await;
    settings::set([(
        "ui_translations".to_owned(),
        json!({ "fr": { first.clone(): "Bonjour", "Gone from the catalog": "Parti", OLDER_REQUIRED: "Il manque :attribute." } }),
    )])
    .await
    .unwrap();

    app.put("/admin/settings/translations")
        .acting_as(&editor)
        .from("/admin/settings/translations")
        .json(json!({ "locale": "fr", "string": second, "value": "  Salut  " }))
        .await
        .assert_redirect_to("/admin/settings/translations")
        .assert_session_present("toast");

    assert_eq!(
        stored().await,
        json!({ "fr": { first.clone(): "Bonjour", second.clone(): "Salut", OLDER_REQUIRED: "Il manque :attribute." } })
    );
    assert_eq!(
        Activity::query().first().await.unwrap().unwrap().event,
        "settings.updated"
    );

    app.put("/admin/settings/translations")
        .acting_as(&editor)
        .json(json!({ "locale": "fr", "string": first, "value": "" }))
        .await
        .assert_redirect();
    app.put("/admin/settings/translations")
        .acting_as(&editor)
        .json(json!({ "locale": "fr", "string": "Not a catalog string", "value": "Non" }))
        .await
        .assert_redirect();
    app.put("/admin/settings/translations")
        .acting_as(&editor)
        .json(json!({ "locale": "de", "string": second, "value": "Hallo" }))
        .await
        .assert_redirect();

    assert_eq!(
        stored().await,
        json!({ "fr": { second: "Salut", OLDER_REQUIRED: "Il manque :attribute." } })
    );
}
