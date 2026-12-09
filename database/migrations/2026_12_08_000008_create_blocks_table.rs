use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("blocks", |table| {
            table.id();
            table.string("blockable_type");
            table.big_integer("blockable_id").unsigned();
            table.string("type");
            table.integer("position").unsigned().default(0);
            table.json("content").nullable();
            table.timestamps();

            table.index(["blockable_type", "blockable_id", "position"]);
        })
        .await
}
