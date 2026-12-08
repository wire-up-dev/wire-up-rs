use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("slugs", |table| {
            table.id();
            table.string("slug");
            table.string("base_path").default("");
            table.string("locale").length(6);
            table.morphs("sluggable");
            table.timestamps();

            table.foreign(["locale"]).references("locales", ["code"]).restrict_on_delete();
            table.unique(["base_path", "slug", "locale"]).name("slugs_unique");
            table
                .unique(["sluggable_type", "sluggable_id", "locale"])
                .name("slugs_sluggable_locale_unique");
        })
        .await
}
