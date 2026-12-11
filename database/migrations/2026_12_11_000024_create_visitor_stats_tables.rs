use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("page_views", |table| {
            table.id();
            table.date("day").index();
            table.string("path").length(500);
            table.integer("views").unsigned().default(0);
            table.unique(["day", "path"]);
        })
        .await?;

    tx.schema()
        .create("element_stats", |table| {
            table.id();
            table.date("day").index();
            table.string("path").length(500);
            table.string("name").length(64);
            table.integer("impressions").unsigned().default(0);
            table.integer("hovers").unsigned().default(0);
            table.integer("clicks").unsigned().default(0);
            table.unique(["day", "path", "name"]);
        })
        .await
}
