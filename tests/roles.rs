use app::models::{RecordType, Role, User};
use app::policies::AbilityPolicy;
use app::services::user_guard::{LAST_FULL_ACCESS, SELF_LOCK, UserGuard};
use app::services::{permissions, role_presets};
use laravel::model::update;
use laravel::testing::prelude::*;

async fn user_with(key: &str) -> User {
    let role = Role::preset(key).await.unwrap();

    User::factory().role(&role).create().await.unwrap()
}

async fn record_type(key: &str, position: u32) -> RecordType {
    let key = key.to_owned();

    RecordType::factory()
        .state(move |record_type, _| record_type.key(key.clone()).name(key.clone()).position(position))
        .create()
        .await
        .unwrap()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[laravel::test]
async fn a_fresh_install_has_the_six_preset_roles(_app: Application) {
    let roles = Role::query().order_by(Role::id).get().await.unwrap();
    let summary: Vec<_> = roles
        .iter()
        .map(|role| (role.key.as_str(), role.name.as_str(), role.bypass, role.is_protected))
        .collect();

    assert_eq!(
        summary,
        [
            ("owner", "Owner", true, true),
            ("admin", "Administrator", false, false),
            ("editor", "Editor", false, false),
            ("author", "Author", false, false),
            ("member", "Member", false, true),
            ("developer", "Developer", true, true),
        ]
    );
    assert_eq!(roles[1].abilities.0.len(), 27);
    assert_eq!(
        roles[2].abilities.0,
        strings(&[
            "pages.view",
            "pages.create",
            "pages.edit",
            "pages.delete",
            "categories.view",
            "categories.create",
            "categories.edit",
            "categories.delete",
            "inbox.view",
            "inbox.delete",
        ])
    );
    assert!(roles[3].abilities.0.is_empty());
}

#[laravel::test]
async fn every_record_type_adds_its_own_abilities_in_order(_app: Application) {
    record_type("events", 2).await;
    record_type("products", 1).await;

    let resources = permissions::resources().await.unwrap();
    let records: Vec<_> = resources
        .iter()
        .filter(|resource| resource.group == permissions::GROUP_RECORDS)
        .map(|resource| (resource.key.as_str(), resource.label.as_str(), resource.actions.len()))
        .collect();

    assert_eq!(
        records,
        [("records.products", "products", 4), ("records.events", "events", 4)]
    );
    assert!(permissions::is_valid_ability("records.events.delete").await.unwrap());
    assert!(permissions::is_valid_ability("settings.edit").await.unwrap());
    assert!(!permissions::is_valid_ability("settings.delete").await.unwrap());
    assert!(!permissions::is_valid_ability("records.missing.view").await.unwrap());
}

#[laravel::test]
async fn presets_grant_record_types_by_role(_app: Application) {
    record_type("events", 0).await;

    let editor = role_presets::find("editor").await.unwrap().unwrap();
    let author = role_presets::find("author").await.unwrap().unwrap();
    let admin = Role::preset("admin").await.unwrap();

    assert!(editor.abilities.contains(&"records.events.delete".to_owned()));
    assert!(!editor.abilities.contains(&"users.view".to_owned()));
    assert_eq!(
        author.abilities,
        strings(&["records.events.view", "records.events.create", "records.events.edit"])
    );
    assert_eq!(admin.abilities.0.len(), 31);
    assert_eq!(Role::query().filter(Role::key.eq("admin")).count().await.unwrap(), 1);
    assert!(role_presets::find("guest").await.unwrap().is_none());
    assert!(Role::preset("guest").await.is_err());
    assert_eq!(role_presets::record_type_actions("author"), ["view", "create", "edit"]);
    assert!(role_presets::record_type_actions("member").is_empty());
}

#[laravel::test]
async fn abilities_follow_the_role(_app: Application) {
    let owner = user_with("owner").await;
    let developer = user_with("developer").await;
    let editor = user_with("editor").await;
    let member = user_with("member").await;
    let nobody = User::factory().create().await.unwrap();

    let checks = [
        (&owner, "users.delete", true),
        (&owner, "view_dashboard", true),
        (&owner, "developer", false),
        (&developer, "developer", true),
        (&developer, "settings.edit", true),
        (&editor, "pages.edit", true),
        (&editor, "users.view", false),
        (&editor, "pages", false),
        (&member, "pages.view", false),
        (&nobody, "pages.view", false),
        (&nobody, "developer", false),
    ];

    for (user, ability, expected) in checks {
        assert_eq!(
            user.can(AbilityPolicy::allows, ability).await.unwrap(),
            expected,
            "{} / {ability}",
            user.assigned_role()
                .await
                .unwrap()
                .map_or("none".to_owned(), |role| role.key)
        );
    }

    assert!(editor.authorize(AbilityPolicy::allows, "users.view").await.is_err());
    assert!(editor.can_access_admin().await.unwrap());
    assert!(!member.can_access_admin().await.unwrap());
}

#[laravel::test]
async fn only_developers_see_a_developer_by_name(_app: Application) {
    let developer = user_with("developer").await;
    let owner = user_with("owner").await;

    assert_eq!(developer.visible_name(Some(&owner)).await.unwrap(), "Developer");
    assert_eq!(developer.visible_name(None).await.unwrap(), "Developer");
    assert_eq!(developer.visible_name(Some(&developer)).await.unwrap(), developer.name);
    assert_eq!(owner.visible_name(None).await.unwrap(), owner.name);
}

#[laravel::test]
async fn a_role_is_in_use_while_someone_has_it(_app: Application) {
    let role = Role::preset("author").await.unwrap();

    assert!(!role.is_in_use().await.unwrap());

    User::factory().role(&role).create().await.unwrap();

    assert!(role.is_in_use().await.unwrap());
}

#[laravel::test]
async fn staff_only_hand_out_access_they_have(_app: Application) {
    let owner = user_with("owner").await;
    let developer = user_with("developer").await;
    let admin = user_with("admin").await;
    let editor = user_with("editor").await;

    let owner_guard = UserGuard::for_actor(Some(&owner)).await.unwrap();
    let admin_guard = UserGuard::for_actor(Some(&admin)).await.unwrap();
    let editor_guard = UserGuard::for_actor(Some(&editor)).await.unwrap();
    let guest_guard = UserGuard::for_actor(None).await.unwrap();

    assert!(editor_guard.can_grant(&strings(&["pages.view"])));
    assert!(!editor_guard.can_grant(&strings(&["pages.view", "users.view"])));
    assert!(owner_guard.can_grant(&strings(&["users.view"])));
    assert!(guest_guard.can_grant(&[]));
    assert!(!guest_guard.can_grant(&strings(&["pages.view"])));

    let developer_role = Role::preset("developer").await.unwrap();
    let owner_role = Role::preset("owner").await.unwrap();
    let editor_role = Role::preset("editor").await.unwrap();
    let admin_role = Role::preset("admin").await.unwrap();

    assert!(!owner_guard.can_assign(&developer_role));
    assert!(owner_guard.can_assign(&owner_role));
    assert!(!admin_guard.can_assign(&owner_role));
    assert!(admin_guard.can_assign(&editor_role));
    assert!(!editor_guard.can_assign(&admin_role));

    assert!(!owner_guard.can_manage(&developer).await.unwrap());
    assert!(
        UserGuard::for_actor(Some(&developer))
            .await
            .unwrap()
            .can_manage(&developer)
            .await
            .unwrap()
    );
    assert!(owner_guard.can_manage(&admin).await.unwrap());
    assert!(admin_guard.can_manage(&editor).await.unwrap());
    assert!(!admin_guard.can_manage(&owner).await.unwrap());
    assert!(!editor_guard.can_manage(&admin).await.unwrap());
    assert!(
        editor_guard
            .can_manage(&User::factory().create().await.unwrap())
            .await
            .unwrap()
    );
}

#[laravel::test]
async fn the_last_full_access_user_cannot_be_locked_out(_app: Application) {
    let owner = user_with("owner").await;
    let admin = user_with("admin").await;
    let admin_guard = UserGuard::for_actor(Some(&admin)).await.unwrap();

    assert_eq!(admin_guard.login_lock_reason(&admin).await.unwrap(), Some(SELF_LOCK));
    assert_eq!(
        admin_guard.login_lock_reason(&owner).await.unwrap(),
        Some(LAST_FULL_ACCESS)
    );
    assert_eq!(
        admin_guard.login_lock_reason(&user_with("editor").await).await.unwrap(),
        None
    );

    let mut developer = user_with("developer").await;

    assert_eq!(admin_guard.login_lock_reason(&owner).await.unwrap(), None);

    update!(developer { active: false }).await.unwrap();

    assert!(UserGuard::is_last_full_access_user(&owner).await.unwrap());
}

#[laravel::test]
async fn without_any_full_access_role_every_user_counts_as_the_last_one(_app: Application) {
    let editor = user_with("editor").await;
    Role::query().update().bypass(false).await.unwrap();

    assert!(UserGuard::is_last_full_access_user(&editor).await.unwrap());
}

#[laravel::test(app = app::testing::create_on_sqlite)]
async fn the_permission_list_keeps_the_built_in_resources_when_record_types_cannot_be_read(_app: Application) {
    laravel::db::query!("DROP TABLE record_types")
        .statement()
        .await
        .unwrap();

    let resources = permissions::resources().await.unwrap();

    assert!(!resources.is_empty());
    assert!(
        resources
            .iter()
            .all(|resource| resource.group != permissions::GROUP_RECORDS)
    );
}
