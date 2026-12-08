use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Role, User};
use crate::services::role_presets;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    for preset in role_presets::all().await? {
        Role::sync_preset(&preset).await?;
    }

    create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    Ok(())
}
