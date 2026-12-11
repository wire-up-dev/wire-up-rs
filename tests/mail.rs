use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::Duration;

use app::models::{Role, User};
use app::services::mailer::{self, Encryption, Smtp, format_address, replace_from};
use app::services::settings;
use app::services::site_settings::SiteSettings;
use laravel::db::Json;
use laravel::mail::{self, Address, Message};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn smtp_server() -> (u16, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sender, receiver) = mpsc::channel();

    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        let mut transcript = String::new();
        let mut in_data = false;
        writer.write_all(b"220 test ESMTP\r\n").unwrap();

        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            transcript.push_str(&line);

            if in_data {
                if line == ".\r\n" {
                    in_data = false;
                    writer.write_all(b"250 OK queued\r\n").unwrap();
                }
                continue;
            }

            let command = line.to_ascii_uppercase();
            if command.starts_with("EHLO") || command.starts_with("HELO") {
                writer.write_all(b"250-test\r\n250 8BITMIME\r\n").unwrap();
            } else if command.starts_with("DATA") {
                in_data = true;
                writer.write_all(b"354 go ahead\r\n").unwrap();
            } else if command.starts_with("QUIT") {
                writer.write_all(b"221 bye\r\n").ok();
                break;
            } else {
                writer.write_all(b"250 OK\r\n").unwrap();
            }
        }

        sender.send(transcript).ok();
    });

    (port, receiver)
}

fn closed_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

async fn user_with_abilities(abilities: &[&str]) -> User {
    let abilities: Vec<String> = abilities.iter().map(|ability| (*ability).to_owned()).collect();
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(abilities.clone())))
        .create()
        .await
        .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn stored(key: &str) -> Value {
    settings::uncached(&[key])
        .await
        .unwrap()
        .remove(key)
        .unwrap_or(Value::Null)
}

async fn save_smtp(port: u16) {
    settings::set([
        ("mail_host".to_owned(), json!("127.0.0.1")),
        ("mail_port".to_owned(), json!(port)),
        ("mail_username".to_owned(), json!("postmaster")),
        ("mail_password".to_owned(), json!("secret-12345678")),
        ("mail_encryption".to_owned(), json!("tls")),
        ("mail_from_address".to_owned(), json!("owner@acme.test")),
        ("mail_from_name".to_owned(), json!("Acme Studio")),
    ])
    .await
    .unwrap();
}

fn form(overrides: Value) -> Value {
    let mut form = json!({
        "provider": "custom",
        "host": "127.0.0.1",
        "port": closed_port(),
        "username": "postmaster",
        "password": "secret-12345678",
        "encryption": "tls",
        "from_address": "owner@example.com",
        "from_name": "Acme Studio",
    });
    for (key, value) in overrides.as_object().unwrap() {
        form[key] = value.clone();
    }

    form
}

#[test]
fn sender_headers_are_encoded_and_swapped_in() {
    let plain = Address::new("owner@acme.test").with_name("Acme Studio");
    let accented = Address::new("owner@acme.test").with_name("Café \"Ana\"");

    assert_eq!(format_address(&plain), "\"Acme Studio\" <owner@acme.test>");
    assert_eq!(format_address(&Address::new("owner@acme.test")), "<owner@acme.test>");
    assert_eq!(
        format_address(&accented),
        "=?utf-8?Q?Caf=C3=A9_=22Ana=22?= <owner@acme.test>"
    );

    let mime =
        b"Message-ID: <1@x>\r\nFrom: \"Wire Up\"\r\n <hello@example.com>\r\nSubject: Hi\r\n\r\nFrom: body stays\r\n"
            .to_vec();
    let replaced = String::from_utf8(replace_from(mime, &plain)).unwrap();

    assert_eq!(
        replaced,
        "Message-ID: <1@x>\r\nFrom: \"Acme Studio\" <owner@acme.test>\r\nSubject: Hi\r\n\r\nFrom: body stays\r\n"
    );
}

#[laravel::test]
async fn smtp_sends_every_recipient_from_the_saved_sender(_: Application) {
    let (port, transcript) = smtp_server();
    let email = mail::render(
        Message::new()
            .to("ada@example.com")
            .cc("grace@example.com")
            .bcc("audit@example.com")
            .subject("Hello")
            .text("Plain body"),
    )
    .unwrap();
    let smtp = Smtp {
        host: "127.0.0.1".to_owned(),
        port,
        encryption: Encryption::None,
        username: String::new(),
        password: String::new(),
        sender: Address::new("owner@acme.test").with_name("Acme Studio"),
        timeout: Duration::from_secs(5),
    };

    smtp.send(&email).await.unwrap();
    let transcript = transcript.recv_timeout(Duration::from_secs(5)).unwrap();

    assert!(transcript.contains("MAIL FROM:<owner@acme.test>"), "{transcript}");
    for recipient in ["ada@example.com", "grace@example.com", "audit@example.com"] {
        assert!(transcript.contains(&format!("RCPT TO:<{recipient}>")), "{transcript}");
    }
    assert!(
        transcript.contains("From: \"Acme Studio\" <owner@acme.test>\r\n"),
        "{transcript}"
    );
    assert!(!transcript.contains("audit@example.com>\r\nSubject"));
    assert!(!transcript.to_ascii_lowercase().contains("\r\nbcc:"));
    assert!(transcript.contains("Plain body"));
}

#[laravel::test]
async fn the_site_mailer_logs_until_smtp_is_saved_then_never_hides_failures(_: Application) {
    assert_eq!(laravel::config().mail.default, mailer::MAILER);
    assert!(!mailer::has_fallback_transport());
    assert!(!SiteSettings::current().await.unwrap().mail_configured());

    mail::to("ada@example.com")
        .send(Message::new().subject("Logged").text("Body"))
        .await
        .unwrap();

    save_smtp(closed_port()).await;

    assert!(SiteSettings::current().await.unwrap().mail_configured());
    assert!(
        mail::to("ada@example.com")
            .send(Message::new().subject("Refused").text("Body"))
            .await
            .is_err()
    );
}

#[laravel::test]
async fn viewers_see_the_mail_card_but_cannot_change_it(app: Application) {
    let viewer = user_with_abilities(&["settings.view"]).await;
    save_smtp(587).await;

    app.get("/admin/settings/integrations")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Integrations")
        .equals("can_edit", false)
        .equals("mail.connected", true)
        .equals("mail.password_hint", "…5678")
        .equals("mail.form.password", "")
        .equals("mail.form.from_name", "Acme Studio")
        .equals("mail.providers.4.host", "smtp.resend.com");

    app.put("/admin/settings/integrations/mail")
        .acting_as(&viewer)
        .json(form(json!({})))
        .await
        .assert_forbidden();
    app.delete("/admin/settings/integrations/mail")
        .acting_as(&viewer)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn editors_save_mail_settings_with_friendly_errors(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;

    app.put("/admin/settings/integrations/mail")
        .acting_as(&editor)
        .json(json!({
            "provider": "pigeon",
            "host": "smtp example.com",
            "port": 70000,
            "username": "",
            "password": "",
            "encryption": "none",
            "from_address": "not-an-email",
            "from_name": "",
        }))
        .await
        .assert_invalid_messages(&[
            ("provider", "Choose a provider."),
            ("host", "Enter a valid SMTP host, like smtp.example.com."),
            ("port", "Enter a port between 1 and 65535."),
            ("username", "Enter the username."),
            ("password", "Enter the password or API key."),
            ("encryption", "Encryption must be TLS or SSL."),
            ("from_address", "Enter a valid From email address."),
            ("from_name", "Enter the From name."),
        ]);

    let saved = app
        .put("/admin/settings/integrations/mail")
        .acting_as(&editor)
        .json(form(json!({ "host": " smtp.acme.test ", "port": 2525 })))
        .await;
    saved.assert_redirect();
    assert_eq!(saved.session("toast").unwrap()["text"], "Email connected.");

    assert_eq!(stored("mail_host").await, json!("smtp.acme.test"));
    assert_eq!(stored("mail_port").await, json!(2525));
    assert_eq!(stored("mail_password").await, json!("secret-12345678"));

    app.put("/admin/settings/integrations/mail")
        .acting_as(&editor)
        .json(form(
            json!({ "host": "smtp.acme.test", "port": 2525, "password": "", "from_name": "Acme" }),
        ))
        .await
        .assert_redirect();
    assert_eq!(stored("mail_password").await, json!("secret-12345678"));
    assert_eq!(stored("mail_from_name").await, json!("Acme"));

    app.put("/admin/settings/integrations/mail")
        .acting_as(&editor)
        .json(form(json!({ "host": "smtp.other.test", "password": "" })))
        .await
        .assert_invalid_messages(&[("password", "Enter the password or API key.")]);

    let disconnected = app.delete("/admin/settings/integrations/mail").acting_as(&editor).await;
    assert_eq!(disconnected.session("toast").unwrap()["text"], "Disconnected.");
    for key in [
        "mail_host",
        "mail_username",
        "mail_password",
        "mail_from_address",
        "mail_from_name",
    ] {
        assert_eq!(stored(key).await, json!(""), "{key}");
    }
    assert_eq!(stored("mail_port").await, json!(2525));
    assert!(!SiteSettings::current().await.unwrap().mail_configured());
}

#[laravel::test]
async fn test_sends_report_failures_and_are_rate_limited(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;

    for _ in 0..5 {
        let response = app
            .post("/admin/settings/integrations/mail/test")
            .acting_as(&editor)
            .json(form(json!({})))
            .await;
        let toast = response.session("toast").unwrap();

        assert_eq!(toast["variant"], "danger");
        assert!(
            toast["text"].as_str().unwrap().starts_with("Sending failed: "),
            "{toast}"
        );
    }

    let limited = app
        .post("/admin/settings/integrations/mail/test")
        .acting_as(&editor)
        .json(form(json!({})))
        .await;
    assert_eq!(limited.session("toast").unwrap()["variant"], "warning");
    assert_eq!(stored("mail_host").await, Value::Null);
}

#[laravel::test]
async fn the_from_address_must_be_on_a_domain_that_can_receive_mail(_app: Application) {
    use app::http::handlers::integrations::domain_receives_mail;

    for address in [
        "hello@wire-up-no-such-domain.invalid",
        "hello@acme.test",
        "hello@intranet.local",
        "hello@localhost",
        "hello@shop.example",
    ] {
        assert!(!domain_receives_mail(address).await, "{address}");
    }
    assert!(domain_receives_mail("hello@example.com").await);
}
