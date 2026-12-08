use laravel::db::{self, Condition, col};

use crate::models::behaviours::Content;
use crate::models::{HasCategories, HasPublishing, Record};

pub struct Neighbours {
    pub previous: Option<Record>,
    pub next: Option<Record>,
}

pub async fn for_record(record: &Record, same_category: bool) -> laravel::Result<Neighbours> {
    let Some(published_at) = record.published_at else {
        return Ok(Neighbours {
            previous: None,
            next: None,
        });
    };

    let category_ids = if same_category {
        record.category_ids().await?
    } else {
        Vec::new()
    };
    let mut base = Record::record_type_id.eq(record.record_type_id)
        & Record::id.ne(record.id)
        & Record::published_in_locale(None).await?;

    if !category_ids.is_empty() {
        let record_ids: Vec<i64> = db::table("categorizables")
            .filter(
                col("categorizable_type").eq(Record::categorizable().name()) & col("category_id").is_in(category_ids),
            )
            .pluck("categorizable_id")
            .await?;
        base &= Record::id.is_in(record_ids);
    }

    let previous_condition: Condition =
        Record::published_at.lt(published_at) | (Record::published_at.eq(published_at) & Record::id.lt(record.id));
    let next_condition: Condition =
        Record::published_at.gt(published_at) | (Record::published_at.eq(published_at) & Record::id.gt(record.id));

    let previous = Record::query()
        .filter(base.clone() & previous_condition)
        .order_by(Record::published_at.desc())
        .order_by(Record::id.desc())
        .first()
        .await?;
    let next = Record::query()
        .filter(base & next_condition)
        .order_by(Record::published_at)
        .order_by(Record::id)
        .first()
        .await?;

    Ok(Neighbours { previous, next })
}
