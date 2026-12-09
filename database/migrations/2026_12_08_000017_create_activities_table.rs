use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("activities", |table| {
            table.id();
            table.big_integer("user_id").unsigned().nullable().index();
            table.big_integer("impersonator_id").unsigned().nullable();
            table.string("source").length(20);
            table.string("event").length(50).index();
            table.string("subject_type").nullable();
            table.big_integer("subject_id").unsigned().nullable();
            table.string("subject_label").nullable();
            table.json("properties").nullable();
            table.string("ip").length(45).nullable();
            table.timestamp("created_at").index();

            table.index(["subject_type", "subject_id"]);
        })
        .await
}
