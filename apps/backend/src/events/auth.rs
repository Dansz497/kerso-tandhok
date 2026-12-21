use laravel::event::Event;

#[derive(Clone, Debug, Event)]
pub struct WhatsAppOtpIssued {
    pub whatsapp: String,
    pub code: String,
    pub expires_in_seconds: i64,
}
