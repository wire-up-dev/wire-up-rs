use app::models::{Booking, Order, OrderStatus, Page, Record, RecordType, Role, Submission, User};
use app::services::{settings, system_health, visitor_counter};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

async fn user_with(preset: &str) -> User {
    let role = Role::preset(preset).await.unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

async fn props(response: &TestResponse) -> Value {
    let page = response.assert_inertia();
    page.component("Dashboard");
    let loaded = page.load_deferred_props().await;
    let mut props = page.page().props.clone();
    props.extend(loaded.page().props.clone());

    Value::Object(props)
}

async fn visit(app: &Application, user: &User) -> Value {
    props(&app.get("/admin").acting_as(user).await).await
}

async fn session(id: &str, user_id: Option<i64>, agent: &str, seen: Timestamp) {
    db::table("sessions")
        .insert(values! {
            id: id.to_owned(),
            user_id: user_id,
            ip_address: Some(format!("10.0.0.{}", id.len())),
            user_agent: Some(agent.to_owned()),
            payload: String::new(),
            last_activity: seen,
        })
        .await
        .unwrap();
}

#[laravel::test]
async fn staff_land_on_the_dashboard_and_members_do_not(app: Application) {
    app.get("/admin").await.assert_redirect_to("/login");
    app.get("/admin")
        .acting_as(&user_with("member").await)
        .await
        .assert_redirect_to("/");

    let owner = user_with("owner").await;
    app.get("/admin")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .has("shows")
        .missing("stats")
        .missing("activity")
        .deferred("summary", &["health", "stats", "content"])
        .deferred(
            "panels",
            &["activity", "messages", "bookings", "orders", "online_users"],
        )
        .deferred("period", &["new_in_period"]);
    let dashboard = visit(&app, &owner).await;
    assert_eq!(dashboard["name"], owner.name.as_str());
    assert_eq!(dashboard["stats"]["published"], 0);
    assert_eq!(dashboard["health"], Value::Null);
    assert_eq!(dashboard["shows"]["activity_log"], true);
    assert!(dashboard["activity"].is_array());
}

#[laravel::test]
async fn the_dashboard_counts_live_content_and_lists_each_content_type(app: Application) {
    let record_type = RecordType::factory().create().await.unwrap();
    let type_id = record_type.id;
    Record::factory()
        .published()
        .state(move |record, _| record.record_type_id(type_id))
        .create()
        .await
        .unwrap();
    Record::factory()
        .state(move |record, _| record.record_type_id(type_id))
        .create()
        .await
        .unwrap();
    Record::factory()
        .published()
        .state(move |record, _| {
            record
                .record_type_id(type_id)
                .published_at(Some(laravel::now().timestamp() + 48.hours()))
        })
        .create()
        .await
        .unwrap();
    Page::factory().published().create().await.unwrap();

    let dashboard = visit(&app, &user_with("owner").await).await;
    assert_eq!(dashboard["stats"]["published"], 2);
    let stat = dashboard["content"]
        .as_array()
        .unwrap()
        .iter()
        .find(|stat| stat["key"] == record_type.key.as_str())
        .unwrap()
        .clone();
    assert_eq!((stat["total"].clone(), stat["published"].clone()), (json!(3), json!(1)));
    assert!(
        dashboard["content"]
            .as_array()
            .unwrap()
            .iter()
            .any(|stat| stat["key"] == "pages")
    );
}

#[laravel::test]
async fn only_developers_see_health_warnings_and_can_dismiss_failed_jobs(app: Application) {
    db::table("failed_jobs")
        .insert(values! {
            job_id: "job-1".to_owned(),
            connection: "database".to_owned(),
            queue: "default".to_owned(),
            payload: "{}".to_owned(),
            error: "boom".to_owned(),
            failed_at: laravel::now().timestamp() - 1.hours(),
        })
        .await
        .unwrap();
    let developer = user_with("developer").await;

    let health = visit(&app, &developer).await["health"].clone();
    assert_eq!(health["scheduler_running"], false);
    assert_eq!(health["scheduler_last_ran"], Value::Null);
    assert_eq!(health["failed_jobs"], 1);
    assert_eq!(visit(&app, &user_with("owner").await).await["health"], Value::Null);

    app.post("/admin/dashboard/dismiss-failed-jobs")
        .acting_as(&user_with("owner").await)
        .await
        .assert_status(403);
    app.post("/admin/dashboard/dismiss-failed-jobs")
        .acting_as(&developer)
        .from("/admin")
        .await
        .assert_redirect_to("/admin");
    assert_eq!(visit(&app, &developer).await["health"]["failed_jobs"], 0);
}

#[laravel::test]
async fn the_scheduler_counts_as_running_for_ten_minutes_after_a_task_starts(app: Application) {
    app.travel_to("2026-12-10T12:00:00Z".parse::<Timestamp>().unwrap());
    system_health::record_heartbeat().await.unwrap();
    assert!(system_health::scheduler_is_running().await.unwrap());

    app.travel(11.minutes());
    assert!(!system_health::scheduler_is_running().await.unwrap());

    app.travel(4.minutes());
    app.command("schedule:run").await.assert_successful();
    assert!(system_health::scheduler_is_running().await.unwrap());
}

#[laravel::test]
async fn jobs_waiting_over_fifteen_minutes_are_counted_outside_the_system_queue(_app: Application) {
    let now = laravel::now().timestamp();
    for (queue, available) in [
        ("default", now - 20.minutes()),
        ("default", now - 5.minutes()),
        ("system", now - 20.minutes()),
    ] {
        db::table("jobs")
            .insert(values! {
                queue: queue.to_owned(),
                payload: "{}".to_owned(),
                attempts: 0,
                available_at: available,
                created_at: available,
            })
            .await
            .unwrap();
    }

    let expected = u64::from(laravel::config().queue.default == "database");
    assert_eq!(system_health::waiting_jobs().await.unwrap(), expected);
}

fn database_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

#[laravel::test(app = database_sessions)]
async fn visitors_online_skip_bots_signed_in_people_and_old_sessions(_app: Application) {
    let now = laravel::now().timestamp();
    let browser = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) Safari/605.1.15";
    let member = user_with("member").await;
    session("a", None, browser, now - 2.minutes()).await;
    session("bb", None, browser, now - 3.minutes()).await;
    session("cc", None, browser, now - 4.minutes()).await;
    session("ddd", None, "Googlebot/2.1", now - 1.minutes()).await;
    session("eeee", Some(member.id), browser, now - 1.minutes()).await;
    session("fffff", None, browser, now - 30.minutes()).await;

    assert_eq!(visitor_counter::online_now(15).await.unwrap(), 2);
    assert!(visitor_counter::looks_automated(None));
    assert!(visitor_counter::looks_automated(Some("curl/8.4")));
    assert!(!visitor_counter::looks_automated(Some(browser)));
}

#[laravel::test]
async fn no_visitors_are_online_when_sessions_are_not_stored_in_the_database(_app: Application) {
    let browser = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) Safari/605.1.15";
    session("a", None, browser, laravel::now().timestamp() - 2.minutes()).await;

    assert_eq!(visitor_counter::online_now(15).await.unwrap(), 0);
}

#[laravel::test]
async fn bookings_orders_and_messages_appear_for_staff_who_can_see_them(app: Application) {
    settings::set([("currency".to_owned(), json!("USD"))]).await.unwrap();
    Booking::factory()
        .starting(laravel::now().timestamp() + 48.hours(), 60)
        .create()
        .await
        .unwrap();
    create!(Order::factory() {
        reference: "PAID0001",
        status: OrderStatus::Paid,
        currency: "USD",
        total_amount: 2500,
        refunded_amount: 500,
        paid_at: Some(laravel::now().timestamp()),
        name: Some("Ada Shopper".to_owned()),
    })
    .await
    .unwrap();
    create!(Order::factory() { reference: "WAIT0001" }).await.unwrap();
    Submission::factory().create().await.unwrap();

    let dashboard = visit(&app, &user_with("owner").await).await;
    assert_eq!(dashboard["bookings"].as_array().unwrap().len(), 1);
    assert_eq!(dashboard["orders"]["revenue"], "$20.00");
    let latest = dashboard["orders"]["latest"].as_array().unwrap();
    assert_eq!(latest.len(), 1);
    assert_eq!(latest[0]["customer"], "Ada Shopper");
    assert_eq!(dashboard["messages"].as_array().unwrap().len(), 1);
    assert_eq!(dashboard["stats"]["unread"], 1);

    let editor = visit(&app, &user_with("editor").await).await;
    assert_eq!(editor["bookings"], Value::Null);
    assert_eq!(editor["orders"], Value::Null);
    assert_eq!(editor["messages"].as_array().unwrap().len(), 1);
    assert_eq!(editor["shows"]["activity_log"], false);
    assert!(editor["activity"].is_array());
}

#[laravel::test]
async fn new_this_period_follows_the_chosen_dates(app: Application) {
    let owner = user_with("owner").await;
    app.travel_to("2026-11-01T12:00:00Z".parse::<Timestamp>().unwrap());
    Page::factory().create().await.unwrap();
    app.travel_to("2026-12-10T12:00:00Z".parse::<Timestamp>().unwrap());
    Page::factory().create().await.unwrap();

    let recent = visit(&app, &owner).await;
    assert_eq!(recent["new_in_period"]["pages"], 1);
    assert_eq!(recent["period"], json!({ "start": "2026-11-11", "end": "2026-12-10" }));

    let autumn = props(
        &app.get("/admin?start=2026-10-01&end=2026-11-30")
            .acting_as(&owner)
            .await,
    )
    .await;
    assert_eq!(autumn["new_in_period"]["pages"], 1);
}

#[laravel::test]
async fn the_default_period_ends_on_the_viewers_local_day(app: Application) {
    let owner = user_with("owner").await;
    app.travel_to("2026-12-11T02:00:00Z".parse::<Timestamp>().unwrap());

    let toronto = app
        .get("/admin")
        .acting_as(&owner)
        .cookie("admin_timezone", "America/Toronto")
        .await;
    assert_eq!(
        toronto.assert_inertia().page().props["period"],
        json!({ "start": "2026-11-11", "end": "2026-12-10" })
    );

    let utc = app.get("/admin").acting_as(&owner).await;
    assert_eq!(
        utc.assert_inertia().page().props["period"],
        json!({ "start": "2026-11-12", "end": "2026-12-11" })
    );
}
