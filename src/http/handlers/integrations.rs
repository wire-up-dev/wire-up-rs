use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::mail::{self, Address, Mailable, Message};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{InvalidInput, ValidRequest};
use laravel::view::{data, view};
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::integrations::MAIL_DISCONNECTS;
use crate::localization::{t, t_with};
use crate::models::User;
use crate::services::mail_frame::{self, MailFrame};
use crate::services::mailer::{self, Encryption, Smtp};
use crate::services::settings;
use crate::services::site_settings::SiteSettings;

const TEST_LIMIT: Limit = Limit::per_minute(5);

pub struct MailProvider {
    pub key: &'static str,
    pub label: &'static str,
    pub host: &'static str,
    pub port: u16,
    pub encryption: &'static str,
    pub username: &'static str,
}

pub const MAIL_PROVIDERS: [MailProvider; 6] = [
    MailProvider {
        key: "gmail",
        label: "Gmail",
        host: "smtp.gmail.com",
        port: 587,
        encryption: "tls",
        username: "",
    },
    MailProvider {
        key: "sendgrid",
        label: "SendGrid",
        host: "smtp.sendgrid.net",
        port: 587,
        encryption: "tls",
        username: "apikey",
    },
    MailProvider {
        key: "mailgun",
        label: "Mailgun",
        host: "smtp.mailgun.org",
        port: 587,
        encryption: "tls",
        username: "",
    },
    MailProvider {
        key: "mandrill",
        label: "Mandrill",
        host: "smtp.mandrillapp.com",
        port: 587,
        encryption: "tls",
        username: "",
    },
    MailProvider {
        key: "resend",
        label: "Resend",
        host: "smtp.resend.com",
        port: 465,
        encryption: "ssl",
        username: "resend",
    },
    MailProvider {
        key: "custom",
        label: "Custom SMTP",
        host: "",
        port: 587,
        encryption: "tls",
        username: "",
    },
];

#[laravel::input]
#[validate(anyone)]
pub struct MailSettings {
    provider: Option<String>,
    host: Option<String>,
    port: Option<i64>,
    username: Option<String>,
    password: Option<String>,
    encryption: Option<String>,
    from_address: Option<String>,
    from_name: Option<String>,
}

struct ValidMail {
    provider: String,
    host: String,
    port: u16,
    username: String,
    password: String,
    encryption: String,
    from_address: String,
    from_name: String,
}

fn is_host(host: &str) -> bool {
    !host.is_empty()
        && host
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '-'))
}

async fn is_email(value: &str) -> bool {
    let input = serde_json::Map::from_iter([("email".to_owned(), Value::from(value))]);

    laravel::validation::Rules::new()
        .field("email", [laravel::validation::Rule::email()])
        .validate(&input)
        .await
        .is_ok()
}

const RESERVED_TOP_LEVEL_DOMAINS: [&str; 5] = ["example", "invalid", "local", "localhost", "test"];

pub async fn domain_receives_mail(address: &str) -> bool {
    let domain = address
        .rsplit_once('@')
        .map_or("", |(_, domain)| domain)
        .trim_end_matches('.')
        .to_lowercase();
    let Some((_, top_level)) = domain.rsplit_once('.') else {
        return false;
    };
    if RESERVED_TOP_LEVEL_DOMAINS.contains(&top_level) {
        return false;
    }

    match tokio::time::timeout(
        std::time::Duration::from_secs(3),
        tokio::net::lookup_host((domain.as_str(), 25)),
    )
    .await
    {
        Ok(Ok(mut addresses)) => addresses.next().is_some(),
        Ok(Err(_)) => false,
        Err(_) => true,
    }
}

async fn validate(form: &MailSettings, settings: &SiteSettings) -> laravel::Result<ValidMail> {
    let mut errors = InvalidInput::new();
    let text = |value: &Option<String>| value.as_deref().unwrap_or_default().trim().to_owned();
    let provider = text(&form.provider);
    let host = text(&form.host);
    let from_address = text(&form.from_address);
    let username = text(&form.username);
    let from_name = text(&form.from_name);
    let encryption = text(&form.encryption);
    let saved_password = settings.string("mail_password");
    let password = match text(&form.password).as_str() {
        "" if !saved_password.is_empty() && host == settings.string("mail_host") => saved_password,
        typed if provider == "gmail" => typed.split_whitespace().collect(),
        typed => typed.to_owned(),
    };

    if !MAIL_PROVIDERS.iter().any(|preset| preset.key == provider) {
        errors.add("provider", t("Choose a provider.").await);
    }
    if host.is_empty() {
        errors.add("host", t("Enter the SMTP host.").await);
    } else if host.len() > 255 || !is_host(&host) {
        errors.add("host", t("Enter a valid SMTP host, like smtp.example.com.").await);
    }
    let port = form
        .port
        .and_then(|port| u16::try_from(port).ok())
        .filter(|port| *port > 0);
    if port.is_none() {
        errors.add("port", t("Enter a port between 1 and 65535.").await);
    }
    if username.is_empty() || username.len() > 255 {
        errors.add("username", t("Enter the username.").await);
    }
    if password.is_empty() {
        errors.add("password", t("Enter the password or API key.").await);
    } else if password.len() > 500 {
        errors.add("password", t("The password or API key is too long.").await);
    }
    if !matches!(encryption.as_str(), "tls" | "ssl") {
        errors.add("encryption", t("Encryption must be TLS or SSL.").await);
    }
    if from_address.is_empty()
        || from_address.len() > 255
        || !is_email(&from_address).await
        || !domain_receives_mail(&from_address).await
    {
        errors.add("from_address", t("Enter a valid From email address.").await);
    }
    if from_name.is_empty() {
        errors.add("from_name", t("Enter the From name.").await);
    } else if from_name.chars().count() > 100 {
        errors.add("from_name", t("Keep the From name under 100 characters.").await);
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(ValidMail {
        provider,
        host,
        port: port.unwrap_or(587),
        username,
        password,
        encryption,
        from_address,
        from_name,
    })
}

fn last_four(saved: &str) -> String {
    if saved.is_empty() {
        return String::new();
    }

    let characters: Vec<char> = saved.chars().collect();
    format!(
        "…{}",
        characters[characters.len().saturating_sub(4)..]
            .iter()
            .collect::<String>()
    )
}

fn mail_connected(settings: &SiteSettings) -> bool {
    !settings.string("mail_password").is_empty()
}

fn test_recipient(settings: &SiteSettings, user: &User) -> String {
    let contact = settings.contact_email();

    if contact.is_empty() {
        user.email.clone()
    } else {
        contact
    }
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let saved_provider = settings.string("mail_provider");
    let provider = if MAIL_PROVIDERS.iter().any(|preset| preset.key == saved_provider) {
        saved_provider
    } else {
        "gmail".to_owned()
    };
    let port = match settings.get("mail_port") {
        Some(Value::Number(number)) => number.as_u64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        _ => None,
    }
    .unwrap_or(587);
    let encryption = match settings.string("mail_encryption").as_str() {
        "ssl" => "ssl",
        _ => "tls",
    };
    let mut providers = Vec::new();
    for preset in &MAIL_PROVIDERS {
        providers.push(json!({
            "key": preset.key,
            "label": if preset.key == "custom" { t(preset.label).await } else { preset.label.to_owned() },
            "host": preset.host,
            "port": preset.port,
            "encryption": preset.encryption,
            "username": preset.username,
        }));
    }

    Ok(inertia::render(
        "Settings/Integrations",
        props! {
            mail => json!({
                "connected": mail_connected(&settings),
                "password_hint": last_four(&settings.string("mail_password")),
                "test_recipient": test_recipient(&settings, &viewer),
                "providers": providers,
                "form": {
                    "provider": provider,
                    "host": settings.string("mail_host"),
                    "port": port,
                    "username": settings.string("mail_username"),
                    "password": "",
                    "encryption": encryption,
                    "from_address": settings.string("mail_from_address"),
                    "from_name": settings.string("mail_from_name"),
                },
            }),
            cards => crate::http::handlers::app_integrations::props(&settings).await,
            unreadable => settings::unreadable_integrations().await?,
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

pub async fn update_mail(auth: Auth<User>, form: ValidRequest<MailSettings>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let valid = validate(&form, &SiteSettings::current().await?).await?;

    settings::update([
        ("mail_provider".to_owned(), json!(valid.provider)),
        ("mail_host".to_owned(), json!(valid.host)),
        ("mail_port".to_owned(), json!(valid.port)),
        ("mail_username".to_owned(), json!(valid.username)),
        ("mail_password".to_owned(), json!(valid.password)),
        ("mail_encryption".to_owned(), json!(valid.encryption)),
        ("mail_from_address".to_owned(), json!(valid.from_address)),
        ("mail_from_name".to_owned(), json!(valid.from_name)),
    ])
    .await?;

    Ok(Redirect::back().with("toast", toast(t("Email connected.").await, "success", None)))
}

pub async fn disconnect_mail(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;

    settings::update(MAIL_DISCONNECTS.map(|key| (key.to_owned(), json!("")))).await?;

    Ok(Redirect::back().with("toast", toast(t("Disconnected.").await, "success", None)))
}

pub struct IntegrationTestEmail {
    pub recipient: String,
    pub from: Address,
    pub brand: String,
    pub subject: String,
    pub frame: MailFrame,
    pub heading: String,
    pub body: String,
    pub regards: String,
}

impl Mailable for IntegrationTestEmail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .from(self.from.clone())
            .to(self.recipient.as_str())
            .subject(self.subject.clone())
            .view(view(
                "mail.integration-test",
                data! { frame => self.frame,
                    heading => self.heading,
                    body => self.body,
                    regards => self.regards,
                    brand => self.brand,
                },
            )))
    }
}

pub async fn test_mail(auth: Auth<User>, form: ValidRequest<MailSettings>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;
    let settings = SiteSettings::current().await?;
    let valid = validate(&form, &settings).await?;
    let key = format!("integration-test:{}", user.id);

    if rate_limit::check(&key, TEST_LIMIT).await?.is_err() {
        return Ok(Redirect::back().with(
            "toast",
            toast(
                t("That’s a lot of tests. Please wait a moment and try again.").await,
                "warning",
                None,
            ),
        ));
    }
    rate_limit::hit(&key, TEST_LIMIT).await?;

    let brand = settings.brand_name();
    let recipient = test_recipient(&settings, &user);
    let from = Address::new(valid.from_address.as_str()).with_name(valid.from_name.as_str());
    let email = IntegrationTestEmail {
        frame: mail_frame::current().await,
        recipient: recipient.clone(),
        from: from.clone(),
        subject: t_with("Test email from :site", &[("site", &brand)]).await,
        heading: t("Your email settings work").await,
        body: t_with(
            "This is a test message sent from :site. Now that it has reached you, form notifications and system email will too.",
            &[("site", &brand)],
        )
        .await,
        regards: t("Regards,").await,
        brand,
    };
    let smtp = Smtp {
        host: valid.host,
        port: valid.port,
        encryption: if valid.encryption == "ssl" {
            Encryption::Tls
        } else {
            Encryption::StartTls
        },
        username: valid.username,
        password: valid.password,
        sender: from,
        timeout: std::time::Duration::from_secs(mailer::TEST_SECONDS),
    };

    let result = match mail::render(email) {
        Ok(rendered) => smtp.send(&rendered).await,
        Err(error) => Err(error),
    };
    let message = match result {
        Ok(_) => toast(
            t_with("Test email sent to :email.", &[("email", &recipient)]).await,
            "success",
            None,
        ),
        Err(error) => toast(
            t_with("Sending failed: :reason", &[("reason", &mailer::reason(&error))]).await,
            "danger",
            Some(8000),
        ),
    };

    Ok(Redirect::back().with("toast", message))
}
