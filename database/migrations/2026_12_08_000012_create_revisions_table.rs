use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("revisions", |table| {
            table.id();
            table.string("revisionable_type");
            table.big_integer("revisionable_id").unsigned();
            table.foreign_id("user_id").nullable().index().constrained().null_on_delete();
            table.string("source").length(20);
            table.string("hash").length(64);
            table.json("content");
            table.timestamp("created_at").nullable();

            table.index(["revisionable_type", "revisionable_id", "id"]);
        })
        .await
}
