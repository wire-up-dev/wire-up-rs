use std::path::Path;

use laravel::console::{Console, PromptError, command};
use laravel::model::update;

use crate::console::create_admin::create_admin_user;
use crate::console::run_self;
use crate::models::{Locale, Page, Role, User};
use crate::services::{default_content, role_presets, site_fonts, system_health};

/// Prepare a server install of Wire Up
#[command("wireup:install")]
async fn install(console: &mut Console) -> laravel::Result<()> {
    console.info("Install Wire Up");

    let config = laravel::config();
    let base = config.app.base_path.clone();

    if !config.app.env.is_production()
        && !console
            .confirm("The application environment is not production. Continue anyway?")
            .default(false)
            .await?
    {
        return Err(laravel::Error::msg("Nothing was installed."));
    }

    let problems = system_health::configuration_problems();
    if !problems.is_empty() {
        for problem in problems {
            console.error(problem);
        }

        return Err(laravel::Error::msg("Nothing was installed."));
    }

    if std::env::var("APP_KEY").unwrap_or_default().trim().is_empty() {
        step(
            console,
            "Generate application key",
            run_self(&["key:generate", "--force"]).await,
        )?;
    }

    ensure_sqlite_folder(console);

    step(
        console,
        "Run database migrations",
        run_self(&["migrate", "--force"]).await,
    )?;
    let locale = choose_language(console, &base.join(".env")).await?;

    for preset in role_presets::all().await? {
        Role::sync_preset(&preset).await?;
    }
    console.success("Set up the roles");

    if default_content::seed_if_empty(&locale).await? {
        console.success("Added draft Home, About and Contact pages");
    }
    site_fonts::queue_copy().await?;

    if base.join("public/build/manifest.json").is_file() {
        console.success("Frontend assets are already built");
    } else {
        step(
            console,
            "Install frontend dependencies",
            run(&base, "bun", &["install", "--frozen-lockfile"]).await,
        )?;
        step(
            console,
            "Build frontend assets",
            run(&base, "bun", &["run", "build"]).await,
        )?;
    }

    if User::query().exists().await? {
        console.info("An admin user already exists, skipping.");
    } else if let Err(error) = create_admin_user(None, None, None, console).await {
        if !matches!(
            error.downcast_ref::<PromptError>(),
            Some(PromptError::NonInteractive(_))
        ) {
            return Err(error);
        }

        console
            .warn("No admin user was created without a terminal to ask in. Run `wireup wireup:admin` to create one.");
    }

    console.success("Wire Up is installed.");

    Ok(())
}

fn step(console: &mut Console, label: &str, result: Result<(), String>) -> laravel::Result<()> {
    match result {
        Ok(()) => {
            console.success(label);

            Ok(())
        }
        Err(output) => {
            let count = output.chars().count();
            let tail = output.chars().skip(count.saturating_sub(2000)).collect::<String>();
            console.error(format!("{label} failed"));

            Err(laravel::Error::msg(tail))
        }
    }
}

async fn run(base: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    let command = std::iter::once(program.to_owned()).chain(args.iter().map(|arg| (*arg).to_owned()));
    let output = laravel::process::Process::new(command)
        .path(base)
        .forever()
        .run()
        .await
        .map_err(|error| format!("{program} could not start: {error}"))?;

    if output.successful() {
        Ok(())
    } else {
        Err(format!("{}\n{}", output.output(), output.error_output())
            .trim()
            .to_owned())
    }
}

pub fn with_env_value(contents: &str, key: &str, value: &str) -> String {
    let prefix = format!("{key}=");
    let mut replaced = false;
    let mut lines = contents
        .lines()
        .map(|line| {
            if line.starts_with(&prefix) {
                replaced = true;
                format!("{key}={value}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>();

    if !replaced {
        while lines.last().is_some_and(|line| line.trim().is_empty()) {
            lines.pop();
        }
        lines.push(format!("{key}={value}"));
    }

    format!("{}\n", lines.join("\n"))
}

async fn choose_language(console: &mut Console, env_file: &Path) -> laravel::Result<String> {
    let current = crate::localization::default_locale();
    let suggested = known_language(&current).await?.unwrap_or_else(|| "en".to_owned());
    let locale = loop {
        let answer = console
            .ask("Default site language (BCP 47 code, e.g. en, de, fr)")
            .default(suggested.clone())
            .await?;
        let answer = answer.trim();
        let wanted = if answer.is_empty() { &suggested } else { answer };

        if let Some(code) = known_language(wanted).await? {
            break code;
        }

        console.warn(format!(
            "\"{wanted}\" is not in the list of languages. Use a code such as en, de or fr-CA."
        ));
    };

    if locale != current {
        let contents = std::fs::read_to_string(env_file).unwrap_or_default();
        std::fs::write(env_file, with_env_value(&contents, "APP_LOCALE", &locale))?;
        console.success(format!("Default language set to \"{locale}\"."));
    }

    if !Page::query().exists().await? && !User::query().exists().await? {
        update!(Locale::query().filter(Locale::code.ne(&locale)) { active: false }).await?;
    }
    update!(Locale::query().filter(Locale::code.eq(&locale)) { active: true }).await?;
    crate::localization::flush_locales().await;

    Ok(locale)
}

pub async fn known_language(code: &str) -> laravel::Result<Option<String>> {
    let wanted = code.trim().replace('_', "-");

    Ok(Locale::query()
        .get()
        .await?
        .into_iter()
        .map(|locale| locale.code)
        .find(|known| known.eq_ignore_ascii_case(&wanted)))
}

fn ensure_sqlite_folder(console: &mut Console) {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        return;
    };

    if create_sqlite_folder(&url, &laravel::config().app.base_path) {
        console.success("Create the SQLite database folder");
    }
}

pub fn create_sqlite_folder(url: &str, base: &Path) -> bool {
    let Some(path) = url.strip_prefix("sqlite://").or_else(|| url.strip_prefix("sqlite:")) else {
        return false;
    };
    let path = path.split('?').next().unwrap_or_default();

    if path.is_empty() || path == ":memory:" {
        return false;
    }

    base.join(path)
        .parent()
        .is_some_and(|folder| !folder.is_dir() && std::fs::create_dir_all(folder).is_ok())
}
