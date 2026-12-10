use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("error_logs", |table| {
            table.id();
            table.string("fingerprint").length(64).unique();
            table.string("type");
            table.text("message");
            table.string("file");
            table.integer("line").unsigned();
            table.text("address").nullable();
            table.big_integer("user_id").unsigned().nullable();
            table.json("trace");
            table.json("context");
            table.integer("occurrences").unsigned().default(1);
            table.timestamp("last_seen_at").index();
            table.timestamp("resolved_at").nullable().index();
            table.big_integer("resolved_by").unsigned().nullable();
            table.timestamps();
        })
        .await
}
