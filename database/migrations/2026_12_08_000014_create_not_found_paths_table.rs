use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("not_found_paths", |table| {
            table.id();
            table.string("path").length(500).unique();
            table.integer("hits").unsigned().default(1);
            table.string("referrer").length(500).nullable();
            table.timestamp("last_seen_at").index();
        })
        .await
}
