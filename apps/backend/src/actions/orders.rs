use laravel::db::{self, Transaction};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str::{self, Uuid};
use laravel::time::{Timestamp, civil::Date};
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;
use serde_json::json;

use crate::actions::delivery;
use crate::actions::midtrans::{self, ChargeParams, VaBank};
use crate::config::services::{FrontendConfig, PaymentGateway};
use crate::events::{
    OrderAddonAdded, OrderConfirmed, OrderLatePaymentFlagged, OrderMethodSwitched, OrderStatusChanged,
};
use crate::models::{
    ActorType, AddonStatus, FulfillmentMethod, Menu, MenuVariant, Order, OrderAddon, OrderEvent, OrderItem,
    OrderStatus, PaymentInstruction, PaymentMethod, PaymentStatus, PendingAddonItem, QueueKind, Setting,
};
use crate::workflows::{AwaitAddonPayment, AwaitDeliverySwitchPayment, AwaitOrderPayment};

const STORE_TIMEZONE: &str = "Asia/Jakarta";

#[derive(Clone)]
pub struct OrderItemInput {
    pub menu_id: i64,
    pub menu_variant_id: Option<i64>,
    pub quantity: i32,
    pub notes: Option<String>,
}

pub struct CreateOrderParams {
    pub user_id: Option<u64>,
    pub customer_name: String,
    pub customer_whatsapp: String,
    pub fulfillment_method: FulfillmentMethod,
    pub payment_method: PaymentMethod,
    pub va_bank: Option<VaBank>,
    pub scheduled_pickup_at: Option<Timestamp>,
    pub delivery_address: Option<String>,
    pub delivery_lat: Option<f64>,
    pub delivery_lng: Option<f64>,
    pub notes: Option<String>,
    pub items: Vec<OrderItemInput>,
}

pub struct PaymentWebhookParams {
    pub provider: String,
    pub order_public_token: Option<Uuid>,
    pub addon_public_token: Option<Uuid>,
    pub payment_reference: Option<String>,
    pub status: WebhookPaymentStatus,
    pub paid_amount: Option<i32>,
    pub event_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WebhookPaymentStatus {
    Paid,
    Expired,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WebhookOutcome {
    Confirmed,
    AddonConfirmed,
    DeliverySwitchConfirmed,
    AlreadyPaid,
    FlaggedLatePayment,
    Expired,
    Ignored,
}

pub struct SwitchFulfillmentParams {
    pub fulfillment_method: FulfillmentMethod,
    pub scheduled_pickup_at: Option<Timestamp>,
    pub delivery_address: Option<String>,
    pub delivery_lat: Option<f64>,
    pub delivery_lng: Option<f64>,
}

struct PreparedOrderItem {
    menu_id: i64,
    menu_variant_id: Option<i64>,
    menu_name: String,
    variant_name: Option<String>,
    unit_price: i32,
    quantity: i32,
    line_total: i32,
    notes: Option<String>,
}

pub async fn create(params: CreateOrderParams) -> laravel::Result<Order> {
    let setting = Setting::current().await?;

    if !setting.is_open {
        invalid!(store => "Warung sedang tutup.");
    }

    if params.fulfillment_method == FulfillmentMethod::Delivery && params.payment_method == PaymentMethod::CashOnPickup
    {
        invalid!(payment_method => "Bayar di Tempat hanya tersedia untuk Pickup.");
    }

    let (prepared_items, subtotal) = prepare_items(&params.items).await?;
    let now = laravel::now();

    let (
        queue_kind,
        scheduled_pickup_at,
        delivery_address,
        delivery_lat,
        delivery_lng,
        delivery_distance_meters,
        is_out_of_radius,
        delivery_fee,
    ) = match params.fulfillment_method {
        FulfillmentMethod::Pickup => {
            let queue_kind = match params.scheduled_pickup_at {
                Some(scheduled) => {
                    if scheduled <= now.timestamp() {
                        invalid!(scheduled_pickup_at => "Jadwal pengambilan harus di waktu mendatang.");
                    }
                    QueueKind::ScheduledPickup
                }
                None => QueueKind::Now,
            };

            (queue_kind, params.scheduled_pickup_at, None, None, None, None, false, 0)
        }
        FulfillmentMethod::Delivery => {
            let mut errors = InvalidInput::new();

            if params.delivery_address.is_none() {
                errors.add("delivery_address", "Alamat pengantaran wajib diisi.");
            }
            if params.delivery_lat.is_none() {
                errors.add("delivery_lat", "Lokasi latitude wajib diisi untuk Antar.");
            }
            if params.delivery_lng.is_none() {
                errors.add("delivery_lng", "Lokasi longitude wajib diisi untuk Antar.");
            }
            if !errors.is_empty() {
                return Err(errors.into());
            }

            let lat = params.delivery_lat.unwrap();
            let lng = params.delivery_lng.unwrap();
            let quote = delivery::quote(&setting, lat, lng)?;

            (
                QueueKind::Now,
                None,
                params.delivery_address,
                Some(lat),
                Some(lng),
                Some(quote.distance_meters),
                quote.is_out_of_radius,
                quote.delivery_fee.unwrap_or(0),
            )
        }
    };

    let Some(total_amount) = subtotal.checked_add(delivery_fee) else {
        invalid!(items => "Total pesanan melebihi batas yang didukung.");
    };

    let actor_type = if params.user_id.is_some() {
        ActorType::Member
    } else {
        ActorType::Guest
    };

    let is_cash_pickup =
        params.fulfillment_method == FulfillmentMethod::Pickup && params.payment_method == PaymentMethod::CashOnPickup;
    let should_start_countdown = !is_cash_pickup && !is_out_of_radius;

    let order = db::transaction(async |tx| {
        let (ticket_date, ticket_number, status, payment_status, payment_expires_at) = if is_cash_pickup {
            let (date, number) = allocate_ticket(tx, &setting).await?;
            (
                Some(date),
                Some(number),
                OrderStatus::PesananDibuat,
                PaymentStatus::CashOnPickup,
                None,
            )
        } else if is_out_of_radius {
            // Out-of-radius orders wait for admin WhatsApp confirmation before countdown starts.
            (None, None, OrderStatus::MenungguPembayaran, PaymentStatus::Unpaid, None)
        } else {
            let expires_at = now
                .plus(i64::from(setting.payment_countdown_seconds).seconds())
                .timestamp();
            (
                None,
                None,
                OrderStatus::MenungguPembayaran,
                PaymentStatus::Unpaid,
                Some(expires_at),
            )
        };

        let order = create!(Order {
            public_token: str::uuid7(),
            user_id: params.user_id,
            ticket_date,
            ticket_number,
            customer_name: params.customer_name,
            customer_whatsapp: params.customer_whatsapp,
            fulfillment_method: params.fulfillment_method,
            queue_kind,
            scheduled_pickup_at,
            delivery_address,
            delivery_lat,
            delivery_lng,
            delivery_distance_meters,
            is_out_of_radius,
            delivery_fee,
            subtotal,
            discount_amount: 0,
            total_amount,
            payment_method: params.payment_method,
            payment_status,
            payment_expires_at,
            status,
            notes: params.notes,
        })
        .await?;

        for item in prepared_items {
            create!(OrderItem {
                order: &order,
                menu_id: item.menu_id,
                menu_variant_id: item.menu_variant_id,
                menu_name: item.menu_name,
                variant_name: item.variant_name,
                unit_price: item.unit_price,
                quantity: item.quantity,
                line_total: item.line_total,
                notes: item.notes,
                addon_batch: 0,
            })
            .await?;
        }

        let to_status = status_str(status);

        create!(OrderEvent {
            order: &order,
            event_type: "order_created",
            to_status,
            actor_type,
            payload: json!({
                "fulfillment_method": params.fulfillment_method,
                "payment_method": params.payment_method,
                "queue_kind": queue_kind,
                "is_out_of_radius": is_out_of_radius,
                "delivery_distance_meters": delivery_distance_meters,
                "delivery_fee": delivery_fee,
                "subtotal": subtotal,
                "total_amount": total_amount,
                "ticket_number": ticket_number,
            }),
        })
        .await?;

        Ok(order)
    })
    .await?;

    if is_cash_pickup {
        dispatch_confirmed(&order).await?;
    } else if should_start_countdown {
        let wait_seconds = i64::from(setting.payment_countdown_seconds) + i64::from(setting.payment_grace_seconds);
        AwaitOrderPayment {
            order_id: order.id,
            wait_seconds,
        }
        .start()
        .await?;

        attach_order_payment_instruction(
            order.id,
            "ORD",
            order.total_amount,
            order.payment_method,
            params.va_bank,
            setting.payment_countdown_seconds,
            None,
        )
        .await?;
    }

    load_with_items(order.id).await
}

pub async fn cancel(order: Order, actor_type: ActorType) -> laravel::Result<Order> {
    let midtrans_reference = db::transaction(async |tx| {
        lock_order_row(tx, order.id).await?;
        let mut order = Order::query().find_or_fail(order.id).await?;

        if order.status != OrderStatus::MenungguPembayaran {
            invalid!(
                status => "Pesanan yang sudah dibayar atau diproses tidak dapat dibatalkan mandiri. Hubungi admin via WhatsApp."
            );
        }

        let midtrans_reference = (order.payment_provider.as_deref() == Some("midtrans"))
            .then(|| order.payment_reference.clone())
            .flatten();

        update!(order {
            status: OrderStatus::Dibatalkan,
            payment_status: PaymentStatus::Expired,
            payment_expires_at: None::<Timestamp>,
            payment_instruction: None::<db::Json<PaymentInstruction>>,
            pending_delivery_switch_expires_at: None::<Timestamp>,
        })
        .await?;

        create!(OrderEvent {
            order: &order,
            event_type: "order_cancelled",
            from_status: "menunggu_pembayaran",
            to_status: "dibatalkan",
            actor_type,
            payload: json!({ "reason": "customer_cancelled" }),
        })
        .await?;

        Ok(midtrans_reference)
    })
    .await?;

    if let Some(reference) = midtrans_reference {
        let gateway = payment_gateway_config();
        midtrans::expire_transaction(&gateway, &reference).await;
    }

    load_with_items(order.id).await
}

pub async fn expire_if_unpaid(order_id: i64) -> laravel::Result<bool> {
    let (expired, midtrans_reference) = db::transaction(async |tx| {
        lock_order_row(tx, order_id).await?;
        let Some(mut order) = Order::query().filter(Order::id.eq(order_id)).first().await? else {
            return Ok((false, None));
        };

        if order.status != OrderStatus::MenungguPembayaran
            || order.payment_status != PaymentStatus::Unpaid
            || order.payment_expires_at.is_none()
        {
            return Ok((false, None));
        }

        let midtrans_reference = (order.payment_provider.as_deref() == Some("midtrans"))
            .then(|| order.payment_reference.clone())
            .flatten();

        update!(order {
            status: OrderStatus::Kedaluwarsa,
            payment_status: PaymentStatus::Expired,
            payment_instruction: None::<db::Json<PaymentInstruction>>,
        })
        .await?;

        create!(OrderEvent {
            order: &order,
            event_type: "expired",
            from_status: "menunggu_pembayaran",
            to_status: "kedaluwarsa",
            actor_type: ActorType::System,
            payload: json!({ "reason": "payment_countdown_and_grace_elapsed" }),
        })
        .await?;

        Ok((true, midtrans_reference))
    })
    .await?;

    if let Some(reference) = midtrans_reference {
        let gateway = payment_gateway_config();
        midtrans::expire_transaction(&gateway, &reference).await;
    }

    Ok(expired)
}

pub async fn expire_addon_if_unpaid(addon_id: i64) -> laravel::Result<bool> {
    let (expired, midtrans_reference) = db::transaction(async |tx| {
        let Some(addon_ref) = OrderAddon::query().filter(OrderAddon::id.eq(addon_id)).first().await? else {
            return Ok((false, None));
        };
        lock_order_row(tx, addon_ref.order_id).await?;
        let Some(mut addon) = OrderAddon::query().filter(OrderAddon::id.eq(addon_id)).first().await? else {
            return Ok((false, None));
        };

        if addon.status != AddonStatus::PendingPayment {
            return Ok((false, None));
        }

        let midtrans_reference = (addon.payment_provider.as_deref() == Some("midtrans"))
            .then(|| addon.payment_reference.clone())
            .flatten();

        update!(addon {
            status: AddonStatus::Expired,
            payment_instruction: None::<db::Json<PaymentInstruction>>,
        })
        .await?;

        create!(OrderEvent {
            order_id: addon.order_id,
            event_type: "addon_expired",
            actor_type: ActorType::System,
            payload: json!({
                "addon_public_token": addon.public_token,
                "total_amount": addon.total_amount,
            }),
        })
        .await?;

        Ok((true, midtrans_reference))
    })
    .await?;

    if let Some(reference) = midtrans_reference {
        let gateway = payment_gateway_config();
        midtrans::expire_transaction(&gateway, &reference).await;
    }

    Ok(expired)
}

pub async fn revert_pending_delivery_switch(order_id: i64) -> laravel::Result<bool> {
    let (reverted, switch_reference) = db::transaction(async |tx| {
        lock_order_row(tx, order_id).await?;
        let Some(mut order) = Order::query().filter(Order::id.eq(order_id)).first().await? else {
            return Ok((false, None));
        };

        if order.pending_delivery_switch_expires_at.is_none() || order.fulfillment_method != FulfillmentMethod::Pickup {
            return Ok((false, None));
        }

        let switch_reference = (order.payment_provider.as_deref() == Some("midtrans"))
            .then(|| order.payment_reference.clone())
            .flatten()
            .filter(|reference| reference.starts_with("KT-SW-"));

        let reverted_total = (order.subtotal - order.discount_amount).max(0);

        update!(order {
            delivery_address: None::<String>,
            delivery_lat: None::<f64>,
            delivery_lng: None::<f64>,
            delivery_distance_meters: None::<i32>,
            is_out_of_radius: false,
            delivery_fee: 0,
            total_amount: reverted_total,
            pending_delivery_switch_expires_at: None::<Timestamp>,
            payment_instruction: None::<db::Json<PaymentInstruction>>,
        })
        .await?;

        create!(OrderEvent {
            order: &order,
            event_type: "delivery_switch_reverted",
            from_status: status_str(order.status),
            to_status: status_str(order.status),
            actor_type: ActorType::System,
            payload: json!({ "reason": "delivery_switch_payment_timeout" }),
        })
        .await?;

        Ok((true, switch_reference))
    })
    .await?;

    if let Some(reference) = switch_reference {
        let gateway = payment_gateway_config();
        midtrans::expire_transaction(&gateway, &reference).await;
    }

    Ok(reverted)
}

pub async fn handle_payment_webhook(params: PaymentWebhookParams) -> laravel::Result<(Order, WebhookOutcome)> {
    if let Some(addon) = find_webhook_addon(
        params.addon_public_token,
        params.order_public_token,
        params.payment_reference.as_deref(),
    )
    .await?
    {
        return handle_addon_payment_webhook(addon, params).await;
    }

    let order = find_webhook_order(params.order_public_token, params.payment_reference.as_deref()).await?;
    let setting = Setting::current().await?;

    if params.status != WebhookPaymentStatus::Paid {
        let expired = if order.pending_delivery_switch_expires_at.is_some() {
            revert_pending_delivery_switch(order.id).await?
        } else {
            expire_if_unpaid(order.id).await?
        };
        let reloaded = load_with_items(order.id).await?;
        let outcome = if expired {
            WebhookOutcome::Expired
        } else {
            WebhookOutcome::Ignored
        };

        return Ok((reloaded, outcome));
    }

    let now = laravel::now().timestamp();
    let provider = params.provider;
    let payment_reference = params.payment_reference;
    let paid_amount = params.paid_amount;
    let event_id = params.event_id;

    let (updated_order, outcome) = db::transaction(async |tx| {
        lock_order_row(tx, order.id).await?;
        let mut order = Order::query().find_or_fail(order.id).await?;

        if order.pending_delivery_switch_expires_at.is_some()
            && order.fulfillment_method == FulfillmentMethod::Pickup
            && matches!(order.status, OrderStatus::PesananDibuat | OrderStatus::Memasak)
            && order.ticket_number.is_some()
            && matches!(order.payment_status, PaymentStatus::CashOnPickup | PaymentStatus::Paid)
        {
            let expected_switch_amount = if order.payment_status == PaymentStatus::Paid {
                order.delivery_fee
            } else {
                order.total_amount
            };

            if paid_amount != Some(expected_switch_amount) {
                invalid!(
                    paid_amount => "Nominal pembayaran ganti metode tidak sesuai dengan tagihan."
                );
            }

            update!(order {
                fulfillment_method: FulfillmentMethod::Delivery,
                queue_kind: QueueKind::Now,
                scheduled_pickup_at: None::<Timestamp>,
                pending_delivery_switch_expires_at: None::<Timestamp>,
                payment_status: PaymentStatus::Paid,
                paid_at: now,
                payment_provider: provider.clone(),
                payment_reference: payment_reference.clone().or_else(|| order.payment_reference.clone()),
                payment_instruction: None::<db::Json<PaymentInstruction>>,
            })
            .await?;

            create!(OrderEvent {
                order: &order,
                event_type: "method_switched",
                from_status: status_str(order.status),
                to_status: status_str(order.status),
                actor_type: ActorType::Webhook,
                payload: json!({
                    "from_method": "pickup",
                    "to_method": "delivery",
                    "delivery_fee": order.delivery_fee,
                    "paid_amount": paid_amount,
                    "event_id": event_id,
                }),
            })
            .await?;

            return Ok((order, WebhookOutcome::DeliverySwitchConfirmed));
        }

        if order.payment_status == PaymentStatus::Paid {
            let is_late_reverted_switch = payment_reference
                .as_deref()
                .is_some_and(|reference| reference.starts_with("KT-SW-"))
                && order.fulfillment_method == FulfillmentMethod::Pickup
                && order.pending_delivery_switch_expires_at.is_none();

            if !is_late_reverted_switch {
                return Ok((order, WebhookOutcome::AlreadyPaid));
            }
        }

        if order.status == OrderStatus::MenungguPembayaran {
            if paid_amount != Some(order.total_amount) {
                invalid!(paid_amount => "Nominal pembayaran tidak sesuai dengan total tagihan.");
            }

            let (ticket_date, ticket_number) = allocate_ticket(tx, &setting).await?;

            update!(order {
                ticket_date,
                ticket_number,
                status: OrderStatus::PesananDibuat,
                payment_status: PaymentStatus::Paid,
                payment_provider: provider.clone(),
                payment_reference: payment_reference.clone().or_else(|| order.payment_reference.clone()),
                payment_instruction: None::<db::Json<PaymentInstruction>>,
                payment_expires_at: None::<Timestamp>,
                paid_at: now,
            })
            .await?;

            create!(OrderEvent {
                order: &order,
                event_type: "payment_confirmed",
                from_status: "menunggu_pembayaran",
                to_status: "pesanan_dibuat",
                actor_type: ActorType::Webhook,
                payload: json!({
                    "provider": provider,
                    "payment_reference": order.payment_reference,
                    "ticket_number": ticket_number,
                    "paid_amount": paid_amount,
                    "event_id": event_id,
                }),
            })
            .await?;

            return Ok((order, WebhookOutcome::Confirmed));
        }

        // Late payment arrived after expiry or cancellation: preserve evidence and flag admin review.
        let current_status = status_str(order.status);

        update!(order {
            payment_status: PaymentStatus::NeedsAdminReview,
            needs_admin_review: true,
            payment_provider: provider.clone(),
            payment_reference: payment_reference.clone().or_else(|| order.payment_reference.clone()),
            paid_at: now,
        })
        .await?;

        create!(OrderEvent {
            order: &order,
            event_type: "late_payment_review",
            from_status: current_status,
            to_status: current_status,
            actor_type: ActorType::Webhook,
            payload: json!({
                "provider": provider,
                "payment_reference": order.payment_reference,
                "paid_amount": paid_amount,
                "event_id": event_id,
            }),
        })
        .await?;

        Ok((order, WebhookOutcome::FlaggedLatePayment))
    })
    .await?;

    match outcome {
        WebhookOutcome::Confirmed => dispatch_confirmed(&updated_order).await?,
        WebhookOutcome::DeliverySwitchConfirmed => {
            OrderMethodSwitched {
                order_id: updated_order.id,
                public_token: updated_order.public_token,
                ticket_number: updated_order.ticket_number,
                formatted_ticket: updated_order.formatted_ticket(),
                from_method: FulfillmentMethod::Pickup,
                to_method: FulfillmentMethod::Delivery,
                delivery_fee: updated_order.delivery_fee,
                delivery_fee_refund_pending: updated_order.delivery_fee_refund_pending,
            }
            .dispatch()
            .await?;
        }
        WebhookOutcome::FlaggedLatePayment => {
            OrderLatePaymentFlagged {
                order_id: updated_order.id,
                public_token: updated_order.public_token,
                customer_name: updated_order.customer_name.clone(),
                customer_whatsapp: updated_order.customer_whatsapp.clone(),
                payment_provider: updated_order.payment_provider.clone(),
                payment_reference: updated_order.payment_reference.clone(),
                total_amount: updated_order.total_amount,
            }
            .dispatch()
            .await?;
        }
        WebhookOutcome::AddonConfirmed
        | WebhookOutcome::AlreadyPaid
        | WebhookOutcome::Expired
        | WebhookOutcome::Ignored => {}
    }

    let loaded = load_with_items(updated_order.id).await?;

    Ok((loaded, outcome))
}

pub async fn add_items(
    order: Order,
    payment_method: PaymentMethod,
    va_bank: Option<VaBank>,
    items: Vec<OrderItemInput>,
    actor_type: ActorType,
) -> laravel::Result<Order> {
    let setting = Setting::current().await?;

    match order.status {
        OrderStatus::MenungguPembayaran => {}
        OrderStatus::PesananDibuat => {
            if !order.payment_method.is_online() || order.payment_method != payment_method {
                invalid!(payment_method => "Metode bayar berbeda wajib Buat Pesanan Baru dengan tiket baru.");
            }
            if OrderAddon::query()
                .filter(OrderAddon::order_id.eq(order.id) & OrderAddon::status.eq(AddonStatus::PendingPayment))
                .exists()
                .await?
            {
                invalid!(pending_addon => "Masih ada tagihan tambahan yang menunggu pembayaran.");
            }
            if let Some(limit) = setting.max_add_on_count
                && order.addon_count >= limit
            {
                invalid!(addon_limit => "Batas tambah pesanan pada tiket ini sudah tercapai. Silakan Buat Pesanan Baru.");
            }
        }
        OrderStatus::Memasak => {
            invalid!(status => "Pesanan sedang dimasak. Hubungi admin via WhatsApp untuk perubahan.");
        }
        OrderStatus::ProsesPengantaran | OrderStatus::Selesai | OrderStatus::Dibatalkan | OrderStatus::Kedaluwarsa => {
            invalid!(status => "Pesanan sudah terkunci dan tidak dapat ditambah.");
        }
    }

    let (prepared_items, added_subtotal) = prepare_items(&items).await?;
    let now = laravel::now();

    if order.status == OrderStatus::MenungguPembayaran {
        let added_items_count = prepared_items.len();

        let (old_midtrans_ref, previous_va_bank, next_total, order_payment_method, payment_expires_at) =
            db::transaction(async |tx| {
                lock_order_row(tx, order.id).await?;
                let mut order = Order::query().find_or_fail(order.id).await?;
                if order.status != OrderStatus::MenungguPembayaran {
                    invalid!(status => "Status pesanan telah berubah. Muat ulang halaman tiket.");
                }
                let Some(next_subtotal) = order.subtotal.checked_add(added_subtotal) else {
                    invalid!(items => "Subtotal pesanan melebihi batas.");
                };
                let Some(next_total) = next_subtotal
                    .checked_sub(order.discount_amount)
                    .and_then(|v| v.checked_add(order.delivery_fee))
                else {
                    invalid!(items => "Total pesanan melebihi batas.");
                };

                let old_midtrans_ref = (order.payment_provider.as_deref() == Some("midtrans"))
                    .then(|| order.payment_reference.clone())
                    .flatten();
                let previous_va_bank = order
                    .payment_instruction
                    .as_ref()
                    .and_then(|instruction| instruction.0.va_bank.as_deref())
                    .and_then(VaBank::from_label);

                for item in prepared_items {
                    create!(OrderItem {
                        order: &order,
                        menu_id: item.menu_id,
                        menu_variant_id: item.menu_variant_id,
                        menu_name: item.menu_name,
                        variant_name: item.variant_name,
                        unit_price: item.unit_price,
                        quantity: item.quantity,
                        line_total: item.line_total,
                        notes: item.notes,
                        addon_batch: 0,
                    })
                    .await?;
                }

                if old_midtrans_ref.is_some() {
                    update!(order {
                        subtotal: next_subtotal,
                        total_amount: next_total,
                        payment_reference: None::<String>,
                        payment_instruction: None::<db::Json<PaymentInstruction>>,
                    })
                    .await?;
                } else {
                    update!(order {
                        subtotal: next_subtotal,
                        total_amount: next_total,
                    })
                    .await?;
                }

                create!(OrderEvent {
                    order: &order,
                    event_type: "addon_added",
                    from_status: "menunggu_pembayaran",
                    to_status: "menunggu_pembayaran",
                    actor_type,
                    payload: json!({
                        "addon_batch": 0,
                        "added_items_count": added_items_count,
                        "added_amount": added_subtotal,
                        "total_amount": next_total,
                    }),
                })
                .await?;

                Ok((
                    old_midtrans_ref,
                    previous_va_bank,
                    next_total,
                    order.payment_method,
                    order.payment_expires_at,
                ))
            })
            .await?;

        if order_payment_method.is_online() && payment_expires_at.is_some() {
            let expiry_seconds = remaining_expiry_seconds(payment_expires_at, setting.payment_countdown_seconds);
            attach_order_payment_instruction(
                order.id,
                "ORD",
                next_total,
                order_payment_method,
                va_bank.or(previous_va_bank),
                expiry_seconds,
                old_midtrans_ref,
            )
            .await?;
        } else if let Some(old_ref) = old_midtrans_ref {
            let gateway = payment_gateway_config();
            midtrans::expire_transaction(&gateway, &old_ref).await;
        }

        return load_with_items(order.id).await;
    }

    // Hold add-on items & kitchen alerts until payment webhook verifies settlement ([BUG-001]).
    let expires_at = now
        .plus(i64::from(setting.payment_countdown_seconds).seconds())
        .timestamp();
    let payload_items: Vec<PendingAddonItem> = prepared_items
        .into_iter()
        .map(|item| PendingAddonItem {
            menu_id: item.menu_id,
            menu_variant_id: item.menu_variant_id,
            menu_name: item.menu_name,
            variant_name: item.variant_name,
            unit_price: item.unit_price,
            quantity: item.quantity,
            line_total: item.line_total,
            notes: item.notes,
        })
        .collect();
    let added_items_count = payload_items.len();

    let addon = db::transaction(async |tx| {
        // Lock the parent order row so concurrent add-on requests cannot race past pending/limit checks.
        lock_order_row(tx, order.id).await?;
        let order = Order::query().find_or_fail(order.id).await?;

        if order.status != OrderStatus::PesananDibuat {
            invalid!(status => "Pesanan tidak lagi dapat ditambah pada tiket yang sama.");
        }
        if !order.payment_method.is_online() || order.payment_method != payment_method {
            invalid!(payment_method => "Metode bayar berbeda wajib Buat Pesanan Baru dengan tiket baru.");
        }
        if OrderAddon::query()
            .filter(OrderAddon::order_id.eq(order.id) & OrderAddon::status.eq(AddonStatus::PendingPayment))
            .exists()
            .await?
        {
            invalid!(pending_addon => "Masih ada tagihan tambahan yang menunggu pembayaran.");
        }
        if let Some(limit) = setting.max_add_on_count
            && order.addon_count >= limit
        {
            invalid!(addon_limit => "Batas tambah pesanan pada tiket ini sudah tercapai. Silakan Buat Pesanan Baru.");
        }

        let addon = create!(OrderAddon {
            public_token: str::uuid7(),
            order: &order,
            payment_method,
            status: AddonStatus::PendingPayment,
            total_amount: added_subtotal,
            items_payload: db::Json(payload_items),
            expires_at,
        })
        .await?;

        create!(OrderEvent {
            order: &order,
            event_type: "addon_payment_created",
            from_status: "pesanan_dibuat",
            to_status: "pesanan_dibuat",
            actor_type,
            payload: json!({
                "addon_public_token": addon.public_token,
                "payment_method": payment_method,
                "added_items_count": added_items_count,
                "total_amount": added_subtotal,
                "expires_at": expires_at.to_string(),
            }),
        })
        .await?;

        Ok(addon)
    })
    .await?;

    let wait_seconds = i64::from(setting.payment_countdown_seconds) + i64::from(setting.payment_grace_seconds);
    AwaitAddonPayment {
        addon_id: addon.id,
        wait_seconds,
    }
    .start()
    .await?;

    attach_addon_payment_instruction(
        &order,
        addon.id,
        addon.total_amount,
        payment_method,
        va_bank,
        setting.payment_countdown_seconds,
    )
    .await?;

    load_with_items(order.id).await
}

pub async fn switch_fulfillment(
    order: Order,
    params: SwitchFulfillmentParams,
    actor_type: ActorType,
) -> laravel::Result<Order> {
    if !order.can_switch_fulfillment_method() {
        invalid!(status => "Ganti metode terkunci mutlak setelah pesanan masuk Proses Pengantaran.");
    }

    if params.fulfillment_method == order.fulfillment_method {
        invalid!(fulfillment_method => "Pesanan sudah menggunakan metode penerimaan tersebut.");
    }

    let setting = Setting::current().await?;
    let now = laravel::now();
    let from_method = order.fulfillment_method;

    match params.fulfillment_method {
        FulfillmentMethod::Delivery => {
            let mut errors = InvalidInput::new();

            if params.delivery_address.is_none() {
                errors.add("delivery_address", "Alamat pengantaran wajib diisi.");
            }
            if params.delivery_lat.is_none() {
                errors.add("delivery_lat", "Lokasi latitude wajib diisi untuk Antar.");
            }
            if params.delivery_lng.is_none() {
                errors.add("delivery_lng", "Lokasi longitude wajib diisi untuk Antar.");
            }
            if !errors.is_empty() {
                return Err(errors.into());
            }

            let lat = params.delivery_lat.unwrap();
            let lng = params.delivery_lng.unwrap();
            let quote = delivery::quote(&setting, lat, lng)?;

            if quote.is_out_of_radius {
                let old_midtrans_ref = db::transaction(async |tx| {
                    lock_order_row(tx, order.id).await?;
                    let mut order = Order::query().find_or_fail(order.id).await?;
                    if !order.can_switch_fulfillment_method() {
                        invalid!(status => "Ganti metode terkunci mutlak setelah pesanan masuk Proses Pengantaran.");
                    }
                    if order.fulfillment_method == FulfillmentMethod::Delivery {
                        invalid!(fulfillment_method => "Pesanan sudah menggunakan metode penerimaan tersebut.");
                    }
                    let old_midtrans_ref = (order.status == OrderStatus::MenungguPembayaran
                        && order.payment_provider.as_deref() == Some("midtrans"))
                    .then(|| order.payment_reference.clone())
                    .flatten();

                    if old_midtrans_ref.is_some() {
                        update!(order {
                            delivery_address: params.delivery_address.clone(),
                            delivery_lat: lat,
                            delivery_lng: lng,
                            delivery_distance_meters: quote.distance_meters,
                            is_out_of_radius: true,
                            pending_delivery_switch_expires_at: None::<Timestamp>,
                            payment_reference: None::<String>,
                            payment_instruction: None::<db::Json<PaymentInstruction>>,
                        })
                        .await?;
                    } else {
                        update!(order {
                            delivery_address: params.delivery_address.clone(),
                            delivery_lat: lat,
                            delivery_lng: lng,
                            delivery_distance_meters: quote.distance_meters,
                            is_out_of_radius: true,
                            pending_delivery_switch_expires_at: None::<Timestamp>,
                        })
                        .await?;
                    }

                    create!(OrderEvent {
                        order: &order,
                        event_type: "delivery_switch_out_of_radius",
                        from_status: status_str(order.status),
                        to_status: status_str(order.status),
                        actor_type,
                        payload: json!({
                            "distance_meters": quote.distance_meters,
                            "requires_admin_whatsapp": true,
                        }),
                    })
                    .await?;

                    Ok(old_midtrans_ref)
                })
                .await?;

                if let Some(old_ref) = old_midtrans_ref {
                    let gateway = payment_gateway_config();
                    midtrans::expire_transaction(&gateway, &old_ref).await;
                }

                return load_with_items(order.id).await;
            }

            let delivery_fee = quote.delivery_fee.unwrap_or(0);

            if order.status == OrderStatus::MenungguPembayaran {
                let (old_midtrans_ref, next_total, order_payment_method, payment_expires_at) =
                    db::transaction(async |tx| {
                        lock_order_row(tx, order.id).await?;
                        let mut order = Order::query().find_or_fail(order.id).await?;
                        if order.status != OrderStatus::MenungguPembayaran {
                            invalid!(status => "Status pesanan telah berubah. Muat ulang halaman tiket.");
                        }
                        if order.fulfillment_method == FulfillmentMethod::Delivery {
                            invalid!(fulfillment_method => "Pesanan sudah menggunakan metode penerimaan tersebut.");
                        }
                        let next_total = (order.subtotal - order.discount_amount + delivery_fee).max(0);
                        let old_midtrans_ref = (order.payment_provider.as_deref() == Some("midtrans"))
                            .then(|| order.payment_reference.clone())
                            .flatten();

                        if old_midtrans_ref.is_some() {
                            update!(order {
                                fulfillment_method: FulfillmentMethod::Delivery,
                                queue_kind: QueueKind::Now,
                                scheduled_pickup_at: None::<Timestamp>,
                                delivery_address: params.delivery_address.clone(),
                                delivery_lat: lat,
                                delivery_lng: lng,
                                delivery_distance_meters: quote.distance_meters,
                                is_out_of_radius: false,
                                delivery_fee,
                                total_amount: next_total,
                                payment_reference: None::<String>,
                                payment_instruction: None::<db::Json<PaymentInstruction>>,
                            })
                            .await?;
                        } else {
                            update!(order {
                                fulfillment_method: FulfillmentMethod::Delivery,
                                queue_kind: QueueKind::Now,
                                scheduled_pickup_at: None::<Timestamp>,
                                delivery_address: params.delivery_address.clone(),
                                delivery_lat: lat,
                                delivery_lng: lng,
                                delivery_distance_meters: quote.distance_meters,
                                is_out_of_radius: false,
                                delivery_fee,
                                total_amount: next_total,
                            })
                            .await?;
                        }

                        create!(OrderEvent {
                            order: &order,
                            event_type: "method_switched",
                            from_status: "menunggu_pembayaran",
                            to_status: "menunggu_pembayaran",
                            actor_type,
                            payload: json!({
                                "from_method": "pickup",
                                "to_method": "delivery",
                                "delivery_fee": delivery_fee,
                            }),
                        })
                        .await?;

                        Ok((
                            old_midtrans_ref,
                            next_total,
                            order.payment_method,
                            order.payment_expires_at,
                        ))
                    })
                    .await?;

                if order_payment_method.is_online() && payment_expires_at.is_some() {
                    let expiry_seconds =
                        remaining_expiry_seconds(payment_expires_at, setting.payment_countdown_seconds);
                    attach_order_payment_instruction(
                        order.id,
                        "ORD",
                        next_total,
                        order_payment_method,
                        None,
                        expiry_seconds,
                        old_midtrans_ref,
                    )
                    .await?;
                } else if let Some(old_ref) = old_midtrans_ref {
                    let gateway = payment_gateway_config();
                    midtrans::expire_transaction(&gateway, &old_ref).await;
                }

                return load_with_items(order.id).await;
            }

            // Confirmed pickup switching to delivery requires full payment within 10 minutes or reverts.
            let expires_at = now
                .plus(i64::from(setting.payment_countdown_seconds).seconds())
                .timestamp();

            let (old_switch_ref, switch_amount, order_payment_method) = db::transaction(async |tx| {
                lock_order_row(tx, order.id).await?;
                let mut order = Order::query().find_or_fail(order.id).await?;
                if !matches!(order.status, OrderStatus::PesananDibuat | OrderStatus::Memasak) {
                    invalid!(status => "Status pesanan telah berubah. Muat ulang halaman tiket.");
                }
                if order.fulfillment_method == FulfillmentMethod::Delivery {
                    invalid!(fulfillment_method => "Pesanan sudah menggunakan metode penerimaan tersebut.");
                }
                let next_total = (order.subtotal - order.discount_amount + delivery_fee).max(0);
                let switch_amount = if order.payment_status == PaymentStatus::Paid {
                    delivery_fee
                } else {
                    next_total
                };
                let old_switch_ref = (order.payment_provider.as_deref() == Some("midtrans"))
                    .then(|| order.payment_reference.clone())
                    .flatten()
                    .filter(|reference| reference.starts_with("KT-SW-"));

                update!(order {
                    delivery_address: params.delivery_address.clone(),
                    delivery_lat: lat,
                    delivery_lng: lng,
                    delivery_distance_meters: quote.distance_meters,
                    is_out_of_radius: false,
                    delivery_fee,
                    total_amount: next_total,
                    pending_delivery_switch_expires_at: expires_at,
                    payment_instruction: None::<db::Json<PaymentInstruction>>,
                })
                .await?;

                create!(OrderEvent {
                    order: &order,
                    event_type: "delivery_switch_pending",
                    from_status: status_str(order.status),
                    to_status: status_str(order.status),
                    actor_type,
                    payload: json!({
                        "delivery_fee": delivery_fee,
                        "total_amount": next_total,
                        "pending_expires_at": expires_at.to_string(),
                    }),
                })
                .await?;

                Ok((old_switch_ref, switch_amount, order.payment_method))
            })
            .await?;

            AwaitDeliverySwitchPayment {
                order_id: order.id,
                wait_seconds: i64::from(setting.payment_countdown_seconds),
            }
            .start()
            .await?;

            attach_order_payment_instruction(
                order.id,
                "SW",
                switch_amount,
                order_payment_method,
                None,
                setting.payment_countdown_seconds,
                old_switch_ref,
            )
            .await?;

            load_with_items(order.id).await
        }
        FulfillmentMethod::Pickup => {
            let queue_kind = match params.scheduled_pickup_at {
                Some(scheduled) => {
                    if scheduled <= now.timestamp() {
                        invalid!(scheduled_pickup_at => "Jadwal pengambilan harus di waktu mendatang.");
                    }
                    QueueKind::ScheduledPickup
                }
                None => QueueKind::Now,
            };

            let (updated_order, old_midtrans_ref) = db::transaction(async |tx| {
                lock_order_row(tx, order.id).await?;
                let mut order = Order::query().find_or_fail(order.id).await?;
                if !order.can_switch_fulfillment_method() {
                    invalid!(status => "Ganti metode terkunci mutlak setelah pesanan masuk Proses Pengantaran.");
                }
                if order.fulfillment_method == FulfillmentMethod::Pickup {
                    invalid!(fulfillment_method => "Pesanan sudah menggunakan metode penerimaan tersebut.");
                }
                let refund_pending = order.payment_status == PaymentStatus::Paid && order.delivery_fee > 0;
                let (next_delivery_fee, next_total) = if order.status == OrderStatus::MenungguPembayaran {
                    (0, (order.subtotal - order.discount_amount).max(0))
                } else {
                    (order.delivery_fee, order.total_amount)
                };
                let old_midtrans_ref = (order.status == OrderStatus::MenungguPembayaran
                    && order.payment_provider.as_deref() == Some("midtrans"))
                .then(|| order.payment_reference.clone())
                .flatten();

                if old_midtrans_ref.is_some() {
                    update!(order {
                        fulfillment_method: FulfillmentMethod::Pickup,
                        queue_kind,
                        scheduled_pickup_at: params.scheduled_pickup_at,
                        is_out_of_radius: false,
                        delivery_fee: next_delivery_fee,
                        total_amount: next_total,
                        pending_delivery_switch_expires_at: None::<Timestamp>,
                        delivery_fee_refund_pending: refund_pending,
                        payment_reference: None::<String>,
                        payment_instruction: None::<db::Json<PaymentInstruction>>,
                    })
                    .await?;
                } else {
                    update!(order {
                        fulfillment_method: FulfillmentMethod::Pickup,
                        queue_kind,
                        scheduled_pickup_at: params.scheduled_pickup_at,
                        is_out_of_radius: false,
                        delivery_fee: next_delivery_fee,
                        total_amount: next_total,
                        pending_delivery_switch_expires_at: None::<Timestamp>,
                        delivery_fee_refund_pending: refund_pending,
                    })
                    .await?;
                }

                create!(OrderEvent {
                    order: &order,
                    event_type: "method_switched",
                    from_status: status_str(order.status),
                    to_status: status_str(order.status),
                    actor_type,
                    payload: json!({
                        "from_method": "delivery",
                        "to_method": "pickup",
                        "delivery_fee_refund_pending": refund_pending,
                    }),
                })
                .await?;

                Ok((order, old_midtrans_ref))
            })
            .await?;

            if updated_order.status == OrderStatus::MenungguPembayaran
                && updated_order.payment_method.is_online()
                && updated_order.payment_expires_at.is_some()
            {
                let expiry_seconds =
                    remaining_expiry_seconds(updated_order.payment_expires_at, setting.payment_countdown_seconds);
                attach_order_payment_instruction(
                    updated_order.id,
                    "ORD",
                    updated_order.total_amount,
                    updated_order.payment_method,
                    None,
                    expiry_seconds,
                    old_midtrans_ref,
                )
                .await?;
            } else if let Some(old_ref) = old_midtrans_ref {
                let gateway = payment_gateway_config();
                midtrans::expire_transaction(&gateway, &old_ref).await;
            }

            if updated_order.is_in_kitchen_queue() {
                OrderMethodSwitched {
                    order_id: updated_order.id,
                    public_token: updated_order.public_token,
                    ticket_number: updated_order.ticket_number,
                    formatted_ticket: updated_order.formatted_ticket(),
                    from_method,
                    to_method: FulfillmentMethod::Pickup,
                    delivery_fee: updated_order.delivery_fee,
                    delivery_fee_refund_pending: updated_order.delivery_fee_refund_pending,
                }
                .dispatch()
                .await?;
            }

            load_with_items(updated_order.id).await
        }
    }
}

pub async fn advance_status(
    order: Order,
    to_status: Option<OrderStatus>,
    clear_alerts: bool,
) -> laravel::Result<Order> {
    let from_status = order.status;

    if let Some(target) = to_status
        && !is_allowed_admin_transition(from_status, target)
    {
        invalid!(status => "Perubahan status pesanan tidak diizinkan dari status saat ini.");
    }

    let (updated_order, locked_from_status, status_changed) = db::transaction(async |tx| {
        lock_order_row(tx, order.id).await?;
        let mut order = Order::query().find_or_fail(order.id).await?;
        let current_status = order.status;
        if let Some(target) = to_status
            && !is_allowed_admin_transition(current_status, target)
        {
            invalid!(status => "Perubahan status pesanan tidak diizinkan dari status saat ini.");
        }
        let next_status = to_status.unwrap_or(current_status);
        let changed = next_status != current_status;

        if clear_alerts {
            update!(order {
                status: next_status,
                needs_admin_review: false,
                has_addon_alert: false,
                delivery_fee_refund_pending: false,
            })
            .await?;
        } else {
            update!(order { status: next_status }).await?;
        }

        if changed || clear_alerts {
            create!(OrderEvent {
                order: &order,
                event_type: if changed {
                    "status_changed"
                } else {
                    "alerts_acknowledged"
                },
                from_status: status_str(current_status),
                to_status: status_str(next_status),
                actor_type: ActorType::Admin,
                payload: json!({ "clear_alerts": clear_alerts }),
            })
            .await?;
        }

        Ok((order, current_status, changed))
    })
    .await?;

    if status_changed {
        OrderStatusChanged {
            order_id: updated_order.id,
            public_token: updated_order.public_token,
            ticket_number: updated_order.ticket_number,
            formatted_ticket: updated_order.formatted_ticket(),
            from_status: locked_from_status,
            to_status: updated_order.status,
        }
        .dispatch()
        .await?;
    }

    load_with_items(updated_order.id).await
}

pub async fn set_out_of_radius_fee(order: Order, delivery_fee: i32) -> laravel::Result<Order> {
    if !order.is_out_of_radius || order.status != OrderStatus::MenungguPembayaran {
        invalid!(order => "Ongkir kurir pihak ketiga hanya bisa diatur untuk pesanan luar radius yang belum dibayar.");
    }

    let setting = Setting::current().await?;
    let now = laravel::now();
    let expires_at = now
        .plus(i64::from(setting.payment_countdown_seconds).seconds())
        .timestamp();

    let (old_midtrans_ref, next_total, order_payment_method) = db::transaction(async |tx| {
        lock_order_row(tx, order.id).await?;
        let mut order = Order::query().find_or_fail(order.id).await?;
        if !order.is_out_of_radius || order.status != OrderStatus::MenungguPembayaran {
            invalid!(order => "Ongkir kurir pihak ketiga hanya bisa diatur untuk pesanan luar radius yang belum dibayar.");
        }
        let next_total = (order.subtotal - order.discount_amount + delivery_fee).max(0);
        let old_midtrans_ref = (order.payment_provider.as_deref() == Some("midtrans"))
            .then(|| order.payment_reference.clone())
            .flatten();

        if old_midtrans_ref.is_some() {
            update!(order {
                delivery_fee,
                total_amount: next_total,
                payment_expires_at: expires_at,
                payment_reference: None::<String>,
                payment_instruction: None::<db::Json<PaymentInstruction>>,
            })
            .await?;
        } else {
            update!(order {
                delivery_fee,
                total_amount: next_total,
                payment_expires_at: expires_at,
            })
            .await?;
        }

        create!(OrderEvent {
            order: &order,
            event_type: "out_of_radius_fee_set",
            from_status: "menunggu_pembayaran",
            to_status: "menunggu_pembayaran",
            actor_type: ActorType::Admin,
            payload: json!({
                "delivery_fee": delivery_fee,
                "total_amount": next_total,
                "payment_expires_at": expires_at.to_string(),
            }),
        })
        .await?;

        Ok((old_midtrans_ref, next_total, order.payment_method))
    })
    .await?;

    let wait_seconds = i64::from(setting.payment_countdown_seconds) + i64::from(setting.payment_grace_seconds);
    AwaitOrderPayment {
        order_id: order.id,
        wait_seconds,
    }
    .start()
    .await?;

    attach_order_payment_instruction(
        order.id,
        "ORD",
        next_total,
        order_payment_method,
        None,
        setting.payment_countdown_seconds,
        old_midtrans_ref,
    )
    .await?;

    load_with_items(order.id).await
}

pub async fn find_order_by_payment_reference(reference: &str) -> laravel::Result<Order> {
    if let Some(addon) = OrderAddon::query()
        .filter(OrderAddon::payment_reference.eq(reference))
        .first()
        .await?
    {
        return load_with_items(addon.order_id).await;
    }

    let order = Order::query()
        .filter(Order::payment_reference.eq(reference))
        .first()
        .await?
        .or_abort(404)?;

    load_with_items(order.id).await
}

fn payment_gateway_config() -> PaymentGateway {
    laravel::config().section::<PaymentGateway>().clone()
}

fn frontend_config() -> FrontendConfig {
    laravel::config().section::<FrontendConfig>().clone()
}

fn remaining_expiry_seconds(expires_at: Option<Timestamp>, fallback: i32) -> i32 {
    let cap = fallback.max(60);
    match expires_at {
        Some(expiry) => {
            let secs = expiry.as_second() - laravel::now().timestamp().as_second();
            i32::try_from(secs).unwrap_or(cap).clamp(60, cap)
        }
        None => cap,
    }
}

async fn attach_order_payment_instruction(
    order_id: i64,
    kind: &str,
    amount: i32,
    payment_method: PaymentMethod,
    va_bank: Option<VaBank>,
    expiry_seconds: i32,
    previous_reference: Option<String>,
) -> laravel::Result<()> {
    let gateway = payment_gateway_config();
    if let Some(old_ref) = previous_reference.as_deref() {
        midtrans::expire_transaction(&gateway, old_ref).await;
    }

    if !gateway.is_midtrans_configured() || amount <= 0 {
        return Ok(());
    }

    let order = Order::query().find_or_fail(order_id).await?;
    let frontend = frontend_config();

    let Some((reference, instruction)) = midtrans::create_payment_instruction(
        &gateway,
        &frontend,
        ChargeParams {
            kind,
            record_id: order.id,
            order_public_token: order.public_token,
            gross_amount: amount,
            payment_method,
            va_bank,
            customer_name: &order.customer_name,
            customer_whatsapp: &order.customer_whatsapp,
            expiry_seconds,
        },
    )
    .await?
    else {
        return Ok(());
    };

    let attached = db::transaction(async |tx| {
        lock_order_row(tx, order_id).await?;
        let mut order = Order::query().find_or_fail(order_id).await?;

        let still_matching = if kind == "SW" {
            let expected_switch_amount = if order.payment_status == PaymentStatus::Paid {
                order.delivery_fee
            } else {
                order.total_amount
            };
            order.pending_delivery_switch_expires_at.is_some() && expected_switch_amount == amount
        } else {
            order.status == OrderStatus::MenungguPembayaran
                && order.payment_status == PaymentStatus::Unpaid
                && order.total_amount == amount
        };

        if !still_matching {
            return Ok(false);
        }

        update!(order {
            payment_provider: "midtrans",
            payment_reference: reference.clone(),
            payment_instruction: db::Json(instruction),
        })
        .await?;

        Ok(true)
    })
    .await?;

    if !attached {
        midtrans::expire_transaction(&gateway, &reference).await;
    }

    Ok(())
}

async fn attach_addon_payment_instruction(
    order: &Order,
    addon_id: i64,
    amount: i32,
    payment_method: PaymentMethod,
    va_bank: Option<VaBank>,
    expiry_seconds: i32,
) -> laravel::Result<()> {
    let gateway = payment_gateway_config();
    if !gateway.is_midtrans_configured() || amount <= 0 {
        return Ok(());
    }

    let frontend = frontend_config();

    let Some((reference, instruction)) = midtrans::create_payment_instruction(
        &gateway,
        &frontend,
        ChargeParams {
            kind: "ADD",
            record_id: addon_id,
            order_public_token: order.public_token,
            gross_amount: amount,
            payment_method,
            va_bank,
            customer_name: &order.customer_name,
            customer_whatsapp: &order.customer_whatsapp,
            expiry_seconds,
        },
    )
    .await?
    else {
        return Ok(());
    };

    let attached = db::transaction(async |tx| {
        lock_order_row(tx, order.id).await?;
        let mut addon = OrderAddon::query().find_or_fail(addon_id).await?;

        if addon.status != AddonStatus::PendingPayment || addon.total_amount != amount {
            return Ok(false);
        }

        update!(addon {
            payment_provider: "midtrans",
            payment_reference: reference.clone(),
            payment_instruction: db::Json(instruction),
        })
        .await?;

        Ok(true)
    })
    .await?;

    if !attached {
        midtrans::expire_transaction(&gateway, &reference).await;
    }

    Ok(())
}

pub async fn load_with_items(order_id: i64) -> laravel::Result<Order> {
    Order::query()
        .with((
            Order::items.query(|items| {
                items
                    .order_by(OrderItem::addon_batch.asc())
                    .order_by(OrderItem::id.asc())
            }),
            Order::addons.query(|addons| addons.order_by(OrderAddon::id.asc())),
        ))
        .find_or_fail(order_id)
        .await
}

async fn lock_order_row(tx: &mut Transaction<'_>, order_id: i64) -> laravel::Result<()> {
    db::query!(tx, "SELECT id FROM orders WHERE id = {order_id} FOR UPDATE")
        .statement()
        .await?;

    Ok(())
}

pub async fn allocate_ticket(tx: &mut Transaction<'_>, setting: &Setting) -> laravel::Result<(Date, i32)> {
    let ticket_date = laravel::now().in_tz(STORE_TIMEZONE)?.date();

    // Serialize daily ticket assignment per transaction so concurrent orders never collide.
    db::query!(tx, "SELECT pg_advisory_xact_lock(hashtext('kerso_tandhok_tickets'))")
        .statement()
        .await?;

    let next_number: i32 = if setting.daily_ticket_reset {
        db::query!(
            tx,
            "SELECT (COALESCE(MAX(ticket_number), 0) + 1)::int FROM orders WHERE ticket_date = {ticket_date}"
        )
        .select_one_as()
        .await?
        .unwrap_or(1)
    } else {
        db::query!(tx, "SELECT (COALESCE(MAX(ticket_number), 0) + 1)::int FROM orders")
            .select_one_as()
            .await?
            .unwrap_or(1)
    };

    Ok((ticket_date, next_number))
}

pub async fn waiting_count(order: &Order, setting: &Setting) -> laravel::Result<Option<i64>> {
    if order.status != OrderStatus::PesananDibuat || order.queue_kind != QueueKind::Now {
        return Ok(None);
    }

    let Some(ticket_number) = order.ticket_number else {
        return Ok(None);
    };

    let mut query = Order::query().filter(
        Order::queue_kind.eq(QueueKind::Now)
            & (Order::status.eq(OrderStatus::PesananDibuat) | Order::status.eq(OrderStatus::Memasak))
            & Order::ticket_number.lt(ticket_number),
    );

    if setting.daily_ticket_reset
        && let Some(ticket_date) = order.ticket_date
    {
        query = query.filter(Order::ticket_date.eq(ticket_date));
    }

    let count = query.count().await?;

    Ok(Some(count as i64))
}

fn is_allowed_admin_transition(from: OrderStatus, to: OrderStatus) -> bool {
    matches!(
        (from, to),
        (OrderStatus::MenungguPembayaran, OrderStatus::Dibatalkan)
            | (
                OrderStatus::PesananDibuat,
                OrderStatus::Memasak | OrderStatus::Dibatalkan
            )
            | (
                OrderStatus::Memasak,
                OrderStatus::ProsesPengantaran | OrderStatus::Dibatalkan
            )
            | (OrderStatus::ProsesPengantaran, OrderStatus::Selesai)
    )
}

fn status_str(status: OrderStatus) -> &'static str {
    match status {
        OrderStatus::MenungguPembayaran => "menunggu_pembayaran",
        OrderStatus::PesananDibuat => "pesanan_dibuat",
        OrderStatus::Memasak => "memasak",
        OrderStatus::ProsesPengantaran => "proses_pengantaran",
        OrderStatus::Selesai => "selesai",
        OrderStatus::Dibatalkan => "dibatalkan",
        OrderStatus::Kedaluwarsa => "kedaluwarsa",
    }
}

async fn dispatch_confirmed(order: &Order) -> laravel::Result<()> {
    let Some(ticket_number) = order.ticket_number else {
        return Ok(());
    };

    OrderConfirmed {
        order_id: order.id,
        public_token: order.public_token,
        ticket_number,
        formatted_ticket: format!("#{ticket_number:03}"),
        customer_name: order.customer_name.clone(),
        fulfillment_method: order.fulfillment_method,
        queue_kind: order.queue_kind,
        payment_method: order.payment_method,
        total_amount: order.total_amount,
    }
    .dispatch()
    .await
}

async fn find_webhook_addon(
    addon_public_token: Option<Uuid>,
    order_public_token: Option<Uuid>,
    payment_reference: Option<&str>,
) -> laravel::Result<Option<OrderAddon>> {
    if let Some(token) = addon_public_token {
        let addon = OrderAddon::query()
            .filter(OrderAddon::public_token.eq(token))
            .first()
            .await?
            .or_abort(404)?;

        return Ok(Some(addon));
    }

    if order_public_token.is_none()
        && let Some(reference) = payment_reference
    {
        return OrderAddon::query()
            .filter(OrderAddon::payment_reference.eq(reference))
            .first()
            .await;
    }

    Ok(None)
}

async fn handle_addon_payment_webhook(
    addon: OrderAddon,
    params: PaymentWebhookParams,
) -> laravel::Result<(Order, WebhookOutcome)> {
    if params.status != WebhookPaymentStatus::Paid {
        let expired = expire_addon_if_unpaid(addon.id).await?;
        let reloaded = load_with_items(addon.order_id).await?;
        let outcome = if expired {
            WebhookOutcome::Expired
        } else {
            WebhookOutcome::Ignored
        };

        return Ok((reloaded, outcome));
    }

    let now = laravel::now().timestamp();
    let setting = Setting::current().await?;
    let provider = params.provider;
    let payment_reference = params.payment_reference;
    let paid_amount = params.paid_amount;
    let event_id = params.event_id;

    let (updated_order, outcome, addon_meta) = db::transaction(async |tx| {
        lock_order_row(tx, addon.order_id).await?;
        let mut addon = OrderAddon::query().find_or_fail(addon.id).await?;
        let mut order = Order::query().find_or_fail(addon.order_id).await?;

        if addon.status == AddonStatus::Paid {
            return Ok((order, WebhookOutcome::AlreadyPaid, None));
        }

        if paid_amount != Some(addon.total_amount) {
            invalid!(
                paid_amount => "Nominal pembayaran tambahan tidak sesuai dengan total tagihan."
            );
        }

        let within_addon_limit = setting.max_add_on_count.is_none_or(|limit| order.addon_count < limit);

        if addon.status == AddonStatus::PendingPayment
            && order.status == OrderStatus::PesananDibuat
            && within_addon_limit
        {
            let next_batch = order.addon_count + 1;
            let added_amount = addon.total_amount;
            let added_items_count = addon.items_payload.0.len();

            let Some(next_subtotal) = order.subtotal.checked_add(added_amount) else {
                invalid!(items => "Subtotal pesanan melebihi batas.");
            };
            let Some(next_total) = next_subtotal
                .checked_sub(order.discount_amount)
                .and_then(|v| v.checked_add(order.delivery_fee))
            else {
                invalid!(items => "Total pesanan melebihi batas.");
            };

            for item in &addon.items_payload.0 {
                create!(OrderItem {
                    order: &order,
                    menu_id: item.menu_id,
                    menu_variant_id: item.menu_variant_id,
                    menu_name: item.menu_name.clone(),
                    variant_name: item.variant_name.clone(),
                    unit_price: item.unit_price,
                    quantity: item.quantity,
                    line_total: item.line_total,
                    notes: item.notes.clone(),
                    addon_batch: next_batch,
                })
                .await?;
            }

            update!(order {
                subtotal: next_subtotal,
                total_amount: next_total,
                addon_count: next_batch,
                has_addon_alert: true,
            })
            .await?;

            update!(addon {
                status: AddonStatus::Paid,
                payment_provider: provider.clone(),
                payment_reference: payment_reference.clone().or_else(|| addon.payment_reference.clone()),
                payment_instruction: None::<db::Json<PaymentInstruction>>,
                paid_at: now,
                addon_batch: next_batch,
            })
            .await?;

            create!(OrderEvent {
                order: &order,
                event_type: "addon_added",
                from_status: "pesanan_dibuat",
                to_status: "pesanan_dibuat",
                actor_type: ActorType::Webhook,
                payload: json!({
                    "addon_public_token": addon.public_token,
                    "addon_batch": next_batch,
                    "added_items_count": added_items_count,
                    "added_amount": added_amount,
                    "total_amount": next_total,
                    "provider": provider,
                    "payment_reference": addon.payment_reference,
                    "paid_amount": paid_amount,
                    "event_id": event_id,
                }),
            })
            .await?;

            return Ok((
                order,
                WebhookOutcome::AddonConfirmed,
                Some((next_batch, added_items_count, added_amount)),
            ));
        }

        // Add-on paid after expiration or after kitchen already started cooking: flag Perlu Cek Admin.
        let current_status = status_str(order.status);

        update!(addon {
            status: AddonStatus::NeedsAdminReview,
            payment_provider: provider.clone(),
            payment_reference: payment_reference.clone().or_else(|| addon.payment_reference.clone()),
            paid_at: now,
        })
        .await?;

        update!(order {
            needs_admin_review: true,
        })
        .await?;

        create!(OrderEvent {
            order: &order,
            event_type: "addon_late_payment_review",
            from_status: current_status,
            to_status: current_status,
            actor_type: ActorType::Webhook,
            payload: json!({
                "addon_public_token": addon.public_token,
                "provider": provider,
                "payment_reference": addon.payment_reference,
                "addon_total": addon.total_amount,
                "paid_amount": paid_amount,
                "event_id": event_id,
            }),
        })
        .await?;

        Ok((order, WebhookOutcome::FlaggedLatePayment, None))
    })
    .await?;

    match outcome {
        WebhookOutcome::AddonConfirmed => {
            if let Some((addon_batch, added_items_count, added_amount)) = addon_meta {
                OrderAddonAdded {
                    order_id: updated_order.id,
                    public_token: updated_order.public_token,
                    ticket_number: updated_order.ticket_number,
                    formatted_ticket: updated_order.formatted_ticket(),
                    addon_batch,
                    added_items_count,
                    added_amount,
                    total_amount: updated_order.total_amount,
                }
                .dispatch()
                .await?;
            }
        }
        WebhookOutcome::FlaggedLatePayment => {
            OrderLatePaymentFlagged {
                order_id: updated_order.id,
                public_token: updated_order.public_token,
                customer_name: updated_order.customer_name.clone(),
                customer_whatsapp: updated_order.customer_whatsapp.clone(),
                payment_provider: updated_order.payment_provider.clone(),
                payment_reference: updated_order.payment_reference.clone(),
                total_amount: updated_order.total_amount,
            }
            .dispatch()
            .await?;
        }
        _ => {}
    }

    let loaded = load_with_items(updated_order.id).await?;

    Ok((loaded, outcome))
}

async fn find_webhook_order(
    order_public_token: Option<Uuid>,
    payment_reference: Option<&str>,
) -> laravel::Result<Order> {
    if let Some(token) = order_public_token
        && let Some(order) = Order::query().filter(Order::public_token.eq(token)).first().await?
    {
        return Ok(order);
    }

    if let Some(reference) = payment_reference
        && let Some(order) = Order::query()
            .filter(Order::payment_reference.eq(reference))
            .first()
            .await?
    {
        return Ok(order);
    }

    Err(laravel::abort(404))
}

async fn prepare_items(items: &[OrderItemInput]) -> laravel::Result<(Vec<PreparedOrderItem>, i32)> {
    let mut errors = InvalidInput::new();
    let mut prepared = Vec::with_capacity(items.len());
    let mut subtotal: i32 = 0;

    for (index, item) in items.iter().enumerate() {
        let Some(menu) = Menu::query().filter(Menu::id.eq(item.menu_id)).first().await? else {
            errors.add(format!("items.{index}.menu_id"), "Menu tidak ditemukan.");
            continue;
        };

        if !menu.is_active {
            errors.add(format!("items.{index}.menu_id"), "Menu tidak aktif.");
            continue;
        }

        if !menu.is_available {
            errors.add(format!("items.{index}.menu_id"), "Stok menu sedang habis.");
            continue;
        }

        let (variant_name, price_delta) = match item.menu_variant_id {
            Some(variant_id) => {
                let Some(variant) = MenuVariant::query()
                    .filter(MenuVariant::id.eq(variant_id))
                    .first()
                    .await?
                else {
                    errors.add(format!("items.{index}.menu_variant_id"), "Varian menu tidak ditemukan.");
                    continue;
                };

                if variant.menu_id != menu.id {
                    errors.add(
                        format!("items.{index}.menu_variant_id"),
                        "Varian tidak sesuai dengan menu yang dipilih.",
                    );
                    continue;
                }

                if !variant.is_available {
                    errors.add(format!("items.{index}.menu_variant_id"), "Stok varian sedang habis.");
                    continue;
                }

                (Some(variant.name), variant.price_delta)
            }
            None => (None, 0),
        };

        let unit_price = (menu.base_price + price_delta).max(0);
        let Some(line_total) = unit_price.checked_mul(item.quantity) else {
            errors.add(format!("items.{index}.quantity"), "Jumlah item terlalu besar.");
            continue;
        };

        let Some(next_subtotal) = subtotal.checked_add(line_total) else {
            errors.add("items", "Subtotal pesanan melebihi batas.");
            continue;
        };
        subtotal = next_subtotal;

        prepared.push(PreparedOrderItem {
            menu_id: menu.id,
            menu_variant_id: item.menu_variant_id,
            menu_name: menu.name,
            variant_name,
            unit_price,
            quantity: item.quantity,
            line_total,
            notes: item.notes.clone(),
        });
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok((prepared, subtotal))
}
