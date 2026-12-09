use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("access_tokens", |table| {
            table.id();
            table.foreign_id("user_id").index().constrained().cascade_on_delete();
            table.string("name");
            table.char("token_hash").length(64).unique();
            table.string("access").length(16);
            table.timestamp("expires_at");
            table.timestamp("last_used_at").nullable();
            table.timestamps();
        })
        .await
}
