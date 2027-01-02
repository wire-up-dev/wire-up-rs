use app::http::handlers::users::{
    ADDED_WITHOUT_MAIL, INVITATION_SENT, INVITATION_TOO_SOON, MAIL_NOT_CONFIGURED, MANAGE_REFUSED, OWN_ROLE,
    ROLE_TOO_HIGH, TWO_FACTOR_TURNED_OFF,
};
use app::models::{Activity, Role, User};
use app::services::account_emails::{EmailAddressChanged, TwoFactorTurnedOff};
use app::services::invitations::InvitationEmail;
use app::services::user_guard::{LAST_FULL_ACCESS, SELF_LOCK};
use app::services::{settings, two_factor};
use laravel::db::Json;
use laravel::hash;
use laravel::mail;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

async fn user_with(key: &str, name: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    create!(User::factory().role(&role) { name: name, password: "password" })
        .await
        .unwrap()
}

async fn role_id(key: &str) -> i64 {
    Role::preset(key).await.unwrap().id
}

async fn configure_mail() {
    settings::set(
        [
            ("mail_host", "smtp.example.com"),
            ("mail_username", "mailer"),
            ("mail_password", "secret"),
            ("mail_from_address", "site@example.com"),
        ]
        .map(|(key, value)| (key.to_owned(), json!(value))),
    )
    .await
    .unwrap();
}

async fn events() -> Vec<String> {
    Activity::query()
        .order_by(Activity::id.asc())
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect()
}

fn toast_text(response: &laravel::testing::TestResponse) -> String {
    response.session("toast").unwrap()["text"].as_str().unwrap().to_owned()
}

#[laravel::test]
async fn the_user_list_filters_by_status_and_search_and_hides_developers(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let developer = user_with("developer", "Dev").await;
    let editor = user_with("editor", "Edna").await;
    let mut member = user_with("member", "Mo").await;
    update!(member { active: false }).await.unwrap();

    app.get("/admin/users").acting_as(&editor).await.assert_forbidden();

    let all = app.get("/admin/users").acting_as(&owner).await;
    all.assert_ok()
        .assert_inertia()
        .component("Users/Index")
        .has_count("users.data", 3)
        .equals("can_create", true);
    all.assert_inertia()
        .satisfies::<Vec<serde_json::Value>>("users.data", |rows| rows.iter().all(|row| row["name"] != "Dev"));

    app.get("/admin/users")
        .acting_as(&developer)
        .await
        .assert_inertia()
        .has_count("users.data", 4);
    app.get("/admin/users?status=disabled")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("users.data", 1)
        .equals("users.data.0.name", "Mo");
    app.get("/admin/users?q=edna")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("users.data", 1)
        .equals("users.data.0.can_manage", true);
    app.get("/admin/users?sort=name&direction=asc")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("users.data.0.name", "Edna");
    let by_email = app
        .get("/admin/users?sort=email&direction=desc")
        .acting_as(&owner)
        .await;
    by_email
        .assert_inertia()
        .equals("filters.sort", "email")
        .satisfies::<Vec<serde_json::Value>>("users.data", |rows| {
            let emails: Vec<&str> = rows.iter().filter_map(|row| row["email"].as_str()).collect();
            let mut sorted = emails.clone();
            sorted.sort_unstable_by(|left, right| right.cmp(left));
            emails.len() > 1 && emails == sorted
        });
}

#[laravel::test]
async fn an_invitation_is_emailed_and_recorded(app: Application) {
    let mail = mail::fake();
    configure_mail().await;
    let owner = user_with("owner", "Olive").await;

    let response = app
        .post("/admin/users")
        .acting_as(&owner)
        .from("/admin/users")
        .json(json!({ "name": "Nia", "email": "Nia@Example.com", "role_id": role_id("editor").await }))
        .await;
    response.assert_redirect_to("/admin/users");

    let invitee = User::query()
        .filter(User::email.eq("nia@example.com"))
        .first()
        .await
        .unwrap()
        .unwrap();
    let queued = mail.queued::<InvitationEmail>();

    assert_eq!(
        toast_text(&response),
        INVITATION_SENT.replace(":email", "nia@example.com")
    );
    assert!(invitee.invited_at.is_some());
    assert_eq!(invitee.role_id, Some(role_id("editor").await));
    assert_eq!(queued.len(), 1);
    assert!(queued[0].mailable().invited.starts_with("Olive has invited you"));
    assert!(queued[0].mailable().url.contains("/reset-password/"));
    assert_eq!(events().await, ["user.invited"]);

    app.post("/admin/users/{}/invitation".replace("{}", &invitee.id.to_string()))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(mail.queued::<InvitationEmail>().len(), 1);
}

#[laravel::test]
async fn an_invitation_without_mail_still_adds_the_user_and_roles_are_limited(app: Application) {
    let admin = user_with("admin", "Ada").await;

    let response = app
        .post("/admin/users")
        .acting_as(&admin)
        .json(json!({ "name": "Nia", "email": "nia@example.com", "role_id": role_id("editor").await }))
        .await;

    assert_eq!(toast_text(&response), ADDED_WITHOUT_MAIL.replace(":name", "Nia"));
    assert!(
        User::query()
            .filter(User::email.eq("nia@example.com"))
            .first()
            .await
            .unwrap()
            .unwrap()
            .invited_at
            .is_none()
    );

    for key in ["owner", "developer", "member"] {
        app.post("/admin/users")
            .acting_as(&admin)
            .json(json!({ "name": "Max", "email": format!("{key}@example.com"), "role_id": role_id(key).await }))
            .await
            .assert_invalid(&["role_id"]);
    }
}

#[laravel::test]
async fn enabling_and_disabling_respect_the_guard(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let admin = user_with("admin", "Ada").await;
    let editor = user_with("editor", "Edna").await;

    let refused = app
        .post(format!("/admin/users/{}/toggle", owner.id))
        .acting_as(&admin)
        .await;
    assert_eq!(toast_text(&refused), MANAGE_REFUSED);

    let last = app
        .post(format!("/admin/users/{}/toggle", owner.id))
        .acting_as(&owner)
        .await;
    assert_eq!(toast_text(&last), SELF_LOCK);

    app.post(format!("/admin/users/{}/toggle", editor.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(!User::find(editor.id).await.unwrap().unwrap().active);
    app.post(format!("/admin/users/{}/toggle", editor.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(User::find(editor.id).await.unwrap().unwrap().active);

    assert_eq!(events().await, ["user.disabled", "user.enabled"]);
    assert_eq!(
        LAST_FULL_ACCESS,
        "The site must keep one full-access user who can sign in."
    );
}

#[laravel::test]
async fn the_edit_page_is_only_for_people_who_can_manage_the_account(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let admin = user_with("admin", "Ada").await;
    let editor = user_with("editor", "Edna").await;

    app.get(format!("/admin/users/{}/edit", owner.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();

    let page = app
        .get(format!("/admin/users/{}/edit", editor.id))
        .acting_as(&admin)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Users/Edit")
        .equals("user.name", "Edna")
        .equals("is_self", false)
        .equals("lock_reason", serde_json::Value::Null)
        .equals("user.invite_pending", true);
    page.assert_inertia()
        .satisfies::<Vec<serde_json::Value>>("roles", |roles| {
            roles
                .iter()
                .all(|role| role["name"] != "Owner" && role["name"] != "Developer")
        });

    app.get(format!("/admin/users/{}/edit", owner.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("is_self", true)
        .equals("lock_reason", SELF_LOCK);
}

#[laravel::test]
async fn updating_a_user_changes_details_role_and_password(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let editor = user_with("editor", "Edna").await;

    let response = app
        .put(format!("/admin/users/{}", editor.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Edna Mode",
            "email": "EDNA@example.com",
            "role_id": role_id("author").await,
            "active": false,
            "password": "a-long-new-password",
            "password_confirmation": "a-long-new-password",
        }))
        .await;
    response.assert_redirect();
    assert_eq!(toast_text(&response), "Changes saved.");

    let updated = User::find(editor.id).await.unwrap().unwrap();
    assert_eq!(updated.name, "Edna Mode");
    assert_eq!(updated.email, "edna@example.com");
    assert!(updated.email_verified_at.is_none());
    assert_eq!(updated.role_id, Some(role_id("author").await));
    assert!(!updated.active);
    assert!(hash::check("a-long-new-password", updated.password.as_str()).await);

    let activities = Activity::query().order_by(Activity::id.asc()).get().await.unwrap();
    assert_eq!(activities[0].event, "user.role_changed");
    assert_eq!(
        activities[0].properties,
        Some(json!({ "from": "Editor", "to": "Author" }))
    );
    assert_eq!(activities[1].event, "user.disabled");
}

#[laravel::test]
async fn role_changes_are_refused_when_they_would_break_the_rules(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let admin = user_with("admin", "Ada").await;
    let editor = user_with("editor", "Edna").await;
    let fields =
        |user: &User, role: i64| json!({ "name": user.name, "email": user.email, "role_id": role, "active": true });

    app.put(format!("/admin/users/{}", editor.id))
        .acting_as(&admin)
        .json(fields(&editor, role_id("owner").await))
        .await
        .assert_invalid_messages(&[("role_id", ROLE_TOO_HIGH)]);
    app.put(format!("/admin/users/{}", admin.id))
        .acting_as(&admin)
        .json(fields(&admin, role_id("editor").await))
        .await
        .assert_invalid_messages(&[("role_id", OWN_ROLE)]);

    app.put(format!("/admin/users/{}", editor.id))
        .acting_as(&owner)
        .json(json!({ "name": "Edna", "email": admin.email, "role_id": role_id("editor").await, "active": true }))
        .await
        .assert_invalid(&["email"]);
}

#[laravel::test]
async fn a_resend_too_soon_says_so(app: Application) {
    let _mail = mail::fake();
    configure_mail().await;
    let owner = user_with("owner", "Olive").await;
    let editor = user_with("editor", "Edna").await;
    let path = format!("/admin/users/{}/invitation", editor.id);

    app.post(&path).acting_as(&owner).await.assert_redirect();
    let again = app.post(&path).acting_as(&owner).await;

    assert_eq!(toast_text(&again), INVITATION_TOO_SOON);
}

#[laravel::test]
async fn the_user_list_shows_active_people_and_sorts_every_column(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let mut editor = user_with("editor", "Edna").await;
    let mut member = user_with("member", "Mo").await;
    update!(editor {
        last_seen_at: Some((laravel::now() + 1.days()).datetime())
    })
    .await
    .unwrap();
    update!(member {
        active: false,
        last_seen_at: Some((laravel::now() - 1.days()).datetime())
    })
    .await
    .unwrap();
    let names = |response: laravel::testing::TestResponse| {
        response
            .assert_inertia()
            .prop("users.data")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let list = async |query: &str| app.get(format!("/admin/users{query}")).acting_as(&owner).await;

    assert_eq!(names(list("?status=active").await), ["Edna", "Olive"]);
    assert_eq!(names(list("?sort=name&direction=desc").await), ["Olive", "Mo", "Edna"]);
    assert_eq!(names(list("?sort=email&direction=asc").await).len(), 3);
    assert_eq!(
        names(list("?sort=last_seen_at&direction=desc").await),
        ["Edna", "Olive", "Mo"]
    );
    assert_eq!(
        names(list("?sort=last_seen_at&direction=asc").await),
        ["Mo", "Olive", "Edna"]
    );
    assert_eq!(
        names(list("?sort=created_at&direction=asc").await),
        ["Olive", "Edna", "Mo"]
    );
}

#[laravel::test]
async fn updating_a_user_checks_the_role_and_the_sign_in_lock(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let developer = user_with("developer", "Dev").await;

    app.put(format!("/admin/users/{}", owner.id))
        .acting_as(&owner)
        .json(json!({ "name": "Olive", "email": owner.email, "role_id": 999_999, "active": true }))
        .await
        .assert_invalid_messages(&[("role_id", "Choose a role from the list.")]);
    app.put(format!("/admin/users/{}", owner.id))
        .acting_as(&owner)
        .json(json!({ "name": "Olive", "email": owner.email, "role_id": role_id("owner").await, "active": false }))
        .await
        .assert_invalid_messages(&[("active", SELF_LOCK)]);
    assert!(User::find(owner.id).await.unwrap().unwrap().active);

    app.put(format!("/admin/users/{}", owner.id))
        .acting_as(&developer)
        .json(json!({ "name": "Olive", "email": owner.email, "role_id": role_id("admin").await, "active": true }))
        .await
        .assert_redirect();
    assert_eq!(
        User::find(owner.id).await.unwrap().unwrap().role_id,
        Some(role_id("admin").await)
    );
}

#[laravel::test]
async fn an_unchanged_save_records_nothing_and_enabling_is_logged(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let mut editor = user_with("editor", "Edna").await;
    let fields = json!({ "name": "Edna", "email": editor.email, "role_id": role_id("editor").await, "active": true, "password": "" });

    app.put(format!("/admin/users/{}", editor.id))
        .acting_as(&owner)
        .json(fields.clone())
        .await
        .assert_redirect();
    let unchanged = User::find(editor.id).await.unwrap().unwrap();
    assert!(unchanged.email_verified_at.is_some());
    assert_eq!(unchanged.password, editor.password);
    assert!(events().await.is_empty());

    update!(editor { active: false }).await.unwrap();
    app.put(format!("/admin/users/{}", editor.id))
        .acting_as(&owner)
        .json(fields)
        .await
        .assert_redirect();
    assert_eq!(events().await, ["user.enabled"]);
}

#[laravel::test]
async fn removing_a_users_photo_deletes_the_file(app: Application) {
    let disk = storage::fake("public").unwrap();
    let owner = user_with("owner", "Olive").await;
    let mut editor = user_with("editor", "Edna").await;
    disk.put("users/edna.png", b"png".to_vec()).await.unwrap();
    update!(editor {
        photo: Some("users/edna.png".to_owned())
    })
    .await
    .unwrap();

    app.put(format!("/admin/users/{}", editor.id))
        .acting_as(&owner)
        .json(json!({ "name": "Edna", "email": editor.email, "role_id": role_id("editor").await, "active": true, "remove_photo": true }))
        .await
        .assert_redirect();

    assert!(User::find(editor.id).await.unwrap().unwrap().photo.is_none());
    disk.assert_missing("users/edna.png").await;
}

#[laravel::test]
async fn resending_an_invitation_without_mail_warns(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let editor = user_with("editor", "Edna").await;

    let response = app
        .post(format!("/admin/users/{}/invitation", editor.id))
        .acting_as(&owner)
        .await;

    let toast = response.session("toast").unwrap();
    assert_eq!(toast["text"], MAIL_NOT_CONFIGURED);
    assert_eq!(toast["variant"], "warning");
    assert_eq!(toast["duration"], 10_000);
}

#[laravel::test]
async fn the_invite_and_edit_forms_check_fields_live_without_saving(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let editor = user_with("editor", "Edna").await;
    let author = user_with("author", "Ada").await;
    let invite = |email: &str| json!({ "name": "", "email": email, "role_id": 0 });

    app.post("/admin/users")
        .acting_as(&owner)
        .precognitive()
        .header("Precognition-Validate-Only", "email")
        .json(invite(&editor.email))
        .await
        .assert_status(422)
        .assert_invalid(&["email"])
        .assert_valid(&["name"]);

    app.post("/admin/users")
        .acting_as(&owner)
        .precognitive()
        .header("Precognition-Validate-Only", "email")
        .json(invite("new@example.com"))
        .await
        .assert_successful_precognition();
    assert!(
        User::query()
            .filter(User::email.eq("new@example.com"))
            .first()
            .await
            .unwrap()
            .is_none()
    );

    app.post("/admin/users")
        .acting_as(&editor)
        .precognitive()
        .header("Precognition-Validate-Only", "email")
        .json(invite(&owner.email))
        .await
        .assert_forbidden();

    let edit = |email: &str, confirmation: &str| {
        json!({
            "name": "Edna",
            "email": email,
            "role_id": 0,
            "password": "a-long-new-password",
            "password_confirmation": confirmation,
        })
    };

    app.put(format!("/admin/users/{}", editor.id))
        .acting_as(&owner)
        .precognitive()
        .header("Precognition-Validate-Only", "email,password")
        .json(edit(&editor.email, "a-long-new-password"))
        .await
        .assert_successful_precognition();

    app.put(format!("/admin/users/{}", editor.id))
        .acting_as(&owner)
        .precognitive()
        .header("Precognition-Validate-Only", "email,password")
        .json(edit(&author.email, "something-else"))
        .await
        .assert_status(422)
        .assert_invalid(&["email", "password"]);

    app.put(format!("/admin/users/{}", owner.id))
        .acting_as(&editor)
        .precognitive()
        .header("Precognition-Validate-Only", "email")
        .json(edit(&author.email, ""))
        .await
        .assert_forbidden();

    assert!(hash::check("password", &User::find(editor.id).await.unwrap().unwrap().password).await);
}

#[laravel::test]
async fn the_developer_role_is_never_handed_out_but_a_developer_keeps_it(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let developer = user_with("developer", "Dev").await;
    let developer_role = role_id("developer").await;

    app.get(format!("/admin/users/{}/edit", owner.id))
        .acting_as(&developer)
        .await
        .assert_inertia()
        .satisfies::<Vec<serde_json::Value>>("roles", |roles| roles.iter().all(|role| role["id"] != developer_role));
    app.put(format!("/admin/users/{}", owner.id))
        .acting_as(&developer)
        .json(json!({ "name": "Olive", "email": owner.email, "role_id": developer_role, "active": true }))
        .await
        .assert_invalid(&["role_id"]);
    assert_eq!(
        User::find(owner.id).await.unwrap().unwrap().role_id,
        Some(role_id("owner").await)
    );

    app.put(format!("/admin/users/{}", developer.id))
        .acting_as(&developer)
        .json(json!({ "name": "Dev Renamed", "email": developer.email, "role_id": developer_role, "active": true }))
        .await
        .assert_redirect();
    let kept = User::find(developer.id).await.unwrap().unwrap();
    assert_eq!(kept.name, "Dev Renamed");
    assert_eq!(kept.role_id, Some(developer_role));
}

#[laravel::test]
async fn a_short_new_password_is_refused(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let editor = user_with("editor", "Edna").await;

    app.put(format!("/admin/users/{}", editor.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Edna",
            "email": editor.email,
            "role_id": role_id("editor").await,
            "active": true,
            "password": "123",
            "password_confirmation": "123",
        }))
        .await
        .assert_invalid(&["password"]);

    let kept = User::find(editor.id).await.unwrap().unwrap();
    assert!(hash::check("password", kept.password.as_str()).await);
}

#[laravel::test]
async fn removing_one_users_photo_leaves_other_photos_alone(app: Application) {
    let disk = storage::fake("public").unwrap();
    let owner = user_with("owner", "Olive").await;
    let mut edna = user_with("editor", "Edna").await;
    let mut bob = user_with("editor", "Bob").await;
    disk.put("users/edna.png", b"png".to_vec()).await.unwrap();
    disk.put("users/bob.png", b"png".to_vec()).await.unwrap();
    update!(edna {
        photo: Some("users/edna.png".to_owned())
    })
    .await
    .unwrap();
    update!(bob {
        photo: Some("users/bob.png".to_owned())
    })
    .await
    .unwrap();

    app.put(format!("/admin/users/{}", edna.id))
        .acting_as(&owner)
        .json(json!({ "name": "Edna", "email": edna.email, "role_id": role_id("editor").await, "active": true, "remove_photo": true }))
        .await
        .assert_redirect();

    disk.assert_missing("users/edna.png").await;
    disk.assert_exists("users/bob.png").await;
    assert_eq!(
        User::find(bob.id).await.unwrap().unwrap().photo.as_deref(),
        Some("users/bob.png")
    );
}

#[laravel::test]
async fn resending_an_invitation_emails_it_and_stamps_the_date(app: Application) {
    let mail = mail::fake();
    configure_mail().await;
    let owner = user_with("owner", "Olive").await;
    let editor = user_with("editor", "Edna").await;
    assert!(editor.invited_at.is_none());

    let response = app
        .post(format!("/admin/users/{}/invitation", editor.id))
        .acting_as(&owner)
        .await;

    response.assert_redirect();
    assert_eq!(toast_text(&response), INVITATION_SENT.replace(":email", &editor.email));
    assert!(User::find(editor.id).await.unwrap().unwrap().invited_at.is_some());
    assert_eq!(mail.queued::<InvitationEmail>().len(), 1);
}

#[laravel::test]
async fn the_list_tells_who_was_invited_and_who_has_signed_in(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let mut invited = user_with("editor", "Ines").await;
    update!(invited {
        invited_at: laravel::now()
    })
    .await
    .unwrap();
    let mut seen = user_with("editor", "Sam").await;
    update!(seen {
        last_seen_at: Some(laravel::now().datetime())
    })
    .await
    .unwrap();
    user_with("editor", "Una").await;

    app.get("/admin/users")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .satisfies::<Vec<serde_json::Value>>("users.data", |rows| {
            let state = |name: &str| {
                let row = rows.iter().find(|row| row["name"] == name).unwrap();
                (row["invited"] == true, row["signed_in"] == true)
            };
            state("Ines") == (true, false) && state("Sam") == (false, true) && state("Una") == (false, false)
        });
}

#[laravel::test]
async fn each_role_says_what_it_gives_access_to(app: Application) {
    let owner = user_with("owner", "Olive").await;
    let editor = user_with("editor", "Edna").await;
    create!(Role::factory() {
        key: "desk",
        name: "Front desk",
        abilities: Json(["pages.view", "inbox.view", "inbox.delete"].map(str::to_owned).to_vec()),
    })
    .await
    .unwrap();

    for url in ["/admin/users".to_owned(), format!("/admin/users/{}/edit", editor.id)] {
        app.get(url)
            .acting_as(&owner)
            .await
            .assert_inertia()
            .satisfies::<Vec<serde_json::Value>>("roles", |roles| {
                let access = |name: &str| {
                    roles
                        .iter()
                        .find(|role| role["name"] == name)
                        .map(|role| role["access"].as_str().unwrap().to_owned())
                };
                access("Owner").as_deref() == Some("Full access.")
                    && access("Front desk").as_deref() == Some("Can manage: Inbox. Can only view: Pages.")
                    && access("Administrator").as_deref() == Some("Full access, except to owners’ accounts.")
            });
    }
}

async fn with_two_factor(mut user: User) -> User {
    two_factor::enable(&mut user, false).await.unwrap();
    update!(user {
        two_factor_confirmed_at: laravel::now()
    })
    .await
    .unwrap();

    user
}

async fn still_has_two_factor(user: &User) -> bool {
    User::find(user.id).await.unwrap().unwrap().has_enabled_two_factor()
}

#[laravel::test]
async fn a_locked_out_persons_two_factor_can_be_turned_off(app: Application) {
    let mail = mail::fake();
    configure_mail().await;
    let owner = user_with("owner", "Olive").await;
    let editor = with_two_factor(user_with("editor", "Edna").await).await;
    let edit = format!("/admin/users/{}/edit", editor.id);
    let turn_off = format!("/admin/users/{}/two-factor/disable", editor.id);

    app.get(&edit)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("two_factor_on", true);

    let response = app.post(&turn_off).acting_as(&owner).from(&edit).await;

    response.assert_redirect_to(&edit);
    assert_eq!(toast_text(&response), TWO_FACTOR_TURNED_OFF.replace(":name", "Edna"));
    assert!(!still_has_two_factor(&editor).await);
    assert_eq!(events().await, ["user.two_factor_off"]);

    let letters = mail.queued::<TwoFactorTurnedOff>();
    assert_eq!(letters.len(), 1);
    assert!(letters[0].mailable().url.ends_with("/login"));
    assert_eq!(letters[0].subject(), "Two-factor authentication was turned off");
    let html = letters[0].html().unwrap();
    assert!(
        html.contains("An administrator turned off two-factor authentication"),
        "{html}"
    );

    app.get(&edit)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("two_factor_on", false);
    app.post(&turn_off)
        .acting_as(&owner)
        .from(&edit)
        .await
        .assert_redirect_to(&edit);
    assert_eq!(events().await.len(), 1);
    assert_eq!(mail.queued::<TwoFactorTurnedOff>().len(), 1);

    app.post("/login")
        .form([("email", editor.email.as_str()), ("password", "password")])
        .await
        .assert_authenticated_as(&editor);
}

#[laravel::test]
async fn two_factor_is_only_turned_off_for_accounts_you_can_manage(app: Application) {
    let mail = mail::fake();
    configure_mail().await;
    let owner = with_two_factor(user_with("owner", "Olive").await).await;
    let developer = with_two_factor(user_with("developer", "Dev").await).await;
    let administrator = user_with("admin", "Ada").await;
    let editor = user_with("editor", "Edna").await;

    for (actor, target) in [
        (&administrator, &owner),
        (&owner, &developer),
        (&editor, &owner),
        (&owner, &owner),
    ] {
        app.post(format!("/admin/users/{}/two-factor/disable", target.id))
            .acting_as(actor)
            .await
            .assert_forbidden();
        assert!(still_has_two_factor(target).await);
    }

    app.get(format!("/admin/users/{}/edit", owner.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("two_factor_on", false);
    assert!(events().await.is_empty());
    assert!(mail.queued::<TwoFactorTurnedOff>().is_empty());
}

#[laravel::test]
async fn two_factor_can_be_turned_off_without_a_mail_provider(app: Application) {
    let mail = mail::fake();
    let owner = user_with("owner", "Olive").await;
    let editor = with_two_factor(user_with("editor", "Edna").await).await;

    app.post(format!("/admin/users/{}/two-factor/disable", editor.id))
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert!(!still_has_two_factor(&editor).await);
    assert!(mail.queued::<TwoFactorTurnedOff>().is_empty());
}

async fn save_email(app: &Application, actor: &User, user: &User, email: &str) {
    app.put(format!("/admin/users/{}", user.id))
        .acting_as(actor)
        .json(json!({ "name": user.name, "email": email, "role_id": user.role_id, "active": true }))
        .await
        .assert_redirect();
}

async fn has_signed_in(mut user: User) -> User {
    update!(user {
        last_seen_at: Some(laravel::now().datetime())
    })
    .await
    .unwrap();

    user
}

#[laravel::test]
async fn the_old_address_hears_about_an_email_change_by_someone_else(app: Application) {
    let mail = mail::fake();
    configure_mail().await;
    let owner = user_with("owner", "Olive").await;
    let editor = has_signed_in(user_with("editor", "Edna").await).await;

    save_email(&app, &owner, &editor, &editor.email).await;
    assert!(mail.queued::<EmailAddressChanged>().is_empty());
    assert!(events().await.is_empty());

    save_email(&app, &owner, &editor, "new@example.com").await;

    let letters = mail.queued::<EmailAddressChanged>();
    assert_eq!(letters.len(), 1);
    assert_eq!(letters[0].to()[0].email(), editor.email);
    assert_eq!(letters[0].subject(), "Your email address was changed");
    let html = letters[0].html().unwrap();
    assert!(html.contains("You can no longer sign in with this address."), "{html}");
    assert!(!html.contains("new@example.com"), "{html}");

    let activity = Activity::query().first().await.unwrap().unwrap();
    assert_eq!(activity.event, "user.email_changed");
    assert_eq!(
        activity.properties,
        Some(json!({ "from": editor.email, "to": "new@example.com" }))
    );
}

#[laravel::test]
async fn no_email_about_a_changed_address_goes_to_people_who_never_signed_in_or_did_it_themselves(app: Application) {
    let mail = mail::fake();
    configure_mail().await;
    let owner = has_signed_in(user_with("owner", "Olive").await).await;
    let invited = user_with("editor", "Ines").await;

    save_email(&app, &owner, &invited, "ines@example.com").await;
    save_email(&app, &owner, &owner, "olive@example.com").await;

    assert_eq!(events().await, ["user.email_changed", "user.email_changed"]);
    assert!(mail.queued::<EmailAddressChanged>().is_empty());
}

#[laravel::test]
async fn an_email_address_can_be_changed_without_a_mail_provider(app: Application) {
    let mail = mail::fake();
    let owner = user_with("owner", "Olive").await;
    let editor = has_signed_in(user_with("editor", "Edna").await).await;

    save_email(&app, &owner, &editor, "new@example.com").await;

    let saved = User::find(editor.id).await.unwrap().unwrap();
    assert_eq!(saved.email, "new@example.com");
    assert!(mail.queued::<EmailAddressChanged>().is_empty());
}
