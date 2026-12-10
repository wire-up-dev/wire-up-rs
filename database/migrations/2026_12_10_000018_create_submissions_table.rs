use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submissions", |table| {
            table.id();
            table.foreign_id("page_id").nullable().index().constrained().null_on_delete();
            table.foreign_id("block_id").nullable().index().constrained().null_on_delete();
            table.string("type").index();
            table.string("form_name").nullable();
            table.string("name").nullable();
            table.string("email").nullable();
            table.string("phone").nullable();
            table.string("subject").nullable();
            table.text("message").nullable();
            table.json("metadata").nullable();
            table.string("ip").length(45).nullable();
            table.string("locale").nullable();
            table.string("country").length(2).nullable();
            table.timestamp("read_at").nullable().index();
            table.timestamps();
        })
        .await
}
