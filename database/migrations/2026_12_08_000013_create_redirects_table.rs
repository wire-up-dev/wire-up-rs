use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("redirects", |table| {
            table.id();
            table.string("from").length(500).unique();
            table.string("to").length(2048);
            table.small_integer("status_code").unsigned().default(301);
            table.string("origin").length(20).default("manual");
            table.integer("hits").unsigned().default(0);
            table.timestamp("last_hit_at").nullable();
            table.timestamps();
        })
        .await
}
