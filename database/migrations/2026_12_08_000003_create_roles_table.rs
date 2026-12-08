use laravel::db::{self, AnyTransaction, Json, values};

use crate::services::{permissions, role_presets};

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
        .await?;

    let now = laravel::now();

    let rows: Vec<_> = role_presets::presets(&permissions::static_resources())
        .into_iter()
        .map(|preset| {
            values! {
                key: preset.key,
                name: preset.name,
                abilities: Json(preset.abilities),
                bypass: preset.bypass,
                is_protected: preset.is_protected,
                created_at: &now,
                updated_at: &now,
            }
        })
        .collect();

    db::table("roles").insert(rows).await?;

    Ok(())
}
