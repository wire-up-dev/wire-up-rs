use laravel::context;
use laravel::model::{Column, Draft};

const USER_KEY: &str = "auth.user_id";
const PAUSED_KEY: &str = "userstamps.paused";

pub fn acting_user_id() -> Option<i64> {
    context::get_hidden(USER_KEY)
}

pub fn act_as(user_id: Option<i64>) {
    match user_id {
        Some(id) => context::add_hidden(USER_KEY, id),
        None => context::forget_hidden(USER_KEY),
    }
}

pub fn stamping() -> bool {
    !context::get_hidden::<bool>(PAUSED_KEY).unwrap_or(false)
}

pub async fn without_userstamps<T>(work: impl IntoFuture<Output = T>) -> T {
    context::add_hidden(PAUSED_KEY, true);
    let output = work.await;
    context::forget_hidden(PAUSED_KEY);

    output
}

pub fn stamp_creating<M>(draft: &mut Draft<M>, created_by: Column<M, Option<i64>>, updated_by: Column<M, Option<i64>>) {
    if !stamping() {
        return;
    }

    let user_id = acting_user_id();

    for column in [created_by, updated_by] {
        if draft.get(column).copied().flatten().is_none() {
            draft.set(column, user_id);
        }
    }
}

pub fn stamp_updating(updated_by: &mut Option<i64>) {
    if !stamping() {
        return;
    }

    if let Some(user_id) = acting_user_id() {
        *updated_by = Some(user_id);
    }
}
