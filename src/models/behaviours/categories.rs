use laravel::db::{self, Condition, col, values};

use crate::models::behaviours::Content;

pub trait HasCategories: Content {
    fn categorizable_owner(&self) -> Condition {
        col("categorizable_type").eq(Self::categorizable().name()) & col("categorizable_id").eq(self.key())
    }

    fn category_ids(&self) -> impl Future<Output = laravel::Result<Vec<i64>>> + Send {
        db::table("categorizables")
            .filter(self.categorizable_owner())
            .order_by(col("category_id"))
            .pluck("category_id")
    }

    fn detach_categories(&self) -> impl Future<Output = laravel::Result<u64>> + Send {
        db::table("categorizables").filter(self.categorizable_owner()).delete()
    }

    fn attach_categories(&self, ids: &[i64]) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            if ids.is_empty() {
                return Ok(());
            }

            let rows: Vec<_> = ids
                .iter()
                .map(|id| {
                    values! {
                        category_id: *id,
                        categorizable_type: Self::categorizable().name(),
                        categorizable_id: self.key(),
                    }
                })
                .collect();
            db::table("categorizables").insert(rows).await?;

            Ok(())
        }
    }
}
