use laravel::console::{Console, command};
use laravel::hash::{self, Password};
use laravel::model::create;

use crate::models::{Role, User};
use crate::services::role_presets::DEVELOPER;
use crate::services::site_forms::is_email;

/// Create a new admin user
#[command("wireup:admin")]
async fn create_admin(
    /// The name to give the admin
    #[arg(long)]
    name: Option<String>,
    /// The email address they sign in with
    #[arg(long)]
    email: Option<String>,
    /// The password to set
    #[arg(long)]
    password: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    create_admin_user(name, email, password, console).await
}

pub async fn email_problem(email: &str) -> laravel::Result<Option<&'static str>> {
    Ok(if !is_email(email) {
        Some("That email address is not valid.")
    } else if email != email.to_lowercase() {
        Some("The email address must be lowercase.")
    } else if email.chars().count() > 255 {
        Some("The email address cannot be longer than 255 characters.")
    } else if User::query().filter(User::email.eq(email)).exists().await? {
        Some("An account with that email address already exists.")
    } else {
        None
    })
}

pub async fn create_admin_user(
    name: Option<String>,
    email: Option<String>,
    password: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    console.info("Create a new admin user");

    let filled = |value: Option<String>| {
        value
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    let (name, email, password) = (filled(name), filled(email), password.filter(|value| !value.is_empty()));
    let mut problems = Vec::new();

    if name.as_ref().is_some_and(|name| name.chars().count() > 255) {
        problems.push("The name cannot be longer than 255 characters.");
    }
    if let Some(email) = &email
        && let Some(problem) = email_problem(email).await?
    {
        problems.push(problem);
    }
    if password.as_ref().is_some_and(|password| password.chars().count() < 8) {
        problems.push("The password must be at least 8 characters.");
    }

    if !problems.is_empty() {
        for problem in &problems {
            console.error(problem);
        }

        return Err(laravel::Error::msg(problems.join(" ")));
    }

    let name = match name {
        Some(name) => name,
        None => console
            .ask("Enter name")
            .placeholder("Admin full name")
            .validate(|name: &String| {
                if name.trim().is_empty() {
                    Err("Enter a name.")
                } else if name.chars().count() > 255 {
                    Err("The name cannot be longer than 255 characters.")
                } else {
                    Ok(())
                }
            })
            .await?
            .trim()
            .to_owned(),
    };

    let email = match email {
        Some(email) => email,
        None => loop {
            let email = console
                .ask("Enter email")
                .placeholder("Admin email address")
                .await?
                .trim()
                .to_owned();

            match email_problem(&email).await? {
                Some(problem) => console.error(problem),
                None => break email,
            }
        },
    };

    let password = match password {
        Some(password) => password,
        None => loop {
            let password = console
                .password("Please enter your desired password")
                .validate(|password: &String| {
                    if password.chars().count() < 8 {
                        Err("The password must be at least 8 characters.")
                    } else {
                        Ok(())
                    }
                })
                .await?;
            let confirmation = console.password("Please confirm your password").await?;

            if password == confirmation {
                break password;
            }

            console.error("Passwords do not match. Please try again.");
        },
    };

    let role = Role::preset(DEVELOPER).await?;
    let user = create!(User {
        name: name,
        email: email,
        password: hash::make(&Password::from(password)).await?,
        role_id: role.id,
        active: true,
        email_verified_at: laravel::now(),
    })
    .await?;

    console.success("Admin user created.");
    console.line(format!("Name   {}", user.name));
    console.line(format!("Email  {}", user.email));
    console.line(format!("Role   {}", role.name));

    Ok(())
}
