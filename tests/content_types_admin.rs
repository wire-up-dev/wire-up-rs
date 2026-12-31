use app::localization;
use app::models::{Activity, FieldType, Locale, Media, Mediable, Record, RecordType, Redirect, Role, Slug, User};
use app::services::record_type_presets::{self as presets, label_in};
use app::services::record_types;
use laravel::db::Json;
use laravel::model::{MorphType, create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn user_with_abilities(abilities: &[&str]) -> User {
    let abilities: Vec<String> = abilities.iter().map(|ability| (*ability).to_owned()).collect();
    let role = Role::factory()
        .state(move |role, _| role.abilities(Json(abilities.clone())))
        .create()
        .await
        .unwrap();

    create!(User::factory().role(&role) {}).await.unwrap()
}

fn field(key: &str, kind: &str, label: &str) -> Value {
    json!({
        "key": key,
        "type": kind,
        "label": label,
        "required": false,
        "translatable": true,
        "column": false,
        "sortable": false,
        "searchable": false,
        "filterable": false,
        "help": "",
        "options": "",
        "prefills": null,
        "record_type": "",
        "multiple": false,
        "placement": "sidebar",
    })
}

fn kind(id: Option<i64>, key: &str, name: &str, prefix: &str, fields: Vec<Value>) -> Value {
    json!({
        "id": id,
        "key": key,
        "name": name,
        "translations": {},
        "slug_prefix": prefix,
        "icon": "rectangle-stack",
        "breadcrumbs": false,
        "has_detail_page": true,
        "has_index_page": false,
        "sellable": false,
        "bookable": false,
        "admin_only": false,
        "fields": fields,
    })
}

async fn types() -> Vec<RecordType> {
    RecordType::query()
        .order_by(RecordType::position.asc())
        .get()
        .await
        .unwrap()
}

#[laravel::test]
async fn the_content_types_page_lists_types_usage_and_presets(app: Application) {
    let viewer = user_with_abilities(&["settings.view"]).await;
    let outsider = user_with_abilities(&["pages.view"]).await;
    let services = RecordType::factory()
        .state(|record_type, _| record_type.key("service").name("Services"))
        .create()
        .await
        .unwrap();
    RecordType::factory()
        .state(|record_type, _| {
            record_type.name("Staff").fields(Some(json!([
                { "key": "offers", "type": "relationship", "label": { "en": "Offers" }, "record_type": "service" }
            ])))
        })
        .create()
        .await
        .unwrap();
    create!(Record::factory() { record_type_id: services.id })
        .await
        .unwrap();

    app.get("/admin/settings/content-types")
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    app.get("/admin/settings/content-types")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/ContentTypes")
        .has_count("types", 2)
        .equals("types.0.name", "Services")
        .equals("types.0.record_count", 1)
        .equals("types.0.linked_from", json!(["Staff → Offers"]))
        .equals("types.1.fields.0.label", "Offers")
        .equals("types.1.fields.0.placement", "main")
        .has_count("presets", 7)
        .equals("presets.0.key", "product")
        .equals("can_edit", false);

    app.put("/admin/settings/content-types")
        .acting_as(&viewer)
        .json(json!({ "types": [] }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/settings/content-types/{}", services.id))
        .acting_as(&viewer)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn editors_save_content_types_with_friendly_errors(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let manager = Role::query().filter(Role::key.eq("editor")).first().await.unwrap();

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .from("/admin/settings/content-types")
        .json(json!({ "types": [
            kind(None, "", "", "admin", vec![field("title", "text", "Title")]),
            kind(None, "", "Things", "Bad Prefix", vec![
                field("a", "text", ""),
                field("a", "nope", "Second"),
                field("link", "relationship", "Link"),
            ]),
        ] }))
        .await
        .assert_invalid_messages(&[
            ("types.0.name", "Enter a name."),
            ("types.0.slug_prefix", "That web address is reserved. Choose another."),
            ("types.0.fields.0.key", "That field key is reserved. Choose another."),
            (
                "types.1.slug_prefix",
                "Use lowercase letters, numbers and hyphens only.",
            ),
            ("types.1.fields.0.key", "Each field needs a unique key."),
            ("types.1.fields.0.label", "Enter a label for field 1."),
            ("types.1.fields.1.type", "Choose a type."),
            (
                "types.1.fields.2.record_type",
                "Choose which content type this field links to.",
            ),
        ]);

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .from("/admin/settings/content-types")
        .json(json!({ "types": [
            kind(None, "", "Case studies", "work", vec![]),
            kind(None, "", "Portfolio", "work", vec![]),
        ] }))
        .await
        .assert_invalid_messages(&[
            ("types.0.slug_prefix", "Each content type needs its own web address."),
            ("types.1.slug_prefix", "Each content type needs its own web address."),
        ]);
    assert!(types().await.is_empty());

    let mut product = kind(
        None,
        "product",
        "Products",
        "products",
        vec![field("sku", "text", "SKU")],
    );
    product["sellable"] = json!(true);
    product["translations"] = json!({ "fr": "Produits" });
    let mut studies = kind(
        None,
        "",
        "Case studies",
        "work",
        vec![field("client", "text", "Client")],
    );
    studies["admin_only"] = json!(true);
    studies["breadcrumbs"] = json!(true);

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .from("/admin/settings/content-types")
        .json(json!({ "types": [studies, product] }))
        .await
        .assert_redirect_to("/admin/settings/content-types")
        .assert_session_present("toast");

    let saved = types().await;
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0].key, "case_studies");
    assert!(saved[0].admin_only);
    assert!(!saved[0].breadcrumbs);
    assert!(!saved[0].has_detail_page);
    assert_eq!(saved[1].key, "product");
    assert!(saved[1].sellable);
    let keys: Vec<String> = saved[1]
        .field_list()
        .iter()
        .map(|field| field["key"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(keys, ["sku", "current_price", "billing", "shippable"]);
    assert_eq!(saved[1].field_list()[0]["label"], json!({ "en": "SKU" }));
    assert_eq!(saved[1].field_list()[1]["label"], json!({ "en": "Price" }));
    assert_eq!(
        record_types::name_translations(saved[1].id).await.unwrap().get("fr"),
        Some(&"Produits".to_owned())
    );
    let manager = Role::find(manager.unwrap().id).await.unwrap().unwrap();
    assert!(
        manager
            .abilities
            .0
            .iter()
            .any(|ability| ability == "records.product.view")
    );
    assert_eq!(
        Activity::query()
            .filter(Activity::event.eq("record_type.created"))
            .count()
            .await
            .unwrap(),
        2
    );
}

#[laravel::test]
async fn a_content_type_name_is_used_once_but_older_repeats_can_still_be_saved(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let save = async |types: Vec<Value>| {
        app.put("/admin/settings/content-types")
            .acting_as(&editor)
            .from("/admin/settings/content-types")
            .json(json!({ "types": types }))
            .await
    };
    let products =
        RecordType::factory().state(|kind, _| kind.name("Products".to_owned()).slug_prefix("shop".to_owned()));
    let first = products.create().await.unwrap();
    let kept = kind(Some(first.id), &first.key, "Products", "shop", vec![]);

    save(vec![
        kept.clone(),
        kind(None, "", " products ", "products", vec![]),
        kind(None, "", "Events", "events", vec![]),
        kind(None, "", "Events", "happenings", vec![]),
    ])
    .await
    .assert_invalid_messages(&[
        ("types.1.name", "You already have a content type called “products”."),
        ("types.3.name", "You already have a content type called “Events”."),
    ]);
    save(vec![kind(None, "", "Products", "products", vec![])])
        .await
        .assert_invalid_messages(&[("types.0.name", "You already have a content type called “Products”.")]);
    assert_eq!(types().await.len(), 1);

    let mut second = RecordType::factory().create().await.unwrap();
    update!(second {
        name: "Products".to_owned(),
        slug_prefix: "goods".to_owned()
    })
    .await
    .unwrap();
    let repeat = |name: &str| kind(Some(second.id), &second.key, name, "goods", vec![]);
    save(vec![kept.clone(), repeat("Products")])
        .await
        .assert_session_present("toast");
    save(vec![kept, repeat("Goods")]).await.assert_session_present("toast");
    save(vec![repeat("Products")])
        .await
        .assert_invalid_messages(&[("types.0.name", "You already have a content type called “Products”.")]);
}

#[laravel::test]
async fn renaming_a_prefix_moves_record_addresses(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let projects = RecordType::factory()
        .state(|record_type, _| record_type.key("project").name("Projects").slug_prefix("projects"))
        .create()
        .await
        .unwrap();
    let record = create!(Record::factory() { record_type_id: projects.id })
        .await
        .unwrap();
    let slug = create!(Slug {
        slug: "alpha",
        base_path: "projects",
        locale: "en",
        sluggable_type: MorphType::of::<Record>(),
        sluggable_id: record.id,
    })
    .await
    .unwrap();

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .json(json!({ "types": [kind(Some(projects.id), "project", "Work", "work", vec![])] }))
        .await
        .assert_redirect();

    let moved = Slug::find(slug.id).await.unwrap().unwrap();
    assert_eq!(moved.base_path, "work");
    assert!(
        Redirect::query()
            .filter(Redirect::from.eq("/projects/*"))
            .exists()
            .await
            .unwrap()
    );
    let updated = RecordType::find(projects.id).await.unwrap().unwrap();
    assert_eq!(updated.name, "Work");
    assert_eq!(updated.key, "project");
}

#[laravel::test]
async fn types_in_use_cannot_be_deleted(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let used = RecordType::factory()
        .state(|record_type, _| record_type.key("event"))
        .create()
        .await
        .unwrap();
    let unused = RecordType::factory()
        .state(|record_type, _| record_type.key("job"))
        .create()
        .await
        .unwrap();
    create!(Record::factory() { record_type_id: used.id }).await.unwrap();
    record_types::sync_name_translations(unused.id, &[("fr".to_owned(), "Emplois".to_owned())].into())
        .await
        .unwrap();
    let role = Role::factory()
        .state(|role, _| {
            role.abilities(Json(vec![
                "records.job.view".to_owned(),
                "records.event.view".to_owned(),
            ]))
        })
        .create()
        .await
        .unwrap();

    app.delete(format!("/admin/settings/content-types/{}", used.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(RecordType::find(used.id).await.unwrap().is_some());

    app.delete(format!("/admin/settings/content-types/{}", unused.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(RecordType::find(unused.id).await.unwrap().is_none());
    assert!(record_types::name_translations(unused.id).await.unwrap().is_empty());
    assert_eq!(
        Role::find(role.id).await.unwrap().unwrap().abilities.0,
        ["records.event.view"]
    );
}

#[test]
fn preset_fields_take_object_overrides_and_labels_fall_back() {
    let plain = presets::field("notes", FieldType::Text, "Notes", json!(null));
    assert_eq!(plain["label"], json!({ "en": "Notes" }));
    assert_eq!(plain["placement"], "sidebar");

    assert_eq!(label_in(&json!({ "label": { "fr": "Lieu" } }), "en"), "Lieu");
    assert_eq!(label_in(&json!({ "label": "Venue" }), "en"), "Venue");
    assert_eq!(label_in(&json!({ "key": "venue" }), "en"), "");
}

async fn record_type_events(event: &str) -> u64 {
    Activity::query()
        .filter(Activity::event.eq(event))
        .count()
        .await
        .unwrap()
}

#[laravel::test]
async fn saving_content_types_again_logs_only_real_changes(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let events = RecordType::factory()
        .state(|record_type, _| record_type.key("events").name("Events").slug_prefix("events"))
        .create()
        .await
        .unwrap();
    let fair = create!(Record::factory() { record_type_id: events.id }).await.unwrap();
    let brochure = Media::factory()
        .state(|media, _| {
            media
                .r#type("document")
                .source("media/content-types-brochure.pdf".to_owned())
        })
        .create()
        .await
        .unwrap();
    Mediable::factory()
        .for_(Mediable::mediable, &fair)
        .for_(Mediable::media, &brochure)
        .state(|item, _| item.role("files").locale("en"))
        .create()
        .await
        .unwrap();
    let save = async |types: Vec<Value>| {
        app.put("/admin/settings/content-types")
            .acting_as(&editor)
            .from("/admin/settings/content-types")
            .json(json!({ "types": types }))
            .await
            .assert_redirect_to("/admin/settings/content-types");
    };

    let mut happenings = kind(None, "", "Events!", "happenings", vec![]);
    happenings["translations"] = json!({ "fr": "Événements" });
    let mut sessions = kind(None, "", "Sessions", "sessions", vec![]);
    sessions["bookable"] = json!(true);
    save(vec![happenings.clone(), sessions.clone()]).await;

    let created = types().await;
    let (happening_type, session_type) = (&created[1], &created[2]);
    assert_eq!(happening_type.key, "events_1");
    assert!(session_type.bookable && !session_type.sellable);
    assert!(session_type.field_by_key("duration_minutes").is_some());
    assert_eq!(record_type_events("record_type.created").await, 2);

    happenings["id"] = json!(happening_type.id);
    happenings["translations"] = json!({ "fr": "" });
    sessions["id"] = json!(session_type.id);
    save(vec![sessions.clone(), happenings.clone()]).await;
    save(vec![sessions.clone(), happenings.clone()]).await;

    let moved = types().await;
    assert_eq!((moved[1].id, moved[2].id), (session_type.id, happening_type.id));
    assert!(
        record_types::name_translations(happening_type.id)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(record_type_events("record_type.updated").await, 0);

    let mut private = kind(Some(events.id), "events", "Events", "events", vec![]);
    private["admin_only"] = json!(true);
    save(vec![private]).await;

    assert!(RecordType::find(events.id).await.unwrap().unwrap().admin_only);
    assert!(Media::find(brochure.id).await.unwrap().unwrap().is_private);
    assert_eq!(record_type_events("record_type.updated").await, 1);
}

#[laravel::test]
async fn every_content_type_and_field_value_is_checked(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    RecordType::factory()
        .state(|record_type, _| record_type.key("project").slug_prefix("work"))
        .create()
        .await
        .unwrap();
    let mut long_name = kind(None, "", &"N".repeat(256), "", vec![]);
    long_name["translations"] = json!({ "fr": "F".repeat(256) });
    let mut bad_field = field("Bad Key", "text", &"L".repeat(256));
    bad_field["help"] = json!("h".repeat(501));
    bad_field["record_type"] = json!("ghost");
    bad_field["placement"] = json!("floating");

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .json(json!({ "types": [
            long_name,
            kind(None, "", "Long prefix", &"p".repeat(256), vec![]),
            kind(None, "", "Taken", "work", vec![field("", "text", "Unnamed"), bad_field]),
        ] }))
        .await
        .assert_invalid_messages(&[
            ("types.0.name", "Use 255 characters or fewer."),
            ("types.0.translations.fr", "Use 255 characters or fewer."),
            ("types.0.slug_prefix", "Enter a web address."),
            ("types.1.slug_prefix", "Use 255 characters or fewer."),
            ("types.2.slug_prefix", "That web address is already in use."),
            ("types.2.fields.0.key", "Enter a key for “Unnamed”."),
            (
                "types.2.fields.1.key",
                "Field keys must start with a letter and use lowercase letters, numbers and underscores.",
            ),
            ("types.2.fields.1.label", "Use 255 characters or fewer."),
            ("types.2.fields.1.help", "Use 500 characters or fewer."),
            (
                "types.2.fields.1.record_type",
                "Choose a saved content type to link to.",
            ),
            ("types.2.fields.1.placement", "Choose an option from the list."),
        ]);
    assert_eq!(types().await.len(), 1);
}

#[laravel::test]
async fn link_fields_and_loosely_typed_flags_are_stored(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let mut link = field("offers", "relationship", "Offers");
    link["record_type"] = json!("service");
    link["multiple"] = json!("true");
    link["required"] = json!(1);
    let mut choice = field("size", "select", "Size");
    choice["options"] = json!("Small\n\n Large \n");
    choice["column"] = json!("1");
    let mut services = kind(None, "service", "Services", "services", vec![]);
    services.as_object_mut().unwrap().remove("translations");

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .json(json!({ "types": [
            services,
            kind(None, "", "Packages", "packages", vec![link, choice]),
        ] }))
        .await
        .assert_redirect();

    let fields = types().await[1].field_list();
    assert_eq!(fields[0]["record_type"], "service");
    assert_eq!(fields[0]["multiple"], true);
    assert_eq!(fields[0]["required"], true);
    assert_eq!(fields[1]["options"], json!(["Small", "Large"]));
    assert_eq!(fields[1]["column"], true);
    assert!(fields[1].get("record_type").is_none());
}

#[laravel::test]
async fn other_active_languages_are_offered_for_type_names(app: Application) {
    let viewer = user_with_abilities(&["settings.view"]).await;
    update!(Locale::query().filter(Locale::code.eq("fr")) { active: true })
        .await
        .unwrap();
    localization::flush_locales().await;

    app.get("/admin/settings/content-types")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("extra_locales", json!([{ "code": "fr", "name": "French" }]));
}

#[laravel::test]
async fn bookings_and_selling_stay_apart_and_field_placements_are_saved(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let mut both = kind(None, "class", "Classes", "classes", vec![]);
    both["sellable"] = json!(true);
    both["bookable"] = json!(true);
    let mut hidden = kind(None, "room", "Rooms", "rooms", vec![]);
    hidden["admin_only"] = json!(true);
    hidden["bookable"] = json!(true);
    let mut story = field("story", "rich-text", "Story");
    story["placement"] = json!("main");
    let notes = kind(
        None,
        "note",
        "Notes",
        "notes",
        vec![field("byline", "text", "Byline"), story],
    );

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .json(json!({ "types": [both, hidden, notes] }))
        .await
        .assert_redirect();

    let saved = types().await;
    assert!(saved[0].bookable && !saved[0].sellable);
    let keys: Vec<String> = saved[0].field_list().iter().map(app::models::field_key).collect();
    for key in [
        "duration_minutes",
        "charge_when_booking",
        "booking_location",
        "current_price",
    ] {
        assert!(keys.contains(&key.to_owned()), "{key} in {keys:?}");
    }
    assert!(saved[1].admin_only && !saved[1].bookable);
    let fields = saved[2].field_list();
    assert_eq!(fields[0]["placement"], "sidebar");
    assert_eq!(fields[1]["placement"], "main");
}

#[laravel::test]
async fn stored_fields_show_where_they_sit_and_new_rich_text_goes_in_the_main_column(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    RecordType::factory()
        .state(|record_type, _| {
            record_type.key("pc_builds").fields(Some(json!([
                { "key": "heading", "type": "text", "label": { "en": "Title" } },
                { "key": "cpu", "type": "text", "label": { "en": "CPU" } },
            ])))
        })
        .create()
        .await
        .unwrap();

    app.get("/admin/settings/content-types")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("types.0.fields.0.placement", "main")
        .equals("types.0.fields.1.placement", "hidden")
        .satisfies::<Vec<Value>>("field_types", |kinds| {
            kinds
                .iter()
                .any(|kind| kind["value"] == "rich-text" && kind["placement"] == "main")
        });
}

#[laravel::test]
async fn tags_and_multi_select_fields_are_never_saved_as_translatable(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let mut choices = field("colors", "multi-select", "Colors");
    choices["options"] = json!("Red\nBlue");
    let fields = vec![field("tags", "tags", "Tags"), choices];

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .json(json!({ "types": [kind(None, "shirt", "Shirts", "shirts", fields)] }))
        .await
        .assert_redirect();

    let stored = types().await[0].field_list();
    assert_eq!(stored[0]["translatable"], false);
    assert_eq!(stored[1]["translatable"], false);
}

#[laravel::test]
async fn hidden_types_are_saved_and_never_sell(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let mut internal = kind(None, "stock_note", "Stock notes", "stock-notes", vec![]);
    internal["admin_only"] = json!(true);
    internal["sellable"] = json!(true);

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .json(json!({ "types": [internal] }))
        .await
        .assert_redirect();

    let saved = &types().await[0];
    assert!(saved.admin_only && !saved.sellable);
}

#[laravel::test]
async fn a_type_other_types_link_to_is_kept_but_one_that_only_links_to_itself_can_go(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let services = RecordType::factory()
        .state(|record_type, _| record_type.key("services"))
        .create()
        .await
        .unwrap();
    RecordType::factory()
        .state(|record_type, _| {
            record_type.key("staff").fields(Some(json!([
                { "key": "offers", "type": "relationship", "label": { "en": "Offers" }, "record_type": "services" },
            ])))
        })
        .create()
        .await
        .unwrap();
    let topics = RecordType::factory()
        .state(|record_type, _| {
            record_type.key("topics").fields(Some(json!([
                { "key": "related", "type": "relationship", "label": { "en": "Related" }, "record_type": "topics" },
            ])))
        })
        .create()
        .await
        .unwrap();

    app.delete(format!("/admin/settings/content-types/{}", services.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(RecordType::find(services.id).await.unwrap().is_some());

    app.delete(format!("/admin/settings/content-types/{}", topics.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(RecordType::find(topics.id).await.unwrap().is_none());
}

#[laravel::test]
async fn a_new_type_takes_back_the_redirects_on_its_prefix(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    for (from, to) in [("/stories/*", "/news/*"), ("/stories", "/news"), ("/blog", "/news")] {
        create!(Redirect {
            from: from,
            to: to,
            status_code: 301u16
        })
        .await
        .unwrap();
    }

    app.put("/admin/settings/content-types")
        .acting_as(&editor)
        .json(json!({ "types": [kind(None, "story", "Stories", "stories", vec![])] }))
        .await
        .assert_redirect();

    let left: Vec<String> = Redirect::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .map(|redirect| redirect.from)
        .collect();
    assert_eq!(left, ["/blog"]);
}

#[test]
fn the_product_preset_sells_with_its_shop_fields() {
    let product = presets::all()
        .into_iter()
        .find(|preset| preset.key == "product")
        .unwrap();
    let keys: Vec<&str> = product
        .fields
        .iter()
        .filter_map(|field| field["key"].as_str())
        .collect();

    assert!(product.sellable);
    for key in ["current_price", presets::BILLING_FIELD, presets::SHIPPABLE_FIELD] {
        assert!(keys.contains(&key), "{key}");
    }
}

#[laravel::test]
async fn a_new_web_address_says_how_many_redirects_were_added(app: Application) {
    let editor = user_with_abilities(&["settings.view", "settings.edit"]).await;
    let stored = RecordType::factory()
        .state(|record_type, _| {
            record_type
                .key("project")
                .name("Projects")
                .slug_prefix("projects")
                .has_detail_page(true)
        })
        .create()
        .await
        .unwrap();
    let save = async |prefix: &str, listed: bool| {
        let mut moved = kind(Some(stored.id), "project", "Projects", prefix, vec![]);
        moved["has_index_page"] = json!(listed);

        app.put("/admin/settings/content-types")
            .acting_as(&editor)
            .json(json!({ "types": [moved] }))
            .await
            .session("toast")
            .unwrap()["text"]
            .clone()
    };

    assert_eq!(
        save("work", false).await,
        "Settings saved. 1 redirect was added, so the old address keeps working."
    );
    assert_eq!(save("work", true).await, "Settings saved.");
    assert_eq!(
        save("portfolio", true).await,
        "Settings saved. 2 redirects were added, so the old addresses keep working."
    );
}
