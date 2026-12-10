use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("webhooks", |table| {
            table.id();
            table.string("name");
            table.string("url").length(2000);
            table.text("secret");
            table.json("events");
            table.boolean("active").default(true);
            table.integer("last_status").unsigned().nullable();
            table.text("last_error").nullable();
            table.timestamp("last_delivered_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("webhook_deliveries", |table| {
            table.id();
            table.char("uuid").length(36).unique();
            table.foreign_id("webhook_id").constrained().cascade_on_delete();
            table.string("event");
            table.json("payload");
            table.integer("status_code").unsigned().nullable();
            table.text("response_excerpt").nullable();
            table.text("error").nullable();
            table.integer("attempts").unsigned().default(0);
            table.timestamp("delivered_at").nullable();
            table.timestamps();
            table.index(["webhook_id", "id"]);
        })
        .await
}
