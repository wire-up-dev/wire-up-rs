use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pages", |table| {
            table.id();
            table.json("metadata").nullable();
            table.string("status").default("draft");
            table.timestamp("published_at").nullable();
            table.foreign_id("created_by").nullable().index().references("users").null_on_delete();
            table.foreign_id("updated_by").nullable().index().references("users").null_on_delete();
            table.timestamps();

            table.index(["status", "published_at"]);
        })
        .await
}
