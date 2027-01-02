use laravel::auth::Auth;
use laravel::db::Condition;
use laravel::hash::{self, Password};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::{ValidRequest, ValidatesRequest, invalid};
use serde_json::{Value, json};

use crate::localization;
use crate::models::{Role, User};
use crate::services::account_emails;
use crate::services::activity_log::{ActivityEvent, entry};
use crate::services::content_editor::CHANGES_SAVED;
use crate::services::impersonation;
use crate::services::invitations::{self, SendStatus};
use crate::services::permissions::{self, Resource, VIEW, ability_keys_of};
use crate::services::search_words::every_word;
use crate::services::site_bundle::MEDIA_DISK;
use crate::services::site_forms::DomainEnding;
use crate::services::site_settings::SiteSettings;
use crate::services::user_guard::UserGuard;
use crate::services::{two_factor, viewer_clock};

pub const PER_PAGE: u64 = 20;
pub const MANAGE_REFUSED: &str = "You can’t change an account with more access than yours.";
pub const ROLE_TOO_HIGH: &str = "You can’t give out more access than you have.";
pub const OWN_ROLE: &str = "You cannot change your own role.";
pub const KEEP_FULL_ACCESS_ROLE: &str = "The site must keep at least one full-access role.";
pub const ADDED_WITHOUT_MAIL: &str = ":name was added, but no invitation could be emailed because no email provider is set up. Set one up under Settings → Integrations, then send the invitation from their profile.";
pub const MAIL_NOT_CONFIGURED: &str =
    "No email provider is set up, so the invitation cannot be sent. Set one up under Settings → Integrations.";
pub const INVITATION_SENT: &str = "Invitation email sent to :email";
pub const TWO_FACTOR_TURNED_OFF: &str = "Two-factor authentication is now off for :name.";
pub const INVITATION_TOO_SOON: &str = "The invitation could not be sent just yet. Please try again in a minute.";

pub async fn authorize(auth: &Auth<User>, ability: &str) -> laravel::Result<User> {
    let user = auth.user().await?.ok_or_else(|| laravel::abort(403))?;

    if !user.may(ability).await? {
        return Err(laravel::abort(403));
    }

    Ok(user)
}

async fn requester_may(request: &Request, ability: &str) -> laravel::Result<Option<User>> {
    let Some(user) = request.user::<User>().await? else {
        return Ok(None);
    };

    Ok(user.may(ability).await?.then_some(user))
}

pub fn toast(text: String, variant: &str, duration: Option<u32>) -> Value {
    json!({ "id": laravel::str::random(12), "text": text, "variant": variant, "duration": duration })
}

pub async fn settings_saved() -> Redirect {
    Redirect::back().with(
        "toast",
        toast(localization::t("Settings saved.").await, "success", None),
    )
}

async fn assignable_roles(guard: &UserGuard) -> laravel::Result<Vec<Role>> {
    Ok(Role::query()
        .order_by(Role::id.asc())
        .get()
        .await?
        .into_iter()
        .filter(|role| role.can_access_admin() && guard.can_assign(role))
        .collect())
}

async fn access_summary(role: &Role, resources: &[Resource]) -> String {
    if role.bypass {
        return localization::t("Full access.").await;
    }
    if ability_keys_of(resources)
        .iter()
        .all(|ability| role.has_ability(ability))
    {
        return localization::t("Full access, except to owners’ accounts.").await;
    }

    let mut manageable = Vec::new();
    let mut viewable = Vec::new();
    for resource in resources {
        let granted: Vec<&str> = resource
            .actions
            .iter()
            .copied()
            .filter(|action| role.has_ability(&resource.ability(action)))
            .collect();
        if granted.iter().any(|action| *action != VIEW) {
            manageable.push(localization::t(&resource.label).await);
        } else if !granted.is_empty() {
            viewable.push(localization::t(&resource.label).await);
        }
    }

    let mut sentences = Vec::new();
    for (text, labels) in [
        ("Can manage: :names.", manageable),
        ("Can only view: :names.", viewable),
    ] {
        if !labels.is_empty() {
            sentences.push(localization::t_with(text, &[("names", &labels.join(", "))]).await);
        }
    }

    sentences.join(" ")
}

async fn role_options(roles: &[Role]) -> laravel::Result<Vec<Value>> {
    let resources = permissions::resources().await?;
    let mut options = Vec::new();
    for role in roles {
        options.push(json!({
            "id": role.id,
            "name": role.name,
            "access": access_summary(role, &resources).await,
        }));
    }

    Ok(options)
}

async fn manageable(auth: &Auth<User>, id: i64) -> laravel::Result<(User, User, UserGuard)> {
    let actor = authorize(auth, "users.edit").await?;
    let target = User::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let guard = UserGuard::for_actor(Some(&actor)).await?;

    if !guard.can_manage(&target).await? {
        return Err(laravel::abort(403));
    }

    Ok((actor, target, guard))
}

pub async fn photo_url(user: &User) -> laravel::Result<Option<String>> {
    match &user.photo {
        Some(photo) => Ok(Some(storage::disk(MEDIA_DISK)?.url(photo).await?)),
        None => Ok(None),
    }
}

#[laravel::query]
pub struct UserFilters {
    #[default]
    q: String,
    #[default]
    status: String,
    #[default]
    sort: String,
    #[default]
    direction: String,
}

pub fn matching(search: &str) -> Condition {
    every_word(search, |word| {
        let pattern = format!("%{word}%");

        User::name.like(pattern.clone()) | User::email.like(pattern)
    })
}

pub async fn index(auth: Auth<User>, session: Session, Query(filters): Query<UserFilters>) -> laravel::Result<Page> {
    let viewer = authorize(&auth, "users.view").await?;
    let guard = UserGuard::for_actor(Some(&viewer)).await?;
    let can_edit = viewer.may("users.edit").await?;
    let mut query = User::query();

    if !viewer.is_developer().await? {
        query = query.filter(User::id.is_not_in(UserGuard::developer_ids().await?));
    }
    match filters.status.as_str() {
        "active" => query = query.filter(User::active.eq(true)),
        "disabled" => query = query.filter(User::active.eq(false)),
        _ => {}
    }
    let search = filters.q.trim();
    if !search.is_empty() {
        query = query.filter(matching(search));
    }
    let ascending = filters.direction == "asc";
    let sort = match filters.sort.as_str() {
        "name" => "name",
        "email" => "email",
        "last_seen_at" => "last_seen_at",
        _ => "created_at",
    };
    query = match (sort, ascending) {
        ("name", true) => query.order_by(User::name.asc()),
        ("name", false) => query.order_by(User::name.desc()),
        ("email", true) => query.order_by(User::email.asc()),
        ("email", false) => query.order_by(User::email.desc()),
        ("last_seen_at", true) => query.order_by(User::last_seen_at.asc()),
        ("last_seen_at", false) => query.order_by(User::last_seen_at.desc()),
        (_, true) => query.order_by(User::created_at.asc()),
        _ => query.order_by(User::created_at.desc()),
    };

    let page = query
        .order_by(User::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let roles = Role::query().get().await?;
    let never = localization::t("Never").await;
    let mut rows = Vec::new();

    for user in page.items() {
        let manageable = can_edit && guard.can_manage(user).await?;

        rows.push(json!({
            "id": user.id,
            "name": user.name,
            "email": user.email,
            "photo_url": photo_url(user).await?,
            "role": roles.iter().find(|role| Some(role.id) == user.role_id).map(|role| role.name.clone()),
            "active": user.active,
            "signed_in": user.last_seen_at.is_some(),
            "invited": user.invited_at.is_some(),
            "last_seen": user.last_seen_at.map_or_else(|| never.clone(), viewer_clock::shown_utc),
            "can_manage": manageable,
            "can_impersonate": manageable && impersonation::can_start(&viewer, user, &session).await?,
        }));
    }

    let mut users = serde_json::to_value(page.map(|user| user.id))?;
    users["data"] = Value::Array(rows);
    let assignable = assignable_roles(&guard).await?;
    let default_role = assignable
        .iter()
        .find(|role| role.key == "editor")
        .or_else(|| assignable.first())
        .map(|role| role.id);

    Ok(inertia::render(
        "Users/Index",
        props! {
            users => users,
            filters => json!({ "q": filters.q, "status": filters.status, "sort": sort, "direction": if ascending { "asc" } else { "desc" } }),
            roles => role_options(&assignable).await?,
            default_role_id => default_role,
            mail_configured => SiteSettings::current().await?.mail_configured(),
            can_create => viewer.may("users.create").await?,
        },
    ))
}

#[laravel::input]
pub struct NewUser {
    #[validate(required.message("Enter a name."), max_length(255).message("Use :max characters or fewer."))]
    name: String,
    #[validate(required.message("Enter an email address."), email.message("Enter a valid email address, such as name@example.com."), DomainEnding.message("Enter a valid email address, such as name@example.com."), max_length(255).message("Use :max characters or fewer."), unique(User::email).message("This email address is already in use."))]
    email: String,
    #[validate(required.message("Choose a role."))]
    role_id: i64,
}

impl ValidatesRequest for NewUser {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        Ok(requester_may(request, "users.create").await?.is_some())
    }
}

pub async fn store(auth: Auth<User>, form: ValidRequest<NewUser>) -> laravel::Result<Redirect> {
    let inviter = authorize(&auth, "users.create").await?;
    let guard = UserGuard::for_actor(Some(&inviter)).await?;
    let Some(role) = assignable_roles(&guard)
        .await?
        .into_iter()
        .find(|role| role.id == form.role_id)
    else {
        invalid!(role_id => localization::t("Choose a role from the list.").await);
    };

    let password = hash::make(&Password::from(laravel::str::random(16))).await?;
    let mut user = create!(User {
        name: form.name.clone(),
        email: form.email.to_lowercase(),
        password: password,
        role_id: role.id,
        active: true,
    })
    .await?;

    entry(ActivityEvent::UserInvited)
        .user_subject(&user)
        .properties(json!({ "role": role.name }))
        .record()
        .await;

    let message = match invitations::send(&inviter, &mut user).await? {
        SendStatus::NotConfigured => toast(
            localization::t(ADDED_WITHOUT_MAIL).await.replace(":name", &user.name),
            "warning",
            Some(10_000),
        ),
        _ => toast(
            localization::t(INVITATION_SENT).await.replace(":email", &user.email),
            "success",
            None,
        ),
    };

    Ok(Redirect::back().with("toast", message))
}

pub async fn toggle(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let actor = authorize(&auth, "users.edit").await?;
    let mut target = User::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let guard = UserGuard::for_actor(Some(&actor)).await?;

    let refusal = if !guard.can_manage(&target).await? {
        Some(MANAGE_REFUSED)
    } else if target.active {
        guard.login_lock_reason(&target).await?
    } else {
        None
    };

    if let Some(refusal) = refusal {
        return Ok(Redirect::back().with("toast", toast(localization::t(refusal).await, "danger", None)));
    }

    let active = !target.active;
    update!(target { active: active }).await?;
    entry(if active {
        ActivityEvent::UserEnabled
    } else {
        ActivityEvent::UserDisabled
    })
    .user_subject(&target)
    .record()
    .await;

    Ok(Redirect::back())
}

pub async fn edit(auth: Auth<User>, session: Session, Params(id): Params<i64>) -> laravel::Result<Page> {
    let (actor, user, guard) = manageable(&auth, id).await?;
    let roles: Vec<Role> = Role::query()
        .order_by(Role::id.asc())
        .get()
        .await?
        .into_iter()
        .filter(|role| Some(role.id) == user.role_id || guard.can_assign(role))
        .collect();
    let lock_reason = match guard.login_lock_reason(&user).await? {
        Some(reason) => Some(localization::t(reason).await),
        None => None,
    };

    Ok(inertia::render(
        "Users/Edit",
        props! {
            user => json!({
                "id": user.id,
                "name": user.name,
                "email": user.email,
                "photo_url": photo_url(&user).await?,
                "role_id": user.role_id,
                "active": user.active,
                "invited_on": user.invited_at.map(viewer_clock::shown_day),
                "invite_pending": user.last_seen_at.is_none(),
                "last_seen_at": user.last_seen_at.map(|seen| format!("{seen}Z")),
            }),
            roles => role_options(&roles).await?,
            lock_reason => lock_reason,
            is_self => actor.id == user.id,
            two_factor_on => actor.id != user.id && user.has_enabled_two_factor(),
            can_impersonate => impersonation::can_start(&actor, &user, &session).await?,
        },
    ))
}

#[laravel::input]
pub struct UserUpdate {
    #[validate(required.message("Enter a name."), max_length(255).message("Use :max characters or fewer."))]
    name: String,
    #[validate(required.message("Enter an email address."), email.message("Enter a valid email address, such as name@example.com."), DomainEnding.message("Enter a valid email address, such as name@example.com."), max_length(255).message("Use :max characters or fewer."), unique(User::email, ignore = route("user")).message("This email address is already in use."))]
    email: String,
    #[validate(required.message("Choose a role."))]
    role_id: i64,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    remove_photo: bool,
    #[validate(password, confirmed.message("The passwords don’t match."))]
    password: Option<Password>,
}

impl ValidatesRequest for UserUpdate {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let Some(actor) = requester_may(request, "users.edit").await? else {
            return Ok(false);
        };
        let target: User = request.model("user").await?;

        UserGuard::for_actor(Some(&actor)).await?.can_manage(&target).await
    }
}

pub async fn update(
    auth: Auth<User>,
    Params(id): Params<i64>,
    form: ValidRequest<UserUpdate>,
) -> laravel::Result<Redirect> {
    let (actor, mut user, guard) = manageable(&auth, id).await?;
    let email = form.email.trim().to_lowercase();

    if User::query()
        .filter(User::email.eq(email.clone()) & User::id.ne(user.id))
        .exists()
        .await?
    {
        invalid!(email => localization::t("This email address is already in use.").await);
    }

    let Some(target_role) = Role::find(form.role_id).await? else {
        invalid!(role_id => localization::t("Choose a role from the list.").await);
    };
    let current_role = user.assigned_role().await?;
    let role_changed = user.role_id != Some(target_role.id);

    if role_changed && !guard.can_assign(&target_role) {
        invalid!(role_id => localization::t(ROLE_TOO_HIGH).await);
    }
    if role_changed && user.id == actor.id {
        invalid!(role_id => localization::t(OWN_ROLE).await);
    }
    if current_role.as_ref().is_some_and(|role| role.bypass)
        && !target_role.bypass
        && UserGuard::is_last_full_access_user(&user).await?
    {
        invalid!(role_id => localization::t(KEEP_FULL_ACCESS_ROLE).await);
    }
    if !form.active
        && let Some(reason) = guard.login_lock_reason(&user).await?
    {
        invalid!(active => localization::t(reason).await);
    }

    let active_changed = user.active != form.active;
    let old_email = (user.email != email).then(|| user.email.clone());
    let remove_photo = form.remove_photo && user.photo.is_some();

    if remove_photo && let Some(photo) = &user.photo {
        storage::disk(MEDIA_DISK)?.delete(photo).await?;
    }

    update!(user {
        name: form.name.clone(),
        email: email,
        role_id: target_role.id,
        active: form.active,
    })
    .await?;

    if old_email.is_some() {
        update!(user {
            email_verified_at: None::<laravel::time::Timestamp>
        })
        .await?;
    }
    if remove_photo {
        update!(user { photo: None::<String> }).await?;
    }
    if let Some(password) = form.password.as_ref().filter(|password| !password.as_str().is_empty()) {
        let hash = hash::make(password).await?;
        update!(user { password: hash }).await?;
    }
    if role_changed {
        entry(ActivityEvent::UserRoleChanged)
            .user_subject(&user)
            .properties(json!({
                "from": current_role.map(|role| role.name),
                "to": target_role.name,
            }))
            .record()
            .await;
    }
    if active_changed {
        entry(if user.active {
            ActivityEvent::UserEnabled
        } else {
            ActivityEvent::UserDisabled
        })
        .user_subject(&user)
        .record()
        .await;
    }
    if let Some(old_email) = old_email {
        entry(ActivityEvent::UserEmailChanged)
            .user_subject(&user)
            .properties(json!({ "from": old_email, "to": user.email }))
            .record()
            .await;

        if actor.id != user.id && user.last_seen_at.is_some() && SiteSettings::current().await?.mail_configured() {
            account_emails::send_email_address_changed(&old_email).await?;
        }
    }

    Ok(Redirect::back().with("toast", toast(localization::t(CHANGES_SAVED).await, "success", None)))
}

pub async fn send_invitation(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let (actor, mut user, _) = manageable(&auth, id).await?;

    let message = match invitations::send(&actor, &mut user).await? {
        SendStatus::NotConfigured => toast(localization::t(MAIL_NOT_CONFIGURED).await, "warning", Some(10_000)),
        SendStatus::Sent => toast(
            localization::t(INVITATION_SENT).await.replace(":email", &user.email),
            "success",
            None,
        ),
        SendStatus::TooSoon => toast(localization::t(INVITATION_TOO_SOON).await, "warning", None),
    };

    Ok(Redirect::back().with("toast", message))
}

pub async fn turn_off_two_factor(auth: Auth<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let (actor, mut user, _) = manageable(&auth, id).await?;

    if actor.id == user.id {
        return Err(laravel::abort(403));
    }
    if !user.has_enabled_two_factor() {
        return Ok(Redirect::back());
    }

    two_factor::disable(&mut user).await?;
    entry(ActivityEvent::UserTwoFactorOff)
        .user_subject(&user)
        .record()
        .await;

    if SiteSettings::current().await?.mail_configured() {
        account_emails::send_two_factor_turned_off(&user).await?;
    }

    let text = localization::t_with(TWO_FACTOR_TURNED_OFF, &[("name", &user.name)]).await;

    Ok(Redirect::back().with("toast", toast(text, "success", None)))
}
