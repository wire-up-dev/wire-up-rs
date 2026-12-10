use std::time::Duration;

use laravel::config::mail::{Mail, MailerConfig};
use laravel::mail::{Address, Drivers, Email, SentMessage, Transport};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

use crate::services::site_settings::SiteSettings;

pub const DRIVER: &str = "wireup";
pub const MAILER: &str = "site";
const FAILOVER: &str = "site-failover";
const SEND_SECONDS: u64 = 30;
pub const TEST_SECONDS: u64 = 15;

#[derive(Debug, Clone, Copy)]
struct SiteMailerSettings {
    logs_when_unconfigured: bool,
}

pub fn configure(mail: &mut Mail) {
    let fallback = mail.default.clone();
    let logs_when_unconfigured = matches!(mail.mailers.get(&fallback), Some(MailerConfig::Log));

    mail.add_mailer(
        MAILER,
        MailerConfig::custom(DRIVER).settings(SiteMailerSettings { logs_when_unconfigured }),
    );

    if logs_when_unconfigured {
        mail.default = MAILER.to_owned();
    } else {
        mail.add_mailer(FAILOVER, MailerConfig::failover([MAILER, fallback.as_str()]));
        mail.default = FAILOVER.to_owned();
    }
}

pub fn has_fallback_transport() -> bool {
    laravel::config().mail.default != MAILER
}

pub fn register(drivers: &mut Drivers) {
    drivers.extend(DRIVER, |_, definition| async move {
        let settings = *definition.settings::<SiteMailerSettings>()?;

        Ok(SiteTransport {
            logs_when_unconfigured: settings.logs_when_unconfigured,
        })
    });
}

struct SiteTransport {
    logs_when_unconfigured: bool,
}

impl Transport for SiteTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let settings = SiteSettings::current().await?;

        match Smtp::from_settings(&settings) {
            Some(smtp) => smtp.send(email).await,
            None if self.logs_when_unconfigured => {
                log(email);
                Ok(SentMessage::default())
            }
            None => Err(laravel::Error::msg("Email isn’t set up on this site.")),
        }
    }
}

fn log(email: &Email) {
    let recipients = |addresses: &[Address]| addresses.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");

    tracing::info!(
        target: "laravel::mail",
        id = email.id(),
        from = %email.from(),
        to = recipients(email.to()),
        cc = recipients(email.cc()),
        bcc = recipients(email.bcc()),
        subject = email.subject(),
        attachments = email.attachments().len(),
        text = email.text(),
        "Mail logged",
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encryption {
    StartTls,
    Tls,
    None,
}

#[derive(Debug, Clone)]
pub struct Smtp {
    pub host: String,
    pub port: u16,
    pub encryption: Encryption,
    pub username: String,
    pub password: String,
    pub sender: Address,
    pub timeout: Duration,
}

impl Smtp {
    pub fn from_settings(settings: &SiteSettings) -> Option<Self> {
        if !settings.smtp_settings_complete() {
            return None;
        }

        let from_name = settings.string("mail_from_name");
        let port = match settings.get("mail_port") {
            Some(serde_json::Value::Number(number)) => number.as_u64(),
            Some(serde_json::Value::String(text)) => text.trim().parse().ok(),
            _ => None,
        }
        .and_then(|port| u16::try_from(port).ok())
        .filter(|port| *port > 0)
        .unwrap_or(587);

        Some(Self {
            host: settings.string("mail_host"),
            port,
            encryption: if settings.string("mail_encryption") == "ssl" {
                Encryption::Tls
            } else {
                Encryption::StartTls
            },
            username: settings.string("mail_username"),
            password: settings.string("mail_password"),
            sender: Address::new(settings.string("mail_from_address")).with_name(if from_name.is_empty() {
                laravel::config().app.name.clone()
            } else {
                from_name
            }),
            timeout: Duration::from_secs(SEND_SECONDS),
        })
    }

    fn transport(&self) -> laravel::Result<AsyncSmtpTransport<Tokio1Executor>> {
        let tls = || TlsParameters::new(self.host.clone()).map_err(failure);
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(self.host.as_str())
            .port(self.port)
            .timeout(Some(self.timeout))
            .tls(match self.encryption {
                Encryption::Tls => Tls::Wrapper(tls()?),
                Encryption::StartTls => Tls::Required(tls()?),
                Encryption::None => Tls::None,
            });

        if let Some(host) = laravel::config()
            .app
            .url
            .split("://")
            .nth(1)
            .and_then(|rest| rest.split(['/', ':']).next().filter(|host| !host.is_empty()))
        {
            builder = builder.hello_name(ClientId::Domain(host.to_owned()));
        }
        if !self.username.is_empty() {
            builder = builder.credentials(Credentials::new(self.username.clone(), self.password.clone()));
        }

        Ok(builder.build())
    }

    pub async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let defaults = &laravel::config().mail.from;
        let sender = if email.from().email().eq_ignore_ascii_case(defaults.email()) {
            let name = email
                .from()
                .name()
                .filter(|name| Some(*name) != defaults.name() && !name.is_empty())
                .or(self.sender.name());
            match name {
                Some(name) => Address::new(self.sender.email()).with_name(name),
                None => Address::new(self.sender.email()),
            }
        } else {
            email.from().clone()
        };

        let mime = replace_from(email.to_mime().await?, &sender);
        let envelope = lettre::address::Envelope::new(
            Some(parse_address(sender.email())?),
            email
                .to()
                .iter()
                .chain(email.cc())
                .chain(email.bcc())
                .map(|address| parse_address(address.email()))
                .collect::<laravel::Result<Vec<_>>>()?,
        )
        .map_err(failure)?;

        self.transport()?.send_raw(&envelope, &mime).await.map_err(failure)?;

        Ok(SentMessage::new(email.id()))
    }
}

fn parse_address(email: &str) -> laravel::Result<lettre::Address> {
    email.parse().map_err(failure)
}

fn failure(error: impl std::fmt::Display) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}

pub fn reason(error: &laravel::Error) -> String {
    let text = error.to_string();
    let text = text.trim();

    if text.chars().count() > 200 {
        format!("{}…", text.chars().take(200).collect::<String>())
    } else {
        text.to_owned()
    }
}

pub fn format_address(address: &Address) -> String {
    match address.name().filter(|name| !name.trim().is_empty()) {
        None => format!("<{}>", address.email()),
        Some(name)
            if name
                .bytes()
                .all(|byte| (0x20..0x7f).contains(&byte) && byte != b'"' && byte != b'\\') =>
        {
            format!("\"{name}\" <{}>", address.email())
        }
        Some(name) => {
            let encoded: String = name
                .bytes()
                .map(|byte| match byte {
                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => (byte as char).to_string(),
                    b' ' => "_".to_owned(),
                    _ => format!("={byte:02X}"),
                })
                .collect();
            format!("=?utf-8?Q?{encoded}?= <{}>", address.email())
        }
    }
}

fn find_line_break(bytes: &[u8]) -> Option<usize> {
    bytes.windows(2).position(|window| window == b"\r\n")
}

fn header_end(mime: &[u8], start: usize, limit: usize) -> usize {
    let mut end = start;

    while let Some(offset) = find_line_break(&mime[end..limit]) {
        end += offset;
        if end + 2 < limit && matches!(mime[end + 2], b' ' | b'\t') {
            end += 2;
        } else {
            return end;
        }
    }

    limit
}

pub fn replace_from(mime: Vec<u8>, sender: &Address) -> Vec<u8> {
    let limit = mime
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap_or(mime.len());
    let mut start = 0;

    while start < limit {
        let end = header_end(&mime, start, limit);

        if mime
            .get(start..start + 5)
            .is_some_and(|name| name.eq_ignore_ascii_case(b"from:"))
        {
            let mut replaced = Vec::with_capacity(mime.len());
            replaced.extend_from_slice(&mime[..start]);
            replaced.extend_from_slice(format!("From: {}", format_address(sender)).as_bytes());
            replaced.extend_from_slice(&mime[end..]);
            return replaced;
        }

        start = end + 2;
    }

    mime
}
