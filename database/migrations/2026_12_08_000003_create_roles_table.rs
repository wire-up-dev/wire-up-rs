use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table.string("key").unique();
            table.string("name");
            table.json("abilities");
            table.boolean("bypass").default(false);
            table.boolean("is_protected").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table.foreign(["role_id"]).references("roles", ["id"]).null_on_delete();
        })
        .await
}
