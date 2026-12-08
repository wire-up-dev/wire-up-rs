use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("media", |table| {
            table.id();
            table.string("type").index();
            table.string("source");
            table.string("etag").nullable().unique();
            table.string("filename").nullable();
            table.string("alt_text").nullable();
            table.string("mime_type").nullable();
            table.string("thumbnail").nullable();
            table.big_integer("size").unsigned().nullable();
            table.big_integer("duration").unsigned().nullable();
            table.integer("width").unsigned().nullable();
            table.integer("height").unsigned().nullable();
            table.json("metadata").nullable();
            table.boolean("is_private").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("mediables", |table| {
            table.id();
            table.foreign_id("media_id").index().references("media").cascade_on_delete();
            table.morphs("mediable");
            table.string("locale").length(6);
            table.string("role").nullable();
            table.json("crop").nullable();
            table.json("metadata").nullable();
            table.small_integer("position").unsigned().default(0);
            table.timestamps();

            table.foreign(["locale"]).references("locales", ["code"]).restrict_on_delete();
        })
        .await
}
