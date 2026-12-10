use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct Subscription {
    pub id: i64,
    pub user_id: i64,
    pub r#type: String,
    pub stripe_id: String,
    pub stripe_status: String,
    pub stripe_price: Option<String>,
    pub quantity: Option<i64>,
    pub trial_ends_at: Option<Timestamp>,
    pub ends_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Subscription {
    pub fn record_type_for(record_id: i64) -> String {
        format!("record-{record_id}")
    }

    pub fn record_id(&self) -> Option<i64> {
        self.r#type.strip_prefix("record-")?.parse().ok()
    }

    pub fn on_grace_period(&self) -> bool {
        self.ends_at.is_some_and(|ends_at| ends_at > laravel::now().timestamp())
    }

    pub fn ended(&self) -> bool {
        self.ends_at.is_some() && !self.on_grace_period()
    }

    pub fn past_due(&self) -> bool {
        self.stripe_status == "past_due"
    }

    pub fn has_incomplete_payment(&self) -> bool {
        self.past_due() || self.stripe_status == "incomplete"
    }

    pub fn is_valid(&self) -> bool {
        let active = !matches!(
            self.stripe_status.as_str(),
            "incomplete" | "incomplete_expired" | "past_due" | "unpaid"
        );
        let on_trial = self
            .trial_ends_at
            .is_some_and(|ends_at| ends_at > laravel::now().timestamp());

        (active && (self.ends_at.is_none() || self.on_grace_period())) || on_trial || self.on_grace_period()
    }
}

#[model]
pub struct SubscriptionItem {
    pub id: i64,
    pub subscription_id: i64,
    pub stripe_id: String,
    pub stripe_product: String,
    pub stripe_price: String,
    pub meter_id: Option<String>,
    pub quantity: Option<i64>,
    pub meter_event_name: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Subscription)]
pub struct SubscriptionFactory;

impl SubscriptionFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Subscription> {
        create!(Subscription {
            user_id: 0_i64,
            r#type: "record-1",
            stripe_id: format!("sub_{}", laravel::str::random(14)),
            stripe_status: "active",
        })
    }
}
