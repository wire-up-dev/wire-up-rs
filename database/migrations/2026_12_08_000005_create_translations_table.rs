use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("translations", |table| {
            table.id();
            table.string("key");
            table.long_text("body").nullable();
            table.string("locale").length(6);
            table.morphs("translatable");
            table.timestamps();

            table.foreign(["locale"]).references("locales", ["code"]).restrict_on_delete();
            table
                .unique(["locale", "key", "translatable_type", "translatable_id"])
                .name("translation");
        })
        .await
}
