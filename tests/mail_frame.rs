use app::services::error_reports::{self, CapturedError, ErrorReportEmail};
use app::services::mail_frame;
use app::services::settings;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

fn captured() -> CapturedError {
    CapturedError {
        r#type: "app::Broken".to_owned(),
        message: "Broken".to_owned(),
        file: "src/app.rs".to_owned(),
        line: 1,
        address: None,
        user_id: None,
        trace: Vec::new(),
    }
}

async fn set(key: &str, value: serde_json::Value) {
    settings::set([(key.to_owned(), value)]).await.unwrap();
}

#[laravel::test]
async fn emails_show_the_site_title_the_year_and_the_wire_up_logo_by_default(_: Application) {
    let mail = mail::fake();
    set("error_report_email", json!("dev@example.com")).await;
    set("title", json!({ "en": "Harbour Bakery" })).await;

    error_reports::record(captured()).await.unwrap();

    let year = laravel::now().year();
    mail.assert_sent_where::<ErrorReportEmail>(|email| {
        email.html().is_some_and(|html| {
            html.contains(&format!("&copy; {year} Harbour Bakery. All rights reserved."))
                && html.contains(r#"/mail/wire-up-logo.png" alt="Harbour Bakery" height="32""#)
        })
    });
}

#[laravel::test]
async fn the_mail_header_uses_a_raster_logo_and_the_name_for_an_svg(_: Application) {
    set("title", json!({ "en": "Harbour Bakery" })).await;

    set("logo_header", json!({ "source": "logos/harbour.png" })).await;
    let raster = mail_frame::current().await;
    assert_eq!(raster.logo_height, 50);
    assert!(
        raster
            .logo
            .as_deref()
            .is_some_and(|logo| logo.contains("logos/harbour.png") && logo.starts_with("http"))
    );

    set("logo_header", json!({ "source": "logos/harbour.SVG" })).await;
    let vector = mail_frame::current().await;
    assert_eq!((vector.logo, vector.name.as_str()), (None, "Harbour Bakery"));
}

#[laravel::test]
async fn only_mail_data_given_as_fields_gets_the_frame(_: Application) {
    let frame = mail_frame::current().await;

    assert_eq!(mail_frame::with_frame(&json!(["line"]), &frame), json!(["line"]));
    assert_eq!(
        mail_frame::with_frame(&json!({ "greeting": "Hello" }), &frame)["frame"]["name"],
        json!(frame.name)
    );
}

#[laravel::test]
async fn the_wire_up_mail_logo_is_served_from_the_binary(app: Application) {
    app.get(mail_frame::WIRE_UP_LOGO_PATH)
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
}
