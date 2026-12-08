use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("record_types", |table| {
            table.id();
            table.string("key").unique();
            table.string("slug_prefix").unique();
            table.string("icon").default("rectangle-stack");
            table.string("name");
            table.json("fields").nullable();
            table.boolean("breadcrumbs").default(false);
            table.boolean("has_detail_page").default(true);
            table.boolean("has_index_page").default(false);
            table.boolean("sellable").default(false);
            table.boolean("bookable").default(false);
            table.boolean("admin_only").default(false);
            table.integer("position").unsigned().default(0);
            table.timestamps();
        })
        .await
}
