use std::path::PathBuf;

use app::console::create_admin::{name_problem, password_problem};
use app::console::install::{create_sqlite_folder, known_language, with_env_value};
use app::jobs::FetchSiteFonts;
use app::localization;
use app::models::{HasPublishing, HasSlugs, HasTranslations, Page, Role, User};
use app::services::system_health::store_problems;
use laravel::hash::{self, Password};
use laravel::model::create;
use laravel::process;
use laravel::queue;
use laravel::testing::prelude::*;

const NOT_PRODUCTION: &str = "The application environment is not production. Continue anyway?";
const LANGUAGE: &str = "Default site language (BCP 47 code, e.g. en, de, fr)";
const PASSWORD: &str = "Please enter your desired password";
const CONFIRMATION: &str = "Please confirm your password";

fn scratch_folder() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("storage/framework/testing/install")
        .join(laravel::str::random(12));
    std::fs::create_dir_all(&folder).unwrap();

    folder
}

fn install_app() -> Application {
    app::testing::configure()
        .with_env("APP_BASE_PATH", scratch_folder().display().to_string())
        .create()
}

fn production_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_KEY", "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="),
            ("CACHE_STORE", "memory"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
        ])
        .with_env("APP_BASE_PATH", scratch_folder().display().to_string())
        .create()
}

fn production_server_app() -> Application {
    let folder = scratch_folder();

    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_KEY", "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="),
            ("CACHE_STORE", "database"),
            ("QUEUE_CONNECTION", "database"),
            ("SESSION_DRIVER", "database"),
            ("WIREUP_LOCAL_FONTS", "true"),
        ])
        .with_env(
            "DATABASE_URL",
            format!("sqlite://{}/database.sqlite?mode=rwc", folder.display()),
        )
        .with_env("APP_BASE_PATH", folder.display().to_string())
        .create()
}

fn base_path() -> PathBuf {
    laravel::config().app.base_path.clone()
}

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

#[laravel::test(app = production_app)]
async fn the_installer_refuses_a_cache_or_queue_that_stays_inside_one_process(app: Application) {
    app.command("wireup:install --no-interaction")
        .await
        .assert_failed()
        .assert_error_output_contains("CACHE_STORE is \"memory\"")
        .assert_error_output_contains("QUEUE_CONNECTION is \"sync\"");

    assert!(!base_path().join(".env").exists());
}

#[laravel::test(app = production_server_app)]
async fn the_installer_without_a_terminal_leaves_the_admin_for_later(app: Application) {
    let base = base_path();
    app.command("migrate --force").await.assert_successful();
    let processes = process::fake();
    let queue = queue::fake();

    app.command("wireup:install --no-interaction")
        .await
        .assert_successful()
        .assert_error_output_contains("Run `wireup wireup:admin` to create one.")
        .assert_error_output_contains("Wire Up is installed.");

    processes.assert_ran("bun run build");
    queue.assert_pushed_times::<FetchSiteFonts>(1);
    assert_eq!(User::query().count().await.unwrap(), 0);
    assert_eq!(Page::query().count().await.unwrap(), 3);

    std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn shared_stores_pass_and_per_process_ones_are_named() {
    assert!(store_problems("database", "database").is_empty());
    assert!(store_problems("redis", "redis").is_empty());
    assert!(store_problems("failover", "sqs").is_empty());

    let problems = store_problems("memory", "discard");

    assert_eq!(problems.len(), 2);
    assert!(problems[0].starts_with("CACHE_STORE is \"memory\""));
    assert!(problems[1].starts_with("QUEUE_CONNECTION is \"discard\""));
}

#[laravel::test]
async fn only_languages_from_the_list_can_be_chosen(_app: Application) {
    for (answer, code) in [("en", "en"), (" DE ", "de"), ("fr-ca", "fr-CA"), ("fr_CA", "fr-CA")] {
        assert_eq!(known_language(answer).await.unwrap().as_deref(), Some(code), "{answer}");
    }
    for answer in ["", "e", "english", "xx", "en-", "en-toolongtag"] {
        assert_eq!(known_language(answer).await.unwrap(), None, "{answer}");
    }
}

#[test]
fn the_language_is_written_to_the_env_file() {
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

#[laravel::test]
async fn the_admin_command_asks_until_the_email_and_passwords_are_right(app: Application) {
    app.command("wireup:admin")
        .expects_question("Enter name", "  Ada  ")
        .expects_question("Enter email", "not-an-email")
        .expects_question("Enter email", "ada@example.com")
        .expects_password(PASSWORD, "correct-horse")
        .expects_password(CONFIRMATION, "battery-staple")
        .expects_password(PASSWORD, "correct-horse")
        .expects_password(CONFIRMATION, "correct-horse")
        .await
        .assert_successful()
        .assert_error_output_contains("That email address is not valid.")
        .assert_error_output_contains("Passwords do not match. Please try again.")
        .assert_output_contains("Name   Ada")
        .assert_output_contains("Email  ada@example.com");

    let user = User::query().first().await.unwrap().unwrap();
    assert_eq!(user.name, "Ada");
    assert!(hash::check(&Password::from("correct-horse".to_owned()), user.password.as_str()).await);
}

#[laravel::test]
async fn the_admin_command_rejects_blank_long_names_and_short_passwords(app: Application) {
    assert_eq!(name_problem("   "), Some("Enter a name."));
    assert_eq!(
        name_problem(&"n".repeat(256)),
        Some("The name cannot be longer than 255 characters.")
    );
    assert_eq!(name_problem("Ada"), None);
    assert_eq!(
        password_problem("short"),
        Some("The password must be at least 8 characters.")
    );
    assert_eq!(password_problem("correct-horse"), None);

    app.command(&format!(
        "wireup:admin --name {} --email {}@example.com --password correct-horse",
        "n".repeat(256),
        "a".repeat(250)
    ))
    .await
    .assert_failed()
    .assert_error_output_contains("The name cannot be longer than 255 characters.")
    .assert_error_output_contains("The email address cannot be longer than 255 characters.");

    assert_eq!(User::query().count().await.unwrap(), 0);
}

#[laravel::test(app = install_app)]
async fn the_installer_migrates_builds_and_creates_the_first_admin(app: Application) {
    let processes = process::fake();
    let base = base_path();

    app.command("wireup:install")
        .expects_confirmation(NOT_PRODUCTION, true)
        .expects_question(LANGUAGE, "DE")
        .expects_question("Enter name", "Ada")
        .expects_question("Enter email", "ada@example.com")
        .expects_password(PASSWORD, "correct-horse")
        .expects_password(CONFIRMATION, "correct-horse")
        .await
        .assert_successful()
        .assert_error_output_contains("Default language set to \"de\".")
        .assert_error_output_contains("Added draft Home, About and Contact pages")
        .assert_error_output_contains("Wire Up is installed.");

    assert_eq!(std::fs::read_to_string(base.join(".env")).unwrap(), "APP_LOCALE=de\n");
    processes
        .assert_ran_where(|process| process.arguments() == ["migrate", "--force"])
        .assert_ran("bun install --frozen-lockfile")
        .assert_ran("bun run build")
        .assert_ran_where(|process| {
            process.program() == "bun" && process.path() == base && process.timeout().is_none()
        });
    assert_eq!(Page::query().count().await.unwrap(), 3);
    assert!(Role::preset("editor").await.is_ok());
    let admin = User::query().first().await.unwrap().unwrap();
    assert_eq!(admin.role_id, Some(Role::preset("developer").await.unwrap().id));

    std::fs::remove_dir_all(base).unwrap();
}

#[laravel::test(app = install_app)]
async fn starter_pages_are_in_the_language_chosen_in_the_installer(app: Application) {
    let _processes = process::fake();
    let base = base_path();

    app.command("wireup:install")
        .expects_confirmation(NOT_PRODUCTION, true)
        .expects_question(LANGUAGE, "xx")
        .expects_question(LANGUAGE, "fr-ca")
        .expects_question("Enter name", "Ada")
        .expects_question("Enter email", "ada@example.com")
        .expects_password(PASSWORD, "correct-horse")
        .expects_password(CONFIRMATION, "correct-horse")
        .await
        .assert_successful()
        .assert_error_output_contains("\"xx\" is not in the list of languages.")
        .assert_error_output_contains("Default language set to \"fr-CA\".");

    assert_eq!(
        std::fs::read_to_string(base.join(".env")).unwrap(),
        "APP_LOCALE=fr-CA\n"
    );
    assert_eq!(localization::active_locale_codes().await.unwrap(), ["fr-CA"]);
    for page in Page::query().get().await.unwrap() {
        assert!(!page.translation_in("title", "fr-CA").await.unwrap().is_empty());
        assert_eq!(page.published_locales(), ["fr-CA"]);
        assert!(!page.slug_in("fr-CA").await.unwrap().is_empty());
    }

    std::fs::remove_dir_all(base).unwrap();
}

#[laravel::test(app = install_app)]
async fn a_second_install_keeps_the_built_assets_and_the_admin(app: Application) {
    let processes = process::fake();
    let base = base_path();
    std::fs::create_dir_all(base.join("public/build")).unwrap();
    std::fs::write(base.join("public/build/manifest.json"), "{}").unwrap();
    User::factory().create().await.unwrap();

    app.command("wireup:install")
        .expects_confirmation(NOT_PRODUCTION, true)
        .expects_question(LANGUAGE, "")
        .await
        .assert_successful()
        .assert_error_output_contains("Frontend assets are already built")
        .assert_error_output_contains("An admin user already exists, skipping.");

    app.command("wireup:install")
        .expects_confirmation(NOT_PRODUCTION, true)
        .expects_question(LANGUAGE, "en")
        .await
        .assert_successful()
        .assert_error_output_missing("Added draft Home, About and Contact pages");

    assert!(!base.join(".env").exists());
    processes.assert_not_ran("bun *");
    assert_eq!(User::query().count().await.unwrap(), 1);

    std::fs::remove_dir_all(base).unwrap();
}

#[laravel::test(app = install_app)]
async fn a_failing_build_step_stops_the_installer_with_the_end_of_its_output(app: Application) {
    let base = base_path();
    let processes = process::fake().with(
        "bun install *",
        process::result()
            .output(format!("first-line{}last-line", "x".repeat(2000)))
            .exit_code(1),
    );

    app.command("wireup:install")
        .expects_confirmation(NOT_PRODUCTION, true)
        .expects_question(LANGUAGE, "en")
        .await
        .assert_failed()
        .assert_error_output_contains("Install frontend dependencies failed")
        .assert_error_output_contains("last-line")
        .assert_error_output_missing("first-line");

    processes.assert_not_ran("bun run build");

    std::fs::remove_dir_all(base).unwrap();
}

#[laravel::test(app = install_app)]
async fn the_installer_reports_programs_that_cannot_start(app: Application) {
    let base = base_path();
    let _processes = process::fake().with("bun *", process::result().failed_to_start(std::io::ErrorKind::NotFound));

    app.command("wireup:install")
        .expects_confirmation(NOT_PRODUCTION, true)
        .expects_question(LANGUAGE, "en")
        .await
        .assert_failed()
        .assert_error_output_contains("bun could not start");

    std::fs::remove_dir_all(base).unwrap();
}

#[laravel::test(app = install_app)]
async fn the_installer_stops_when_migrations_cannot_run(app: Application) {
    let base = base_path();
    let processes = process::fake().with(
        "* migrate --force",
        process::result().failed_to_start(std::io::ErrorKind::NotFound),
    );

    app.command("wireup:install")
        .expects_confirmation(NOT_PRODUCTION, true)
        .await
        .assert_failed()
        .assert_error_output_contains("Run database migrations failed");

    processes.assert_not_ran("bun *");
    assert_eq!(Page::query().count().await.unwrap(), 0);

    std::fs::remove_dir_all(base).unwrap();
}

#[laravel::test(app = install_app)]
async fn a_failing_asset_build_stops_the_installer_before_the_admin(app: Application) {
    let base = base_path();
    let _processes = process::fake().with("bun run build", process::result().output("vite exploded").exit_code(1));

    app.command("wireup:install")
        .expects_confirmation(NOT_PRODUCTION, true)
        .expects_question(LANGUAGE, "en")
        .await
        .assert_failed()
        .assert_error_output_contains("Build frontend assets failed")
        .assert_error_output_contains("vite exploded");

    assert_eq!(User::query().count().await.unwrap(), 0);

    std::fs::remove_dir_all(base).unwrap();
}

#[laravel::test(app = install_app)]
async fn a_failing_key_generation_stops_the_installer(app: Application) {
    let base = base_path();
    let processes = process::fake().with(
        "* key:generate --force",
        process::result().error_output("no .env").exit_code(1),
    );

    app.command("wireup:install")
        .expects_confirmation(NOT_PRODUCTION, true)
        .await
        .assert_failed()
        .assert_error_output_contains("Generate application key failed");

    processes.assert_not_ran("bun *");
    assert!(!base.join(".env").exists());

    std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn the_sqlite_folder_is_created_only_for_file_databases() {
    let base = scratch_folder();
    std::fs::write(base.join("blocked"), "").unwrap();

    assert!(!create_sqlite_folder("mysql://localhost/wireup", &base));
    assert!(!create_sqlite_folder("sqlite::memory:", &base));
    assert!(!create_sqlite_folder("sqlite://?mode=rwc", &base));
    assert!(!create_sqlite_folder("sqlite:blocked/data/app.sqlite", &base));
    assert!(create_sqlite_folder("sqlite://storage/data/app.sqlite?mode=rwc", &base));
    assert!(base.join("storage/data").is_dir());
    assert!(!create_sqlite_folder("sqlite:storage/data/app.sqlite", &base));

    std::fs::remove_dir_all(base).unwrap();
}
