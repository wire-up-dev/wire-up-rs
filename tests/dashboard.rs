use app::models::{
    Activity, Block, Booking, BookingStatus, Media, Order, OrderStatus, Page, PageView, Record, RecordType, Role,
    Submission, User,
};
use app::services::{settings, system_health, visitor_counter};
use laravel::db::{self, Json, values};
use laravel::model::{create, update};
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
        .deferred("summary", &["stats", "content"])
        .deferred(
            "panels",
            &["activity", "messages", "bookings", "orders", "online_users"],
        );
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
    assert_eq!(dashboard["stats"]["published"], 1);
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
            .any(|stat| stat["key"] == "pages" && stat["published"] == 1)
    );
}

#[laravel::test]
async fn stat_cards_carry_a_seven_day_trend_ending_today(app: Application) {
    Page::factory().published().create().await.unwrap();
    Submission::factory().create().await.unwrap();
    Media::factory().create().await.unwrap();
    create!(PageView::factory() { views: 5 }).await.unwrap();

    let trends = visit(&app, &user_with("owner").await).await["stats"]["trends"].clone();
    let today = laravel::now().date().to_string();

    for key in ["published", "unread", "media", "online"] {
        let series = trends[key].as_array().unwrap();
        assert_eq!(series.len(), 7, "{key}");
        assert_eq!(series[6]["date"], today.as_str(), "{key}");
    }
    assert_eq!(trends["published"][6]["value"], 1);
    assert_eq!(trends["unread"][6]["value"], 1);
    assert_eq!(trends["media"][6]["value"], 1);
    assert_eq!(trends["online"][6]["value"], 5);
    assert_eq!(trends["online"][5]["value"], 0);

    let pages_only = Role::factory()
        .state(|role, _| role.abilities(Json(vec!["pages.view".to_owned()])))
        .create()
        .await
        .unwrap();
    let writer = create!(User::factory().role(&pages_only) {}).await.unwrap();
    let without_inbox = visit(&app, &writer).await;
    assert_eq!(without_inbox["stats"]["trends"]["unread"], Value::Null);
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
    assert_eq!(visit(&app, &developer).await["tasks_stopped"], Value::Null);
    assert_eq!(
        visit(&app, &user_with("owner").await).await["tasks_stopped"],
        "schedule"
    );
    assert_eq!(
        visit(&app, &user_with("editor").await).await["tasks_stopped"],
        Value::Null
    );
    assert_eq!(health["scheduler_last_ran"], Value::Null);
    assert_eq!(health["failed_jobs"], 1);
    assert_eq!(health["configuration_problems"], serde_json::json!([]));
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

fn database_queue() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

#[laravel::test(app = database_queue)]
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

    assert_eq!(system_health::waiting_jobs().await.unwrap(), 1);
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

async fn paid_order(reference: &str) -> Order {
    let mut order = Order::factory().paid().create().await.unwrap();
    update!(order {
        reference: reference.to_owned(),
        paid_at: Some(laravel::now().timestamp()),
    })
    .await
    .unwrap();

    order
}

#[laravel::test]
async fn a_shop_sees_orders_to_ship_where_other_sites_see_storage(app: Application) {
    let owner = user_with("owner").await;
    Media::factory().create().await.unwrap();
    let without_shop = visit(&app, &owner).await["stats"].clone();
    assert_eq!(without_shop["to_ship"], Value::Null);
    assert_eq!(without_shop["media"]["count"], 1);

    settings::set([
        ("stripe_publishable_key".to_owned(), json!("pk_test_shop")),
        ("stripe_secret_key".to_owned(), json!("sk_test_shop")),
        ("stripe_webhook_secret".to_owned(), json!("whsec_shop")),
        ("currency".to_owned(), json!("USD")),
    ])
    .await
    .unwrap();
    let booked = paid_order("BOOKPAID").await.id;
    Booking::factory()
        .starting(laravel::now().timestamp() + 48.hours(), 60)
        .state(move |booking, _| booking.order_id(Some(booked)))
        .create()
        .await
        .unwrap();
    let bookings_only = visit(&app, &owner).await["stats"].clone();
    assert_eq!(bookings_only["to_ship"], Value::Null);
    assert_eq!(bookings_only["media"]["count"], 1);

    RecordType::factory()
        .state(|record_type, _| record_type.sellable(true))
        .create()
        .await
        .unwrap();
    assert_eq!(visit(&app, &owner).await["stats"]["to_ship"], 0);

    paid_order("SHIP0001").await;
    let shop = visit(&app, &owner).await["stats"].clone();
    assert_eq!(shop["to_ship"], 1);
    assert_eq!(shop["media"], Value::Null);
    assert_eq!(shop["trends"]["media"], Value::Null);
    assert_eq!(shop["trends"]["orders"][6]["value"], 1);

    let editor = visit(&app, &user_with("editor").await).await["stats"].clone();
    assert_eq!(editor["to_ship"], Value::Null);
    assert_eq!(editor["trends"]["orders"], Value::Null);
    assert_eq!(editor["media"]["count"], 1);
}

#[laravel::test]
async fn orders_left_to_ship_stay_on_the_dashboard_after_the_shop_closes(app: Application) {
    paid_order("SHIP0001").await;

    assert_eq!(visit(&app, &user_with("owner").await).await["stats"]["to_ship"], 1);
}

#[laravel::test]
async fn bookings_orders_and_messages_appear_for_staff_who_can_see_them(app: Application) {
    settings::set([("currency".to_owned(), json!("USD"))]).await.unwrap();
    Booking::factory()
        .starting(laravel::now().timestamp() + 48.hours(), 60)
        .create()
        .await
        .unwrap();
    create!(Booking::factory().starting(laravel::now().timestamp() + 24.hours(), 60) {
        status: BookingStatus::Cancelled,
    })
    .await
    .unwrap();
    Booking::factory()
        .starting(laravel::now().timestamp() - 48.hours(), 60)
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
    create!(Order::factory() {
        reference: "OLD00001",
        status: OrderStatus::Paid,
        currency: "USD",
        total_amount: 9900,
        paid_at: Some(laravel::now().timestamp() - 1440.hours()),
    })
    .await
    .unwrap();
    Submission::factory().create().await.unwrap();

    let dashboard = visit(&app, &user_with("owner").await).await;
    assert_eq!(dashboard["bookings"].as_array().unwrap().len(), 1);
    assert_eq!(dashboard["orders"]["revenue"], "$20.00");
    let latest = dashboard["orders"]["latest"].as_array().unwrap();
    assert_eq!(latest.len(), 2);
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
async fn editors_without_the_activity_log_see_recent_edits(app: Application) {
    let editor = user_with("editor").await;
    let record_type = RecordType::factory().create().await.unwrap();
    let type_id = record_type.id;
    Record::factory()
        .state(move |record, _| record.record_type_id(type_id))
        .create()
        .await
        .unwrap();

    let alone = visit(&app, &editor).await;
    let edits = alone["activity"].as_array().unwrap();
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0]["title"], "Untitled");
    assert_eq!(edits[0]["type"], record_type.display_name().await.unwrap().as_str());
    assert_eq!(
        edits[0]["url"],
        format!("/admin/records/{}/{}/edit", record_type.key, edits_id(&edits[0]))
    );
    assert_eq!(edits[0]["editor"], Value::Null);
    assert!(
        !alone["content"]
            .as_array()
            .unwrap()
            .iter()
            .any(|stat| stat["key"] == record_type.key.as_str())
    );

    let owner = user_with("owner").await;
    let owner_id = owner.id;
    Record::factory()
        .state(move |record, _| record.record_type_id(type_id).updated_by(Some(owner_id)))
        .create()
        .await
        .unwrap();
    let shared = visit(&app, &editor).await;
    let named: Vec<Value> = shared["activity"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["editor"].clone())
        .collect();
    assert!(named.contains(&json!(owner.name)), "{named:?}");
    assert!(named.contains(&Value::Null), "{named:?}");
}

fn edits_id(item: &Value) -> i64 {
    item["url"]
        .as_str()
        .unwrap()
        .rsplit('/')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}

#[laravel::test]
async fn anonymous_messages_and_orders_fall_back_to_a_placeholder(app: Application) {
    settings::set([("currency".to_owned(), json!("USD"))]).await.unwrap();
    create!(Submission::factory() {
        name: None::<String>,
        email: Some(String::new()),
        subject: Some(String::new()),
        message: Some("<p>Hello there, I would like to ask about your opening hours this week</p>".to_owned()),
    })
    .await
    .unwrap();
    create!(Order::factory() {
        reference: "ANON0001",
        status: OrderStatus::Paid,
        currency: "USD",
        total_amount: 1000,
        paid_at: Some(laravel::now().timestamp()),
        name: None::<String>,
        email: None::<String>,
    })
    .await
    .unwrap();

    let dashboard = visit(&app, &user_with("owner").await).await;

    assert_eq!(dashboard["messages"][0]["sender"], "Anonymous");
    let summary = dashboard["messages"][0]["summary"].as_str().unwrap();
    assert!(summary.starts_with("Hello there, I would"), "{summary}");
    assert!(!summary.contains("<p>"), "{summary}");
    assert_eq!(dashboard["orders"]["latest"][0]["customer"], "ANON0001");
}

#[laravel::test]
async fn content_cards_only_show_what_the_viewer_may_open(app: Application) {
    let record_type = RecordType::factory().create().await.unwrap();
    let ability = format!("records.{}.view", record_type.key);
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(vec![ability.clone()])))
        .create()
        .await
        .unwrap();
    let viewer = create!(User::factory().role(&role) {}).await.unwrap();

    let dashboard = visit(&app, &viewer).await;
    let keys: Vec<&str> = dashboard["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stat| stat["key"].as_str().unwrap())
        .collect();

    assert_eq!(keys, [record_type.key.as_str()]);
}

#[laravel::test]
async fn every_staff_role_reaches_the_dashboard(app: Application) {
    RecordType::factory().create().await.unwrap();

    for preset in ["owner", "admin", "developer", "editor", "author"] {
        app.get("/admin")
            .acting_as(&user_with(preset).await)
            .await
            .assert_inertia()
            .component("Dashboard");
    }
}

#[laravel::test]
async fn orders_stay_off_the_dashboard_until_the_shop_is_in_use(app: Application) {
    let dashboard = visit(&app, &user_with("owner").await).await;

    assert_eq!(dashboard["orders"], Value::Null);
    assert_eq!(dashboard["bookings"], Value::Null);
}

#[laravel::test]
async fn the_bookings_card_is_empty_while_bookings_are_open_but_none_are_coming(app: Application) {
    create!(RecordType::factory() { bookable: true }).await.unwrap();
    Booking::factory()
        .starting(laravel::now().timestamp() - 48.hours(), 60)
        .create()
        .await
        .unwrap();

    let dashboard = visit(&app, &user_with("owner").await).await;

    assert_eq!(dashboard["bookings"], json!([]));
}

async fn seen(user: &User, ago: laravel::time::Span) {
    let at = (laravel::now().timestamp() - ago)
        .to_zoned_datetime(app::services::bookings::zone("UTC"))
        .datetime();
    laravel::model::update!(User::query().filter(User::id.eq(user.id)) { last_seen_at: Some(at) })
        .await
        .unwrap();
}

#[laravel::test]
async fn online_staff_are_listed_and_developers_only_to_developers(app: Application) {
    let owner = user_with("owner").await;
    let recent = user_with("editor").await;
    let away = user_with("editor").await;
    let developer = user_with("developer").await;
    seen(&recent, 2.minutes()).await;
    seen(&away, 72.hours()).await;
    seen(&developer, 0.minutes()).await;

    let ids = |dashboard: &Value| -> Vec<i64> {
        let mut ids: Vec<i64> = dashboard["online_users"]
            .as_array()
            .unwrap()
            .iter()
            .map(|user| user["id"].as_i64().unwrap())
            .collect();
        ids.sort_unstable();
        ids
    };
    assert_eq!(ids(&visit(&app, &owner).await), [owner.id, recent.id]);
    let mut everyone = vec![owner.id, recent.id, developer.id];
    everyone.sort_unstable();
    assert_eq!(ids(&visit(&app, &developer).await), everyone);
}

#[laravel::test]
async fn the_activity_panel_lists_the_latest_events_without_sign_ins(app: Application) {
    let owner = user_with("owner").await;
    for (event, minutes) in [
        ("page.published", 3),
        ("system.backup_created", 2),
        ("auth.signed_in", 1),
    ] {
        create!(Activity {
            user_id: Some(owner.id),
            source: "admin",
            event: event,
            created_at: laravel::now() - minutes.minutes(),
        })
        .await
        .unwrap();
    }

    let events: Vec<String> = visit(&app, &owner).await["activity"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["event"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(events, ["system.backup_created", "page.published"]);
}

#[laravel::test]
async fn repeated_activity_shares_a_row_until_something_else_happens(app: Application) {
    let owner = user_with("owner").await;
    let editor = user_with("editor").await;
    let lines = [
        (&owner, "record.updated", 1),
        (&owner, "record.updated", 2),
        (&owner, "record.updated", 2),
        (&editor, "record.updated", 2),
        (&owner, "record.updated", 2),
        (&owner, "record.updated", 2),
        (&owner, "record.published", 2),
    ];
    let log = async |lines: &[(&User, &str, i64)]| {
        for (user, event, subject) in lines {
            create!(Activity {
                user_id: Some(user.id),
                source: "editor",
                event: *event,
                subject_type: Some("record"),
                subject_id: Some(*subject),
                subject_label: Some("Chair"),
                created_at: laravel::now(),
            })
            .await
            .unwrap();
        }
    };
    let rows = async || -> Vec<(String, i64, i64)> {
        visit(&app, &owner).await["activity"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                (
                    row["event"].as_str().unwrap().to_owned(),
                    row["subject_id"].as_i64().unwrap(),
                    row["times"].as_i64().unwrap(),
                )
            })
            .collect()
    };

    log(&lines).await;
    let row = |event: &str, subject, times| (event.to_owned(), subject, times);
    assert_eq!(
        rows().await,
        [
            row("record.published", 2, 1),
            row("record.updated", 2, 2),
            row("record.updated", 2, 1),
            row("record.updated", 2, 2),
            row("record.updated", 1, 1),
        ]
    );

    let many: Vec<(&User, &str, i64)> = (10..20).map(|subject| (&owner, "record.updated", subject)).collect();
    log(&many).await;
    let latest = rows().await;
    assert_eq!(latest.len(), 8);
    assert_eq!(latest[0], row("record.updated", 19, 1));
}

#[laravel::test]
async fn messages_appear_once_a_page_has_a_form(app: Application) {
    let owner = user_with("owner").await;

    let quiet = visit(&app, &owner).await;
    assert_eq!(quiet["shows"]["messages"], false);
    assert_eq!(quiet["messages"], Value::Null);
    assert!(!quiet["admin"]["items"].to_string().contains("\"Inbox\""));

    let page = Page::factory().create().await.unwrap();
    create!(Block {
        blockable_type: laravel::model::MorphType::of::<Page>(),
        blockable_id: page.id,
        r#type: "newsletter",
        position: 0,
        content: Some(json!({})),
    })
    .await
    .unwrap();

    let ready = visit(&app, &owner).await;
    assert_eq!(ready["shows"]["messages"], true);
    assert_eq!(ready["messages"], json!([]));
    assert!(ready["admin"]["items"].to_string().contains("\"Inbox\""));
}

#[laravel::test]
async fn the_mail_warning_shows_to_settings_editors_until_smtp_is_saved(app: Application) {
    let owner = user_with("owner").await;

    assert_eq!(visit(&app, &owner).await["mail_missing"], true);
    assert_eq!(visit(&app, &owner).await["contact_missing"], false);
    assert_eq!(visit(&app, &user_with("editor").await).await["mail_missing"], false);

    settings::set(
        [
            ("mail_host", json!("smtp.example.com")),
            ("mail_port", json!(587)),
            ("mail_username", json!("mailer")),
            ("mail_password", json!("secret")),
            ("mail_from_address", json!("site@example.com")),
        ]
        .map(|(key, value)| (key.to_owned(), value)),
    )
    .await
    .unwrap();
    assert_eq!(visit(&app, &owner).await["mail_missing"], false);
}

#[laravel::test(app = resend_app)]
async fn the_contact_warning_shows_to_settings_editors_until_an_address_is_saved(app: Application) {
    let owner = user_with("owner").await;

    assert_eq!(visit(&app, &owner).await["contact_missing"], true);
    assert_eq!(visit(&app, &user_with("editor").await).await["contact_missing"], false);

    settings::set([("contact_email".to_owned(), json!("owner@acme.test"))])
        .await
        .unwrap();
    assert_eq!(visit(&app, &owner).await["contact_missing"], false);
}

fn resend_app() -> Application {
    app::testing::configure()
        .with_env("MAIL_MAILER", "resend")
        .with_env("RESEND_API_KEY", "re_test_key")
        .create()
}

#[laravel::test(app = resend_app)]
async fn the_mail_warning_stays_off_when_the_server_has_a_mailer(app: Application) {
    assert_eq!(visit(&app, &user_with("owner").await).await["mail_missing"], false);
}

async fn failed_job(id: &str, ago: laravel::time::Span) {
    db::table("failed_jobs")
        .insert(values! {
            job_id: id.to_owned(),
            connection: "database".to_owned(),
            queue: "default".to_owned(),
            payload: "{}".to_owned(),
            error: "boom".to_owned(),
            failed_at: laravel::now().timestamp() - ago,
        })
        .await
        .unwrap();
}

#[laravel::test]
async fn dismissed_failures_stay_hidden_until_another_task_fails(app: Application) {
    failed_job("recent", 24.hours()).await;
    failed_job("old", 336.hours()).await;
    let developer = user_with("developer").await;
    assert_eq!(visit(&app, &developer).await["health"]["failed_jobs"], 1);

    app.post("/admin/dashboard/dismiss-failed-jobs")
        .acting_as(&developer)
        .await
        .assert_redirect();
    assert_eq!(visit(&app, &developer).await["health"]["failed_jobs"], 0);

    app.travel(1.minutes());
    failed_job("new", 0.minutes()).await;
    assert_eq!(visit(&app, &developer).await["health"]["failed_jobs"], 1);
    assert_eq!(db::table("failed_jobs").count().await.unwrap(), 3);
}
