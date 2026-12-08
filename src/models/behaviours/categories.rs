use laravel::db::{self, Condition, col};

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
}
