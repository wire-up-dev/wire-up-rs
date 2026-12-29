use std::collections::{BTreeMap, HashMap};

use laravel::context;
use laravel::model::create;
use laravel::prelude::ToSpan;
use laravel::str::Str;
use serde::Serialize;
use serde_json::{Value, json};

use crate::localization;
use crate::models::{Activity, Booking, Category, Order, Page, Record, RecordType, Role, Submission, User};
use crate::services::redirects;
use crate::services::search_words::every_word;
use crate::services::shop;
use crate::services::site_settings::SiteSettings;
use crate::services::user_guard::UserGuard;
use crate::services::viewer_clock;

pub const DAYS_KEPT: i64 = 180;
pub const PER_PAGE: u64 = 50;
pub const WITH_SIGN_INS: &str = "all";
const ROUTINE_SIGN_INS: [&str; 2] = [ActivityEvent::SignedIn.value(), ActivityEvent::SignedOut.value()];
pub const IP_KEY: &str = "activity.ip";
pub const USER_KEY: &str = "activity.user";
pub const IMPERSONATOR_KEY: &str = "activity.impersonator";
pub const SOURCE_KEY: &str = "revision_source";

macro_rules! activity_events {
    ($($variant:ident => $value:literal, $label:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum ActivityEvent {
            $($variant,)*
        }

        impl ActivityEvent {
            pub const ALL: &[Self] = &[$(Self::$variant,)*];

            pub const fn value(self) -> &'static str {
                match self {
                    $(Self::$variant => $value,)*
                }
            }

            pub const fn label(self) -> &'static str {
                match self {
                    $(Self::$variant => $label,)*
                }
            }
        }
    };
}

activity_events! {
    PageCreated => "page.created", "Created page";
    PageUpdated => "page.updated", "Edited page";
    PagePublished => "page.published", "Published page";
    PageScheduled => "page.scheduled", "Scheduled page";
    PageUnpublished => "page.unpublished", "Unpublished page";
    PageDuplicated => "page.duplicated", "Duplicated page";
    PageDeleted => "page.deleted", "Deleted page";
    PageDraftSaved => "page.draft_saved", "Saved page draft";
    PageDraftDiscarded => "page.draft_discarded", "Discarded page draft";
    RecordCreated => "record.created", "Created record";
    RecordUpdated => "record.updated", "Edited record";
    RecordPublished => "record.published", "Published record";
    RecordScheduled => "record.scheduled", "Scheduled record";
    RecordUnpublished => "record.unpublished", "Unpublished record";
    RecordDuplicated => "record.duplicated", "Duplicated record";
    RecordDeleted => "record.deleted", "Deleted record";
    RecordRestored => "record.restored", "Restored record";
    RecordPurged => "record.purged", "Deleted record for good";
    RecordDraftSaved => "record.draft_saved", "Saved record draft";
    RecordDraftDiscarded => "record.draft_discarded", "Discarded record draft";
    RecordTypeCreated => "record_type.created", "Created content type";
    RecordTypeUpdated => "record_type.updated", "Changed content type";
    RecordTypeDeleted => "record_type.deleted", "Deleted content type";
    CategoryCreated => "category.created", "Created category";
    CategoryUpdated => "category.updated", "Changed category";
    CategoryDeleted => "category.deleted", "Deleted category";
    MediaUploaded => "media.uploaded", "Uploaded file";
    MediaMadePrivate => "media.made_private", "Made file private";
    MediaMadePublic => "media.made_public", "Made file public";
    MediaDeleted => "media.deleted", "Deleted file";
    SettingsUpdated => "settings.updated", "Changed settings";
    RoleCreated => "role.created", "Created role";
    RoleUpdated => "role.updated", "Changed role";
    RoleDeleted => "role.deleted", "Deleted role";
    RedirectSaved => "redirect.saved", "Saved redirect";
    RedirectsImported => "redirect.imported", "Imported redirects";
    RedirectDeleted => "redirect.deleted", "Deleted redirect";
    UserInvited => "user.invited", "Invited user";
    UserRoleChanged => "user.role_changed", "Changed user role";
    UserEnabled => "user.enabled", "Enabled account";
    UserDisabled => "user.disabled", "Disabled account";
    UserDeleted => "user.deleted", "Deleted account";
    ImpersonationStarted => "user.impersonation_started", "Logged in as user";
    ImpersonationStopped => "user.impersonation_stopped", "Returned to the admin";
    SignedIn => "auth.signed_in", "Signed in";
    SignedOut => "auth.signed_out", "Signed out";
    SignInFailed => "auth.failed", "Failed sign-in";
    LockedOut => "auth.locked_out", "Locked out";
    TwoFactorFailed => "auth.two_factor_failed", "Wrong two-factor code";
    PasskeyAdded => "auth.passkey_added", "Added passkey";
    PasskeyRemoved => "auth.passkey_removed", "Removed passkey";
    AccessTokenCreated => "auth.token_created", "Created MCP token";
    AccessTokenRevoked => "auth.token_revoked", "Revoked MCP token";
    OrderFulfilled => "order.fulfilled", "Fulfilled order";
    OrderReopened => "order.reopened", "Marked order as not fulfilled";
    OrderRefunded => "order.refunded", "Refunded order";
    OrderCancelled => "order.cancelled", "Cancelled order";
    BookingCreated => "booking.created", "Added booking";
    BookingRescheduled => "booking.rescheduled", "Moved booking";
    BookingCancelled => "booking.cancelled", "Cancelled booking";
    BookingDeleted => "booking.deleted", "Deleted booking";
    SubmissionDeleted => "submission.deleted", "Deleted message";
    SiteImported => "system.site_imported", "Imported site";
    BackupCreated => "system.backup_created", "Created backup";
    BackupFailed => "system.backup_failed", "Backup failed";
    BackupDeleted => "system.backup_deleted", "Deleted backup";
    BackupOffsiteFailed => "system.backup_offsite_failed", "Off-site copy failed";
    SystemUpdated => "system.updated", "Updated Wire Up";
    WebhookFailed => "system.webhook_failed", "Webhook failed";
    WebhookCreated => "settings.webhook_created", "Added webhook";
    WebhookUpdated => "settings.webhook_updated", "Changed webhook";
    WebhookDeleted => "settings.webhook_deleted", "Deleted webhook";
    LanguagesUpdated => "settings.languages_updated", "Changed site languages";
}

impl ActivityEvent {
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|event| event.value() == value)
    }

    pub fn area(self) -> ActivityArea {
        match self.value().split('.').next().unwrap_or_default() {
            "page" | "record" | "record_type" | "category" | "media" => ActivityArea::Content,
            "user" => ActivityArea::People,
            "auth" => ActivityArea::SignIns,
            "settings" | "role" | "redirect" => ActivityArea::Settings,
            "order" => ActivityArea::Shop,
            "booking" => ActivityArea::Bookings,
            "submission" => ActivityArea::Inbox,
            _ => ActivityArea::System,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityArea {
    Content,
    People,
    SignIns,
    Settings,
    Shop,
    Bookings,
    Inbox,
    System,
}

impl ActivityArea {
    pub const ALL: [Self; 8] = [
        Self::Content,
        Self::People,
        Self::SignIns,
        Self::Settings,
        Self::Shop,
        Self::Bookings,
        Self::Inbox,
        Self::System,
    ];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|area| area.value() == value)
    }

    pub const fn value(self) -> &'static str {
        match self {
            Self::Content => "content",
            Self::People => "people",
            Self::SignIns => "sign_ins",
            Self::Settings => "settings",
            Self::Shop => "shop",
            Self::Bookings => "bookings",
            Self::Inbox => "inbox",
            Self::System => "system",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Content => "Content",
            Self::People => "People",
            Self::SignIns => "Sign-ins",
            Self::Settings => "Settings",
            Self::Shop => "Shop",
            Self::Bookings => "Bookings",
            Self::Inbox => "Inbox",
            Self::System => "System",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Content => "document-text",
            Self::People => "users",
            Self::SignIns => "key",
            Self::Settings => "cog-6-tooth",
            Self::Shop => "shopping-bag",
            Self::Bookings => "calendar-days",
            Self::Inbox => "inbox",
            Self::System => "server-stack",
        }
    }

    pub fn events(self) -> Vec<&'static str> {
        ActivityEvent::ALL
            .iter()
            .filter(|event| event.area() == self)
            .map(|event| event.value())
            .collect()
    }
}

pub struct Entry {
    event: ActivityEvent,
    subject_type: Option<&'static str>,
    subject_id: Option<i64>,
    subject_label: Option<String>,
    properties: Option<Value>,
    user_id: Option<Option<i64>>,
    impersonator_id: Option<Option<i64>>,
}

pub fn entry(event: ActivityEvent) -> Entry {
    Entry {
        event,
        subject_type: None,
        subject_id: None,
        subject_label: None,
        properties: None,
        user_id: None,
        impersonator_id: None,
    }
}

impl Entry {
    #[must_use]
    pub fn subject(mut self, kind: &'static str, id: i64, label: &str) -> Self {
        self.subject_type = Some(kind);
        self.subject_id = Some(id);
        self.subject_label = Some(label.to_owned());
        self
    }

    #[must_use]
    pub fn user_subject(self, user: &User) -> Self {
        self.subject("user", user.id, &user.name)
    }

    #[must_use]
    pub fn label(mut self, label: &str) -> Self {
        self.subject_label = Some(label.to_owned());
        self
    }

    #[must_use]
    pub fn properties(mut self, properties: Value) -> Self {
        self.properties = Some(properties).filter(|value| value.as_object().is_none_or(|map| !map.is_empty()));
        self
    }

    #[must_use]
    pub fn by(mut self, user_id: Option<i64>) -> Self {
        self.user_id = Some(user_id);
        self
    }

    #[must_use]
    pub fn impersonator(mut self, impersonator_id: Option<i64>) -> Self {
        self.impersonator_id = Some(impersonator_id);
        self
    }

    pub async fn record(self) {
        let event = self.event.value();

        if let Err(error) = self.save().await {
            tracing::error!(%error, event, "unable to record an activity entry");
        }
    }

    async fn save(self) -> laravel::Result<Activity> {
        let user_id = self.user_id.unwrap_or_else(|| context::get_hidden::<i64>(USER_KEY));
        let source = context::get::<String>(SOURCE_KEY)
            .filter(|source| ["editor", "assistant", "agent", "system"].contains(&source.as_str()))
            .unwrap_or_else(|| if user_id.is_none() { "system" } else { "editor" }.to_owned());

        create!(Activity {
            user_id,
            impersonator_id: self
                .impersonator_id
                .unwrap_or_else(|| context::get_hidden::<i64>(IMPERSONATOR_KEY)),
            source,
            event: self.event.value(),
            subject_type: self.subject_type,
            subject_id: self.subject_id,
            subject_label: self.subject_label.map(|label| label.limit(250)),
            properties: self.properties,
            ip: context::get_hidden::<String>(IP_KEY),
            created_at: laravel::now(),
        })
        .await
    }
}

pub fn remember_request(ip: Option<String>, user_id: Option<i64>, impersonator_id: Option<i64>) {
    if let Some(ip) = ip {
        context::add_hidden(IP_KEY, ip);
    }
    if let Some(user_id) = user_id {
        context::add_hidden(USER_KEY, user_id);
    }
    if let Some(impersonator_id) = impersonator_id {
        context::add_hidden(IMPERSONATOR_KEY, impersonator_id);
    }
}

pub async fn prune() -> laravel::Result<u64> {
    Activity::query()
        .filter(Activity::created_at.lt(laravel::now() - DAYS_KEPT.days()))
        .delete()
        .await
}

#[derive(Debug, Clone, Default)]
pub struct Filters {
    pub area: String,
    pub person: String,
    pub search: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActivityRow {
    pub id: i64,
    pub event: String,
    pub label: String,
    pub area: Option<&'static str>,
    pub icon: Option<&'static str>,
    pub actor: String,
    pub acting_as: Option<String>,
    pub via_assistant: bool,
    pub subject: Option<String>,
    pub subject_type: Option<String>,
    pub subject_id: Option<i64>,
    pub subject_url: Option<String>,
    pub details: Option<String>,
    pub ip: Option<String>,
    pub created_at: String,
    pub when: String,
}

async fn hides_developers(viewer: &User) -> laravel::Result<bool> {
    Ok(!viewer.is_developer().await?)
}

pub async fn staff(viewer: &User) -> laravel::Result<Vec<User>> {
    let show_developers = !hides_developers(viewer).await?;
    let roles: Vec<i64> = Role::query()
        .get()
        .await?
        .into_iter()
        .filter(|role| role.can_access_admin() && (show_developers || !role.is_developer()))
        .map(|role| role.id)
        .collect();

    User::query()
        .filter(User::role_id.is_in(roles))
        .order_by(User::name.asc())
        .get()
        .await
}

pub async fn search(viewer: &User, filters: &Filters) -> laravel::Result<Value> {
    let mut query = Activity::query();

    if let Some(area) = ActivityArea::parse(&filters.area) {
        query = query.filter(Activity::event.is_in(area.events()));
    } else if filters.area != WITH_SIGN_INS {
        query = query.filter(Activity::event.is_not_in(ROUTINE_SIGN_INS));
    }
    if let Ok(person) = filters.person.parse::<i64>() {
        query = query.filter(Activity::user_id.eq(person) | Activity::impersonator_id.eq(person));
    }
    let search = filters.search.trim();
    if !search.is_empty() {
        let hidden = if hides_developers(viewer).await? {
            UserGuard::developer_ids().await?
        } else {
            Vec::new()
        };

        query = query.filter(every_word(search, |word| {
            let pattern = format!("%{word}%");
            let mut people = User::query().filter(User::name.like(pattern.clone()));
            if !hidden.is_empty() {
                people = people.filter(User::id.is_not_in(hidden.clone()));
            }

            Activity::subject_label.like(pattern) | Activity::user_id.is_in(people.select_column(User::id))
        }));
    }

    let page = query
        .order_by(Activity::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let rows = rows(viewer, page.items()).await?;
    let mut value = serde_json::to_value(page.map(|activity| activity.id))?;
    value["data"] = serde_json::to_value(rows)?;

    Ok(value)
}

async fn names(viewer: &User, activities: &[Activity]) -> laravel::Result<BTreeMap<i64, String>> {
    let ids: Vec<i64> = activities
        .iter()
        .flat_map(|activity| [activity.user_id, activity.impersonator_id])
        .flatten()
        .collect();
    let mut names = BTreeMap::new();

    if ids.is_empty() {
        return Ok(names);
    }

    for user in User::query().filter(User::id.is_in(ids)).get().await? {
        names.insert(user.id, user.visible_name(Some(viewer)).await?);
    }

    Ok(names)
}

pub async fn rows(viewer: &User, activities: &[Activity]) -> laravel::Result<Vec<ActivityRow>> {
    let names = names(viewer, activities).await?;
    let deleted = localization::t("Deleted user").await;
    let user_subjects: Vec<i64> = activities
        .iter()
        .filter(|activity| activity.subject_type.as_deref() == Some("user"))
        .filter_map(|activity| activity.subject_id)
        .collect();
    let subject_users: Vec<i64> = if user_subjects.is_empty() {
        Vec::new()
    } else {
        User::query()
            .filter(User::id.is_in(user_subjects))
            .get()
            .await?
            .into_iter()
            .map(|user| user.id)
            .collect()
    };
    let category_subjects: Vec<i64> = activities
        .iter()
        .filter(|activity| activity.subject_type.as_deref() == Some("category"))
        .filter_map(|activity| activity.subject_id)
        .collect();
    let subject_categories: Vec<i64> = if category_subjects.is_empty() {
        Vec::new()
    } else {
        Category::query()
            .filter(Category::id.is_in(category_subjects))
            .get()
            .await?
            .into_iter()
            .map(|category| category.id)
            .collect()
    };
    let booking_subjects: Vec<i64> = activities
        .iter()
        .filter(|activity| activity.subject_type.as_deref() == Some("booking"))
        .filter_map(|activity| activity.subject_id)
        .collect();
    let subject_bookings: Vec<i64> = if booking_subjects.is_empty() {
        Vec::new()
    } else {
        Booking::query()
            .filter(Booking::id.is_in(booking_subjects))
            .get()
            .await?
            .into_iter()
            .map(|booking| booking.id)
            .collect()
    };
    let order_subjects: Vec<i64> = activities
        .iter()
        .filter(|activity| activity.subject_type.as_deref() == Some("order"))
        .filter_map(|activity| activity.subject_id)
        .collect();
    let subject_orders: Vec<i64> = if order_subjects.is_empty() {
        Vec::new()
    } else {
        Order::query()
            .filter(Order::id.is_in(order_subjects))
            .get()
            .await?
            .into_iter()
            .map(|order| order.id)
            .collect()
    };
    let content = live_content(activities).await?;
    let mut rows = Vec::with_capacity(activities.len());

    for activity in activities {
        let event = ActivityEvent::parse(&activity.event);
        let name_of = |id: i64| names.get(&id).cloned().unwrap_or_else(|| deleted.clone());
        let actor = match (activity.impersonator_id, activity.user_id) {
            (Some(impersonator), _) => name_of(impersonator),
            (None, Some(user)) => name_of(user),
            (None, None) if activity.source == "editor" => localization::t("Someone").await,
            (None, None) => localization::t(source_label(&activity.source)).await,
        };

        rows.push(ActivityRow {
            id: activity.id,
            event: activity.event.clone(),
            label: match event {
                Some(event) => {
                    let label = localization::t(event.label()).await;
                    match content.item_name(activity) {
                        Some(name) => label.replace("record", name),
                        None => label,
                    }
                }
                None => activity.event.clone(),
            },
            area: event.map(|event| event.area().value()),
            icon: event.map(|event| event.area().icon()),
            actor,
            acting_as: activity
                .impersonator_id
                .map(|_| activity.user_id.map_or_else(|| deleted.clone(), name_of)),
            via_assistant: activity.source == "assistant" && activity.user_id.is_some_and(|id| names.contains_key(&id)),
            subject: activity.subject_label.clone(),
            subject_type: activity.subject_type.clone(),
            subject_id: activity.subject_id,
            subject_url: subject_url(
                activity,
                &subject_users,
                &subject_categories,
                &subject_bookings,
                &subject_orders,
                &content,
            ),
            details: details(event, activity.properties.as_ref()).await,
            ip: activity.ip.clone(),
            created_at: activity.created_at.to_string(),
            when: viewer_clock::shown(activity.created_at),
        });
    }

    Ok(rows)
}

#[derive(Default)]
struct LiveContent {
    pages: Vec<i64>,
    records: HashMap<i64, String>,
    item_names: HashMap<String, String>,
    record_types: Vec<i64>,
    submissions: Vec<i64>,
}

impl LiveContent {
    fn item_name(&self, activity: &Activity) -> Option<&String> {
        if activity.subject_type.as_deref() != Some("record") {
            return None;
        }

        let key = activity
            .subject_id
            .and_then(|id| self.records.get(&id).map(String::as_str))
            .or_else(|| activity.properties.as_ref()?.get("type")?.as_str())?;

        self.item_names.get(key)
    }
}

async fn live_content(activities: &[Activity]) -> laravel::Result<LiveContent> {
    let ids_of = |kind: &str| -> Vec<i64> {
        activities
            .iter()
            .filter(|activity| activity.subject_type.as_deref() == Some(kind))
            .filter_map(|activity| activity.subject_id)
            .collect()
    };
    let mut live = LiveContent::default();

    let pages = ids_of("page");
    if !pages.is_empty() {
        live.pages = Page::query()
            .filter(Page::id.is_in(pages))
            .get()
            .await?
            .into_iter()
            .map(|page| page.id)
            .collect();
    }

    let records = ids_of("record");
    if !records.is_empty() {
        let found = Record::query().filter(Record::id.is_in(records)).get().await?;
        let mut keys: HashMap<i64, String> = HashMap::new();
        for record_type in RecordType::query().get().await? {
            live.item_names
                .insert(record_type.key.clone(), record_type.item_name().await?);
            keys.insert(record_type.id, record_type.key);
        }
        live.records = found
            .into_iter()
            .filter_map(|record| keys.get(&record.record_type_id).map(|key| (record.id, key.clone())))
            .collect();
    }

    let record_types = ids_of("record_type");
    if !record_types.is_empty() {
        live.record_types = RecordType::query()
            .filter(RecordType::id.is_in(record_types))
            .get()
            .await?
            .into_iter()
            .map(|record_type| record_type.id)
            .collect();
    }

    let submissions = ids_of("submission");
    if !submissions.is_empty() {
        live.submissions = Submission::query()
            .filter(Submission::id.is_in(submissions))
            .get()
            .await?
            .into_iter()
            .map(|submission| submission.id)
            .collect();
    }

    Ok(live)
}

fn subject_url(
    activity: &Activity,
    users: &[i64],
    categories: &[i64],
    bookings: &[i64],
    orders: &[i64],
    content: &LiveContent,
) -> Option<String> {
    let id = activity.subject_id?;

    match activity.subject_type.as_deref() {
        Some("page") if content.pages.contains(&id) => Some(format!("/admin/pages/{id}/edit")),
        Some("record") => content
            .records
            .get(&id)
            .map(|key| format!("/admin/records/{key}/{id}/edit")),
        Some("record_type") if content.record_types.contains(&id) => Some("/admin/settings/content-types".to_owned()),
        Some("submission") if content.submissions.contains(&id) => Some(format!("/admin/inbox/{id}")),
        Some("user") if users.contains(&id) => Some(format!("/admin/users/{id}/edit")),
        Some("category") if categories.contains(&id) => Some(format!("/admin/categories/{id}/edit")),
        Some("booking") if bookings.contains(&id) => Some(format!("/admin/bookings/{id}")),
        Some("order") if orders.contains(&id) => Some(format!("/admin/orders/{id}")),
        Some("role") => Some("/admin/settings/roles".to_owned()),
        Some("redirect") => activity
            .subject_label
            .as_deref()
            .map(|from| format!("/admin/redirects?q={}", redirects::raw_encode(from))),
        _ => None,
    }
}

fn source_label(source: &str) -> &'static str {
    match source {
        "assistant" => "AI assistant",
        "agent" => "AI agent",
        "system" => "System",
        _ => "Editor",
    }
}

async fn details(event: Option<ActivityEvent>, properties: Option<&Value>) -> Option<String> {
    let empty = json!({});
    let properties = properties.unwrap_or(&empty);
    let text = |key: &str| properties.get(key).and_then(Value::as_str).map(str::to_owned);
    let number = |key: &str| {
        properties
            .get(key)
            .and_then(Value::as_i64)
            .unwrap_or_default()
            .to_string()
    };
    let no_role = localization::t("No role").await;

    match event? {
        ActivityEvent::SettingsUpdated => Some(
            properties
                .get("keys")
                .and_then(Value::as_array)
                .map(|keys| {
                    keys.iter()
                        .filter_map(Value::as_str)
                        .map(|key| key.headline())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default(),
        ),
        ActivityEvent::UserRoleChanged => Some(
            localization::t(":from → :to")
                .await
                .replace(":from", &text("from").unwrap_or_else(|| no_role.clone()))
                .replace(":to", &text("to").unwrap_or(no_role)),
        ),
        ActivityEvent::UserInvited => Some(
            localization::t("As :role")
                .await
                .replace(":role", &text("role").unwrap_or(no_role)),
        ),
        ActivityEvent::RedirectsImported => Some(
            localization::t(":added added, :updated updated")
                .await
                .replace(":added", &number("added"))
                .replace(":updated", &number("updated")),
        ),
        ActivityEvent::BackupFailed => text("reason").map(|reason| reason.limit(120)),
        ActivityEvent::OrderRefunded => {
            let currency = match text("currency") {
                Some(currency) => currency,
                None => SiteSettings::current().await.ok()?.currency().await.ok()?,
            };
            Some(shop::format_minor(
                properties.get("amount").and_then(Value::as_i64).unwrap_or_default(),
                &currency,
            ))
        }
        _ => None,
    }
}
