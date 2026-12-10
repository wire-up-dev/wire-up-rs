use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("subscriptions", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("type");
            table.string("stripe_id").unique();
            table.string("stripe_status");
            table.string("stripe_price").nullable();
            table.integer("quantity").nullable();
            table.timestamp("trial_ends_at").nullable();
            table.timestamp("ends_at").nullable();
            table.timestamps();
            table.index(["user_id", "stripe_status"]);
        })
        .await?;

    tx.schema()
        .create("subscription_items", |table| {
            table.id();
            table.foreign_id("subscription_id").constrained().cascade_on_delete();
            table.string("stripe_id").unique();
            table.string("stripe_product");
            table.string("stripe_price");
            table.string("meter_id").nullable();
            table.integer("quantity").nullable();
            table.string("meter_event_name").nullable();
            table.timestamps();
            table.index(["subscription_id", "stripe_price"]);
        })
        .await
}
