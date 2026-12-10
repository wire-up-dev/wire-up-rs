use app::console::install::{is_locale_code, with_env_value};
use app::models::{Role, User};
use laravel::hash::{self, Password};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_admin_command_creates_a_verified_developer(app: Application) {
    app.command("wireup:admin --name Ada --email ada@example.com --password correct-horse")
        .await
        .assert_successful();

    let user = User::query()
        .filter(User::email.eq("ada@example.com"))
        .first()
        .await
        .unwrap()
        .unwrap();
    let developer = Role::preset("developer").await.unwrap();
    assert_eq!(user.name, "Ada");
    assert_eq!(user.role_id, Some(developer.id));
    assert!(user.active);
    assert!(user.email_verified_at.is_some());
    assert!(hash::check(&Password::from("correct-horse".to_owned()), user.password.as_str()).await);
}

#[laravel::test]
async fn the_admin_command_refuses_bad_options_before_asking(app: Application) {
    create!(User::factory() { email: "taken@example.com" }).await.unwrap();

    for arguments in [
        "--name Ada --email not-an-email --password correct-horse",
        "--name Ada --email Ada@Example.com --password correct-horse",
        "--name Ada --email taken@example.com --password correct-horse",
        "--name Ada --email ada@example.com --password short",
    ] {
        app.command(&format!("wireup:admin {arguments}")).await.assert_failed();
    }

    assert_eq!(User::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn the_installer_stops_outside_production_unless_confirmed(app: Application) {
    app.command("wireup:install --no-interaction").await.assert_failed();
}

#[test]
fn language_codes_and_env_lines_follow_the_php_installer() {
    for code in ["en", "de", "fil", "pt-br", "zh-hant", "es-419"] {
        assert!(is_locale_code(code), "{code}");
    }
    for code in ["e", "english", "EN", "en_US", "en-", "en-a", "en-toolongtag"] {
        assert!(!is_locale_code(code), "{code}");
    }

    assert_eq!(
        with_env_value("APP_NAME=Site\nAPP_LOCALE=en\nAPP_DEBUG=false\n", "APP_LOCALE", "de"),
        "APP_NAME=Site\nAPP_LOCALE=de\nAPP_DEBUG=false\n"
    );
    assert_eq!(
        with_env_value("APP_NAME=Site\n\n", "APP_LOCALE", "fr"),
        "APP_NAME=Site\nAPP_LOCALE=fr\n"
    );
    assert_eq!(with_env_value("", "APP_LOCALE", "fr"), "APP_LOCALE=fr\n");
}
