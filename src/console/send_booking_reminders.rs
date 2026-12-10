use laravel::console::{Console, command};

use crate::services::booking_actions;

/// Email reminders for bookings that start soon
#[command("wireup:send-booking-reminders")]
async fn send_booking_reminders(console: &mut Console) -> laravel::Result<()> {
    let sent = booking_actions::send_due_reminders().await?;
    booking_actions::release_lapsed_holds().await?;

    console.line(format!("Sent {sent} booking reminders."));

    Ok(())
}
