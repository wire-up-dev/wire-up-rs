use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.id();
            table.string("reference").unique();
            table.string("status").index();
            table.foreign_id("user_id").nullable().index().constrained().null_on_delete();
            table.string("email").nullable();
            table.string("name").nullable();
            table.string("currency").length(3);
            table.big_integer("subtotal_amount").unsigned();
            table.big_integer("shipping_amount").unsigned().default(0);
            table.big_integer("tax_amount").unsigned().default(0);
            table.big_integer("discount_amount").unsigned().default(0);
            table.big_integer("total_amount").unsigned();
            table.big_integer("refunded_amount").unsigned().default(0);
            table.json("shipping_address").nullable();
            table.string("shipping_method").nullable();
            table.string("stripe_session_id").nullable().unique();
            table.string("stripe_payment_intent").nullable().index();
            table.string("locale").length(10);
            table.boolean("oversold").default(false);
            table.timestamp("expires_at").nullable();
            table.timestamp("paid_at").nullable();
            table.timestamp("fulfilled_at").nullable();
            table.timestamp("cancelled_at").nullable();
            table.timestamp("restocked_at").nullable();
            table.timestamp("followed_up_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("order_items", |table| {
            table.id();
            table.foreign_id("order_id").index().constrained().cascade_on_delete();
            table.big_integer("record_id").unsigned().nullable().index();
            table.string("name");
            table.string("sku").nullable();
            table.big_integer("unit_amount").unsigned();
            table.integer("quantity").unsigned();
            table.big_integer("line_amount").unsigned();
            table.integer("reserved_stock").unsigned().default(0);
            table.timestamps();
        })
        .await
}
