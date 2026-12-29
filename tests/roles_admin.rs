use app::http::handlers::roles::{NAME_REQUIRED, NOT_HELD, STILL_IN_USE};
use app::models::{Activity, Role, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn user_with(role: &Role) -> User {
    create!(User::factory().role(role) {}).await.unwrap()
}

async fn preset(key: &str) -> Role {
    Role::preset(key).await.unwrap()
}

async fn custom(name: &str, abilities: &[&str]) -> Role {
    create!(Role::factory() {
        key: name.to_lowercase(),
        name: name,
        abilities: Json(abilities.iter().map(|ability| (*ability).to_owned()).collect::<Vec<_>>()),
    })
    .await
    .unwrap()
}

fn row(role: &Role) -> Value {
    json!({ "id": role.id, "name": role.name, "abilities": role.abilities.0 })
}

async fn all_presets() -> Vec<Role> {
    let mut roles = Vec::new();
    for key in ["owner", "admin", "editor", "author", "member"] {
        roles.push(preset(key).await);
    }
    roles
}

#[laravel::test]
async fn the_roles_tab_lists_roles_without_the_developer(app: Application) {
    let owner = user_with(&preset("owner").await).await;
    let editor = user_with(&preset("editor").await).await;
    preset("developer").await;
    all_presets().await;

    app.get("/admin/settings/roles")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    let page = app.get("/admin/settings/roles").acting_as(&owner).await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Roles")
        .has_count("roles", 5)
        .equals("roles.0.key", "owner")
        .equals("roles.0.members", 1)
        .equals("can_delete", true);
    page.assert_inertia().satisfies::<Vec<Value>>("resources", |resources| {
        resources
            .iter()
            .any(|resource| resource["key"] == "users" && resource["actions"][0]["label"] == "View")
    });
}

#[laravel::test]
async fn saving_creates_renames_and_removes_roles(app: Application) {
    let admin = user_with(&preset("admin").await).await;
    let roles = all_presets().await;
    let unused = custom("Interns", &["pages.view"]).await;
    let mut rows = rows_except(&[unused.id]).await;
    rows[2]["name"] = json!("Writer");
    rows[0]["abilities"] = json!(["pages.view"]);
    rows.push(json!({ "id": null, "name": "Shop Staff", "abilities": ["orders.view", "orders.edit", "nope.view"] }));

    let response = app
        .put("/admin/settings/roles")
        .acting_as(&admin)
        .json(json!({ "roles": rows }))
        .await;
    response.assert_redirect();
    assert_eq!(response.session("toast").unwrap()["text"], "Settings saved.");

    let created = Role::query()
        .filter(Role::key.eq("shop-staff"))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(created.abilities.0, ["orders.edit", "orders.view"]);
    assert_eq!(Role::find(roles[2].id).await.unwrap().unwrap().name, "Writer");
    assert!(Role::find(roles[0].id).await.unwrap().unwrap().abilities.0.is_empty());
    assert!(Role::find(unused.id).await.unwrap().is_none());

    let events: Vec<String> = Activity::query()
        .order_by(Activity::id.asc())
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|activity| activity.event)
        .collect();
    assert_eq!(events, ["role.deleted", "role.updated", "role.created"]);
}

async fn rows_except(skip: &[i64]) -> Vec<Value> {
    Role::query()
        .filter(Role::key.ne("developer"))
        .order_by(Role::id.asc())
        .get()
        .await
        .unwrap()
        .iter()
        .filter(|role| !skip.contains(&role.id))
        .map(row)
        .collect()
}

#[laravel::test]
async fn saving_refuses_access_you_do_not_hold_and_roles_in_use(app: Application) {
    let manager = custom(
        "Manager",
        &["roles.view", "roles.create", "roles.edit", "roles.delete", "pages.view"],
    )
    .await;
    let actor = user_with(&manager).await;
    let editor = preset("editor").await;
    let busy = custom("Busy", &["pages.view"]).await;
    user_with(&busy).await;

    let mut granting = rows_except(&[]).await;
    granting.push(json!({ "id": null, "name": "Boss", "abilities": ["users.delete"] }));
    app.put("/admin/settings/roles")
        .acting_as(&actor)
        .json(json!({ "roles": granting }))
        .await
        .assert_invalid_messages(&[("roles", NOT_HELD)]);

    let mut stripping = rows_except(&[]).await;
    for role in &mut stripping {
        if role["id"] == editor.id {
            role["abilities"] = json!([]);
        }
    }
    app.put("/admin/settings/roles")
        .acting_as(&actor)
        .json(json!({ "roles": stripping }))
        .await
        .assert_invalid_messages(&[("roles", NOT_HELD)]);

    app.put("/admin/settings/roles")
        .acting_as(&actor)
        .json(json!({ "roles": rows_except(&[busy.id]).await }))
        .await
        .assert_invalid_messages(&[("roles", &STILL_IN_USE.replace(":name", "Busy"))]);

    let mut unnamed = rows_except(&[]).await;
    let last = unnamed.len() - 1;
    unnamed[last]["name"] = json!(" ");
    app.put("/admin/settings/roles")
        .acting_as(&actor)
        .json(json!({ "roles": unnamed }))
        .await
        .assert_invalid_messages(&[(format!("roles.{last}.name").as_str(), NAME_REQUIRED)]);

    assert!(Role::find(busy.id).await.unwrap().is_some());
    assert_eq!(
        Role::find(editor.id).await.unwrap().unwrap().abilities.0,
        editor.abilities.0
    );
}

#[laravel::test]
async fn full_access_and_system_roles_keep_their_abilities(app: Application) {
    let owner_role = preset("owner").await;
    let owner = user_with(&owner_role).await;
    let member = preset("member").await;

    app.put("/admin/settings/roles")
        .acting_as(&owner)
        .json(json!({ "roles": [
            { "id": owner_role.id, "name": "Owner", "abilities": ["pages.view"] },
            { "id": member.id, "name": "Member", "abilities": ["pages.view"] },
        ] }))
        .await
        .assert_redirect();

    assert!(Role::find(owner_role.id).await.unwrap().unwrap().abilities.0.is_empty());
    assert!(Role::find(member.id).await.unwrap().unwrap().abilities.0.is_empty());
}

#[laravel::test]
async fn adding_or_removing_roles_needs_those_abilities(app: Application) {
    let keeper = custom("Keeper", &["roles.view", "roles.edit", "pages.view"]).await;
    let actor = user_with(&keeper).await;
    let spare = custom("Spare", &["pages.view"]).await;

    let mut adding = rows_except(&[]).await;
    adding.push(json!({ "id": null, "name": "Readers", "abilities": ["pages.view"] }));
    app.put("/admin/settings/roles")
        .acting_as(&actor)
        .json(json!({ "roles": adding }))
        .await
        .assert_forbidden();

    app.put("/admin/settings/roles")
        .acting_as(&actor)
        .json(json!({ "roles": rows_except(&[spare.id]).await }))
        .await
        .assert_forbidden();

    assert!(Role::find(spare.id).await.unwrap().is_some());
    assert_eq!(Role::query().filter(Role::name.eq("Readers")).count().await.unwrap(), 0);
}

#[laravel::test]
async fn a_role_with_access_you_lack_cannot_be_removed(app: Application) {
    let manager = custom("Manager", &["roles.view", "roles.edit", "roles.delete"]).await;
    let actor = user_with(&manager).await;
    let powerful = custom("Powerful", &["users.delete"]).await;

    app.put("/admin/settings/roles")
        .acting_as(&actor)
        .json(json!({ "roles": rows_except(&[powerful.id]).await }))
        .await
        .assert_invalid_messages(&[("roles", NOT_HELD)]);

    assert!(Role::find(powerful.id).await.unwrap().is_some());
}

#[laravel::test]
async fn custom_role_abilities_change_and_new_keys_never_clash(app: Application) {
    let admin = user_with(&preset("admin").await).await;
    preset("editor").await;
    let writers = custom("Writers", &["pages.view"]).await;
    let mut rows = rows_except(&[]).await;
    for role in &mut rows {
        if role["id"] == writers.id {
            role["abilities"] = json!(["pages.view", "pages.edit"]);
        }
    }
    rows.push(json!({ "id": null, "name": "Editor", "abilities": [] }));

    app.put("/admin/settings/roles")
        .acting_as(&admin)
        .json(json!({ "roles": rows }))
        .await
        .assert_redirect();

    assert_eq!(
        Role::find(writers.id).await.unwrap().unwrap().abilities.0,
        ["pages.edit", "pages.view"]
    );
    assert_eq!(
        Role::query()
            .filter(Role::key.eq("editor-2"))
            .first()
            .await
            .unwrap()
            .unwrap()
            .name,
        "Editor"
    );
}

#[laravel::test]
async fn protected_roles_survive_being_left_out_of_a_save(app: Application) {
    let admin = user_with(&preset("admin").await).await;
    let owner = preset("owner").await;
    let member = preset("member").await;
    let rows = rows_except(&[owner.id, member.id]).await;

    app.put("/admin/settings/roles")
        .acting_as(&admin)
        .json(json!({ "roles": rows }))
        .await
        .assert_redirect();

    assert!(Role::find(owner.id).await.unwrap().is_some());
    assert!(Role::find(member.id).await.unwrap().is_some());
    assert_eq!(
        Activity::query()
            .filter(Activity::event.eq("role.deleted"))
            .count()
            .await
            .unwrap(),
        0
    );
}

#[laravel::test]
async fn a_roles_manager_can_take_away_access_including_access_that_no_longer_exists(app: Application) {
    let manager = custom(
        "Manager",
        &["roles.view", "roles.create", "roles.edit", "roles.delete", "pages.view"],
    )
    .await;
    let actor = user_with(&manager).await;
    let retired = custom("Retired", &["pages.view", "records.retired.view"]).await;
    user_with(&retired).await;

    let mut rows = rows_except(&[]).await;
    for role in &mut rows {
        if role["id"] == retired.id {
            role["abilities"] = json!([]);
        }
    }
    app.put("/admin/settings/roles")
        .acting_as(&actor)
        .json(json!({ "roles": rows }))
        .await
        .assert_redirect()
        .assert_session_missing("errors");

    assert!(Role::find(retired.id).await.unwrap().unwrap().abilities.0.is_empty());
}
