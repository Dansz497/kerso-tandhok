use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentInstructionStatus {
    Ready,
    GatewayUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentInstruction {
    pub status: PaymentInstructionStatus,
    pub provider: Option<String>,
    pub payment_reference: Option<String>,
    pub checkout_url: Option<String>,
    pub qris_payload: Option<String>,
    pub qris_image_url: Option<String>,
    pub va_bank: Option<String>,
    pub va_number: Option<String>,
    pub message: Option<String>,
}

impl PaymentInstruction {
    pub fn gateway_unavailable(
        provider: Option<String>,
        payment_reference: Option<String>,
    ) -> Self {
        Self {
            status: PaymentInstructionStatus::GatewayUnavailable,
            provider,
            payment_reference,
            checkout_url: None,
            qris_payload: None,
            qris_image_url: None,
            va_bank: None,
            va_number: None,
            message: Some(
                "Tagihan sudah tercatat, tetapi instruksi pembayaran online otomatis menunggu aktivasi payment gateway warung. Konfirmasi via WhatsApp warung atau pilih Pickup Bayar di Tempat."
                    .to_owned(),
            ),
        }
    }
}
