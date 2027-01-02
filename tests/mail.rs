use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::Duration;

use app::models::{Role, User};
use app::services::mailer::{self, Encryption, Smtp, format_address, replace_from};
use app::services::settings;
use app::services::site_settings::SiteSettings;
use laravel::db::Json;
use laravel::http::client;
use laravel::mail::{self, Address, Message};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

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

    let logs = support::capture_logs();
    mail::to("ada@example.com")
        .cc("grace@example.com")
        .send(Message::new().subject("Logged").text("Body"))
        .await
        .unwrap();
    let logged = logs.lines_containing("Mail logged");
    assert_eq!(logged.len(), 1);
    assert!(logged[0].contains("to=\"ada@example.com\""), "{}", logged[0]);
    assert!(logged[0].contains("cc=\"grace@example.com\""), "{}", logged[0]);
    assert!(logged[0].contains("subject=\"Logged\""), "{}", logged[0]);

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

    for (provider, saved) in [("gmail", "abcdefghijklmnop"), ("custom", "abcd efgh ijkl mnop")] {
        app.put("/admin/settings/integrations/mail")
            .acting_as(&editor)
            .json(form(
                json!({ "provider": provider, "host": "smtp.acme.test", "port": 2525, "password": "abcd efgh ijkl mnop" }),
            ))
            .await
            .assert_redirect();
        assert_eq!(stored("mail_password").await, json!(saved), "{provider}");
    }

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
async fn the_from_address_must_be_on_a_public_domain(_app: Application) {
    use app::http::handlers::integrations::has_public_domain;

    for address in [
        "hello@wire-up-no-such-domain.invalid",
        "hello@acme.test",
        "hello@intranet.local",
        "hello@localhost",
        "hello@shop.example",
    ] {
        assert!(!has_public_domain(address), "{address}");
    }
    assert!(has_public_domain("hello@example.com"));
    assert!(has_public_domain("hello@no-address-record.example.com"));
}

fn resend_app() -> Application {
    app::testing::configure()
        .with_env("MAIL_MAILER", "resend")
        .with_env("RESEND_API_KEY", "re_test_key")
        .create()
}

#[laravel::test(app = resend_app)]
async fn a_server_mailer_takes_over_until_smtp_is_saved(_: Application) {
    let http = client::fake().with(
        "https://api.resend.com/*",
        client::response().json(json!({ "id": "sent-1" })),
    );

    assert_ne!(laravel::config().mail.default, mailer::MAILER);
    assert!(mailer::has_fallback_transport());
    assert!(SiteSettings::current().await.unwrap().mail_configured());

    mail::to("ada@example.com")
        .send(Message::new().subject("Through Resend").text("Body"))
        .await
        .unwrap();

    http.assert_sent(|request| request.url().starts_with("https://api.resend.com/"));
}

#[laravel::test]
async fn saved_smtp_settings_fill_in_sensible_defaults(_: Application) {
    settings::set([
        ("mail_host".to_owned(), json!("smtp.acme.test")),
        ("mail_port".to_owned(), json!(" 2525 ")),
        ("mail_username".to_owned(), json!("postmaster")),
        ("mail_password".to_owned(), json!("secret-12345678")),
        ("mail_encryption".to_owned(), json!("ssl")),
        ("mail_from_address".to_owned(), json!("owner@acme.test")),
        ("mail_from_name".to_owned(), json!("")),
    ])
    .await
    .unwrap();

    let smtp = Smtp::from_settings(&SiteSettings::current().await.unwrap()).unwrap();
    assert_eq!(smtp.port, 2525);
    assert_eq!(smtp.encryption, Encryption::Tls);
    assert_eq!(smtp.sender.name(), Some(laravel::config().app.name.as_str()));

    settings::set([("mail_port".to_owned(), json!(true))]).await.unwrap();
    let smtp = Smtp::from_settings(&SiteSettings::current().await.unwrap()).unwrap();
    assert_eq!(smtp.port, 587);
}

fn smtp_to(port: u16, encryption: Encryption, sender: Address) -> Smtp {
    Smtp {
        host: "127.0.0.1".to_owned(),
        port,
        encryption,
        username: String::new(),
        password: String::new(),
        sender,
        timeout: Duration::from_secs(5),
    }
}

#[laravel::test]
async fn smtp_over_ssl_reports_a_server_that_does_not_answer(_: Application) {
    let email = mail::render(Message::new().to("ada@example.com").subject("Hello").text("Body")).unwrap();

    let error = smtp_to(closed_port(), Encryption::Tls, Address::new("owner@acme.test"))
        .send(&email)
        .await
        .unwrap_err();

    assert!(!mailer::reason(&error).is_empty());
}

#[laravel::test]
async fn a_sender_without_a_name_is_sent_as_a_bare_address(_: Application) {
    let (port, transcript) = smtp_server();
    let email = mail::render(Message::new().to("ada@example.com").subject("Hello").text("Body")).unwrap();

    smtp_to(port, Encryption::None, Address::new("owner@acme.test"))
        .send(&email)
        .await
        .unwrap();
    let transcript = transcript.recv_timeout(Duration::from_secs(5)).unwrap();

    assert!(transcript.contains("MAIL FROM:<owner@acme.test>"), "{transcript}");
    assert!(transcript.contains("From: <owner@acme.test>\r\n"), "{transcript}");
}

#[laravel::test]
async fn smtp_refuses_a_recipient_it_cannot_address(_: Application) {
    let email = mail::render(
        Message::new()
            .to("\"ana\u{a0}lee\"@example.com")
            .subject("Hello")
            .text("Body"),
    )
    .unwrap();

    let error = smtp_to(closed_port(), Encryption::None, Address::new("owner@acme.test"))
        .send(&email)
        .await
        .unwrap_err();

    assert!(error.to_string().to_lowercase().contains("user"), "{error}");
}

fn hostless_app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "file:///srv/site")
        .create()
}

#[laravel::test(app = hostless_app)]
async fn smtp_greets_with_its_default_name_when_the_site_has_no_host(_: Application) {
    let (port, transcript) = smtp_server();
    let email = mail::render(Message::new().to("ada@example.com").subject("Hello").text("Body")).unwrap();

    smtp_to(
        port,
        Encryption::None,
        Address::new("owner@acme.test").with_name("Acme"),
    )
    .send(&email)
    .await
    .unwrap();
    let transcript = transcript.recv_timeout(Duration::from_secs(5)).unwrap();

    assert!(transcript.starts_with("EHLO "), "{transcript}");
    assert!(!transcript.lines().next().unwrap().contains("srv"), "{transcript}");
}

#[test]
fn long_failure_reasons_are_shortened_and_mail_without_a_from_header_is_left_alone() {
    let reason = mailer::reason(&laravel::Error::msg(format!("  {}  ", "x".repeat(300))));
    assert_eq!(reason.chars().count(), 201);
    assert!(reason.ends_with("x…"));
    assert_eq!(mailer::reason(&laravel::Error::msg(" short ")), "short");

    let sender = Address::new("owner@acme.test");
    assert_eq!(replace_from(b"Subject: Hi".to_vec(), &sender), b"Subject: Hi".to_vec());
    assert_eq!(
        replace_from(b"Subject: Hi\r\n\r\nFrom: body".to_vec(), &sender),
        b"Subject: Hi\r\n\r\nFrom: body".to_vec()
    );
}

#[laravel::test]
async fn the_mail_card_shows_the_saved_provider_port_and_contact_address(app: Application) {
    let viewer = user_with_abilities(&["settings.view"]).await;
    settings::set([
        ("mail_provider".to_owned(), json!("resend")),
        ("mail_port".to_owned(), json!(" 465 ")),
        ("mail_encryption".to_owned(), json!("ssl")),
        ("contact_email".to_owned(), json!("hello@acme.test")),
    ])
    .await
    .unwrap();

    app.get("/admin/settings/integrations")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("mail.connected", false)
        .equals("mail.test_recipient", "hello@acme.test")
        .equals("mail.form.provider", "resend")
        .equals("mail.form.port", 465)
        .equals("mail.form.encryption", "ssl");
}

#[laravel::test]
async fn mail_settings_refuse_a_missing_host_and_overlong_values(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;

    app.put("/admin/settings/integrations/mail")
        .acting_as(&editor)
        .json(form(
            json!({ "host": " ", "password": "p".repeat(501), "from_name": "n".repeat(101) }),
        ))
        .await
        .assert_invalid_messages(&[
            ("host", "Enter the SMTP host."),
            ("password", "The password or API key is too long."),
            ("from_name", "Keep the From name under 100 characters."),
        ]);
    assert_eq!(stored("mail_host").await, Value::Null);
}

#[laravel::test]
async fn an_ssl_test_send_reports_why_it_failed(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;

    let response = app
        .post("/admin/settings/integrations/mail/test")
        .acting_as(&editor)
        .json(form(json!({ "encryption": "ssl" })))
        .await;
    let toast = response.session("toast").unwrap();

    assert_eq!(toast["variant"], "danger");
    assert_eq!(toast["duration"], 8000);
    assert!(
        toast["text"].as_str().unwrap().starts_with("Sending failed: "),
        "{toast}"
    );
}

#[laravel::test]
async fn a_blank_password_tests_with_the_saved_one_only_for_the_same_host(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    save_smtp(closed_port()).await;

    let response = app
        .post("/admin/settings/integrations/mail/test")
        .acting_as(&editor)
        .json(form(json!({ "password": "" })))
        .await;
    response.assert_valid(&["password"]);
    assert!(
        response.session("toast").unwrap()["text"]
            .as_str()
            .unwrap()
            .starts_with("Sending failed: ")
    );

    app.post("/admin/settings/integrations/mail/test")
        .acting_as(&editor)
        .json(form(json!({ "password": "", "host": "smtp.example.com" })))
        .await
        .assert_invalid_messages(&[("password", "Enter the password or API key.")]);
}
