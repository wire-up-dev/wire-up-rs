use app::models::{ContentStatus, HasTranslations, Page, Record};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

use crate::drafts::{live, product, product_type, user_with};

fn at(hours: i64) -> String {
    (laravel::now() + hours.hours())
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

async fn dated_page(title: &str, starts: i64, ends: Option<i64>) -> Page {
    let mut page = live(title).await;
    let mut metadata = page.metadata.clone().unwrap();
    if let Some(ends) = ends {
        metadata["unpublish_at"] = json!(at(ends));
    }
    update!(page {
        published_at: laravel::now() + starts.hours(),
        metadata: Some(metadata)
    })
    .await
    .unwrap();

    page
}

async fn dated_product(record: &mut Record, starts: i64, ends: Option<i64>) {
    let mut metadata = record.metadata.clone().unwrap();
    if let Some(ends) = ends {
        metadata["unpublish_at"] = json!(at(ends));
    }
    update!(record {
        published_at: laravel::now() + starts.hours(),
        metadata: Some(metadata)
    })
    .await
    .unwrap();
}

fn titles(response: &TestResponse, rows: &str) -> Vec<String> {
    response
        .assert_ok()
        .assert_inertia()
        .prop(rows)
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["title"].as_str().unwrap().to_owned())
        .collect()
}

#[laravel::test]
async fn the_pages_list_shows_when_items_go_live_and_come_down(app: Application) {
    let editor = user_with("editor").await;
    app.travel_to("2026-12-10T12:00:00Z".parse::<Timestamp>().unwrap());
    dated_page("Always", -2, None).await;
    dated_page("Leaving", -2, Some(48)).await;
    dated_page("Coming", 24, Some(72)).await;
    dated_page("Gone", -48, Some(-24)).await;
    let mut draft = dated_page("Draft", -2, Some(48)).await;
    update!(draft {
        status: ContentStatus::Draft
    })
    .await
    .unwrap();

    let response = app.get("/admin/pages").acting_as(&editor).await;
    let rows = response
        .assert_ok()
        .assert_inertia()
        .prop("pages.data")
        .unwrap()
        .clone();
    let date_of = |title: &str| -> Value {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|row| row["title"] == title)
            .unwrap()["publishing_date"]
            .clone()
    };

    assert_eq!(date_of("Always"), Value::Null);
    assert_eq!(date_of("Draft"), Value::Null);
    assert_eq!(
        date_of("Leaving"),
        json!({ "kind": "ends", "at": "2026-12-12T12:00:00Z" })
    );
    assert_eq!(
        date_of("Coming"),
        json!({ "kind": "starts", "at": "2026-12-11T12:00:00Z" })
    );
    assert_eq!(
        date_of("Gone"),
        json!({ "kind": "ended", "at": "2026-12-09T12:00:00Z" })
    );
}

#[laravel::test]
async fn pages_with_a_coming_date_are_listed_soonest_first(app: Application) {
    let editor = user_with("editor").await;
    dated_page("Ends second", -2, Some(72)).await;
    dated_page("Ends first", -2, Some(24)).await;
    dated_page("Starts second", 48, Some(96)).await;
    dated_page("Starts first", 24, None).await;
    dated_page("Always", -2, None).await;
    dated_page("Gone", -48, Some(-24)).await;
    let list = async |query: &str| {
        let response = app.get(format!("/admin/pages?{query}")).acting_as(&editor).await;
        titles(&response, "pages.data")
    };

    assert_eq!(list("status=ending").await, ["Ends first", "Ends second"]);
    assert_eq!(
        list("status=ending&sort=created_at&direction=desc").await,
        ["Ends first", "Ends second"]
    );
    assert_eq!(
        list("status=ending&sort=title&direction=desc").await,
        ["Ends second", "Ends first"]
    );
    assert_eq!(list("status=scheduled").await, ["Starts first", "Starts second"]);
    let mut published = list("status=published").await;
    published.sort();
    assert_eq!(published, ["Always", "Ends first", "Ends second"]);
}

#[laravel::test]
async fn records_show_their_dates_and_export_them(app: Application) {
    let editor = user_with("owner").await;
    app.travel_to("2026-12-10T12:00:00Z".parse::<Timestamp>().unwrap());
    let products = product_type(false).await;
    for (title, starts, ends) in [
        ("Lamp", -2, Some(72)),
        ("Chair", -2, Some(24)),
        ("Stool", 48, None),
        ("Bench", 24, None),
    ] {
        dated_product(&mut product(&products, title).await, starts, ends).await;
    }
    let list = async |query: &str| {
        let response = app
            .get(format!("/admin/records/products?{query}"))
            .acting_as(&editor)
            .await;
        titles(&response, "records.data")
    };

    assert_eq!(list("status=ending").await, ["Chair", "Lamp"]);
    assert_eq!(list("status=scheduled").await, ["Bench", "Stool"]);
    app.get("/admin/records/products?status=ending")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("records.data.0.publishing_date.kind", "ends")
        .equals("records.data.0.publishing_date.at", "2026-12-11T12:00:00Z");

    let csv = app
        .get("/admin/records/products/export?status=ending")
        .cookie("admin_timezone", "America/Toronto")
        .acting_as(&editor)
        .await
        .text();
    let lines: Vec<&str> = csv.trim_end().split('\n').collect();
    assert!(lines[0].contains("\"Published on\",\"Take down on\""), "{}", lines[0]);
    assert_eq!(lines.len(), 3);
    assert!(
        lines[1].starts_with("Chair,chair,Published,\"2026-12-10 05:00\",\"2026-12-11 07:00\","),
        "{}",
        lines[1]
    );
}

#[laravel::test]
async fn admin_only_types_have_no_publishing_order(app: Application) {
    let editor = user_with("owner").await;
    let products = product_type(true).await;
    product(&products, "First").await;
    app.travel(1.minutes());
    let second = product(&products, "Second").await;
    assert_eq!(second.translation("title").await.unwrap(), "Second");

    let response = app
        .get("/admin/records/products?status=ending")
        .acting_as(&editor)
        .await;
    assert_eq!(titles(&response, "records.data"), ["Second", "First"]);
}
