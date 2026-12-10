use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("bookings", |table| {
            table.id();
            table.string("reference").unique();
            table.string("manage_token").length(64).unique();
            table.string("status").index();
            table.string("source");
            table.big_integer("record_id").unsigned().nullable().index();
            table.string("service_name");
            table.integer("duration_minutes").unsigned();
            table.integer("buffer_minutes").unsigned().default(0);
            table.timestamp("starts_at");
            table.timestamp("ends_at");
            table.string("name").nullable();
            table.string("email").nullable().index();
            table.string("phone").nullable();
            table.text("notes").nullable();
            table.string("locale").length(10);
            table.string("timezone").length(64);
            table.foreign_id("user_id").nullable().index().constrained().null_on_delete();
            table.big_integer("order_id").unsigned().nullable().unique();
            table.boolean("clashed").default(false);
            table.integer("sequence").unsigned().default(0);
            table.timestamp("confirmed_at").nullable();
            table.timestamp("reminded_at").nullable();
            table.timestamp("cancelled_at").nullable();
            table.string("cancelled_by").nullable();
            table.timestamps();
            table.index(["status", "starts_at"]);
        })
        .await?;

    tx.schema()
        .create("booking_claims", |table| {
            table.id();
            table.foreign_id("booking_id").index().constrained().cascade_on_delete();
            table.timestamp("starts_at").unique();
        })
        .await
}
