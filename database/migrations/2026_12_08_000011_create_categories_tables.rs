use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("categories", |table| {
            table.id();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("categorizables", |table| {
            table.foreign_id("category_id").constrained().cascade_on_delete();
            table.morphs("categorizable");

            table
                .unique(["category_id", "categorizable_id", "categorizable_type"])
                .name("categorizables_unique");
        })
        .await
}
