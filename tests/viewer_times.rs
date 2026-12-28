use app::localization;
use app::models::{Category, Order, Redirect, Submission, User};
use app::services::viewer_clock;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};

use crate::drafts::{live, product, product_type, user_with};

const LATE_IN_NEW_YORK: &str = "2026-12-24T03:43:00Z";

async fn shown(app: &Application, viewer: &User, url: &str, prop: &str, zone: Option<&str>) -> String {
    let request = app.get(url).acting_as(viewer);
    let response = match zone {
        Some(zone) => request.cookie("admin_timezone", zone).await,
        None => request.await,
    };

    response
        .assert_ok()
        .assert_inertia()
        .prop(prop)
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| panic!("{url} has no {prop}"))
}

#[laravel::test]
async fn admin_times_follow_the_viewers_time_zone(app: Application) {
    app.travel_to(LATE_IN_NEW_YORK.parse::<Timestamp>().unwrap());
    let owner = user_with("owner").await;
    live("Winter sale").await;
    let products = product_type(false).await;
    product(&products, "Lamp").await;
    create!(Category {}).await.unwrap();
    create!(Redirect {
        from: "/old",
        to: "/new",
        hits: 1,
        last_hit_at: Some(laravel::now().timestamp())
    })
    .await
    .unwrap();
    let message = Submission::factory().create().await.unwrap();
    let order = Order::factory().paid().create().await.unwrap();

    for (url, prop) in [
        ("/admin/pages".to_owned(), "pages.data.0.updated_at"),
        ("/admin/records/products".to_owned(), "records.data.0.updated_at"),
        ("/admin/categories".to_owned(), "categories.data.0.updated_at"),
        ("/admin/redirects".to_owned(), "redirects.data.0.last_used"),
        ("/admin/inbox".to_owned(), "submissions.data.0.created_at"),
        (format!("/admin/inbox/{}", message.id), "submission.received"),
        ("/admin/orders".to_owned(), "orders.data.0.placed"),
        (format!("/admin/orders/{}", order.id), "order.placed"),
    ] {
        assert_eq!(
            shown(&app, &owner, &url, prop, Some("America/New_York")).await,
            "Dec 23, 2026, 10:43 PM",
            "{url}"
        );
        assert_eq!(
            shown(&app, &owner, &url, prop, None).await,
            "Dec 24, 2026, 3:43 AM",
            "{url}"
        );
    }
    assert_eq!(
        shown(
            &app,
            &owner,
            "/admin/pages",
            "pages.data.0.updated_at",
            Some("Nowhere/Land")
        )
        .await,
        "Dec 24, 2026, 3:43 AM"
    );
}

#[laravel::test]
async fn a_last_visit_is_read_as_utc(app: Application) {
    app.travel_to(LATE_IN_NEW_YORK.parse::<Timestamp>().unwrap());
    let owner = user_with("owner").await;
    let mut editor = user_with("editor").await;
    let seen = "2026-12-23T04:10:00".parse::<civil::DateTime>().unwrap();
    update!(editor {
        last_seen_at: Some(seen),
        invited_at: Some("2026-12-02T03:00:00Z".parse::<Timestamp>().unwrap())
    })
    .await
    .unwrap();
    let url = format!("/admin/users/{}/edit", editor.id);

    assert_eq!(
        shown(&app, &owner, &url, "user.last_seen_at", None).await,
        "2026-12-23T04:10:00Z"
    );
    assert_eq!(
        shown(&app, &owner, &url, "user.invited_on", Some("America/New_York")).await,
        "Dec 1, 2026"
    );
    assert_eq!(
        shown(
            &app,
            &owner,
            &format!("/admin/users?q={}", editor.email),
            "users.data.0.last_seen",
            Some("America/New_York")
        )
        .await,
        "Dec 22, 2026, 11:10 PM"
    );
}

#[laravel::test]
async fn dates_and_the_clock_follow_the_main_language(_: Application) {
    let late = LATE_IN_NEW_YORK.parse::<Timestamp>().unwrap();

    for (locale, expected) in [
        ("en", "Dec 24, 2026, 3:43 AM"),
        ("en-CA", "Dec 24, 2026, 3:43 AM"),
        ("en-GB", "24 Dec 2026, 3:43 AM"),
        ("fr", "24 Dec 2026, 03:43"),
    ] {
        localization::set_current_locale(locale);
        assert_eq!(viewer_clock::shown(late), expected, "{locale}");
        assert_eq!(
            viewer_clock::booked(late, "UTC"),
            format!("Thu, {expected}"),
            "{locale}"
        );
    }
}
