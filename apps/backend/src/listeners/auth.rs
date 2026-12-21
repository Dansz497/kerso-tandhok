use laravel::event::{Event, listener};

use crate::events::WhatsAppOtpIssued;

#[listener]
pub async fn log_whatsapp_otp(event: Event<WhatsAppOtpIssued>) {
    if laravel::config().app.env.is_local() {
        tracing::info!(
            whatsapp = %event.whatsapp,
            otp_code = %event.code,
            expires_in_seconds = event.expires_in_seconds,
            "WhatsApp OTP generated (local dev log)"
        );
    } else {
        tracing::info!(
            whatsapp = %event.whatsapp,
            expires_in_seconds = event.expires_in_seconds,
            "WhatsApp OTP issued (awaiting WhatsApp provider [TBD])"
        );
    }
}
