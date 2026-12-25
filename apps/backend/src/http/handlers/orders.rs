use laravel::auth::Auth;
use laravel::http::Created;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};
use serde::Serialize;

use crate::actions::midtrans::VaBank;
use crate::actions::orders::{self, CreateOrderParams, OrderItemInput};
use crate::models::{
    AddonStatus, FulfillmentMethod, Order, OrderAddon, OrderItem, OrderStatus, PaymentInstruction, PaymentMethod,
    PaymentStatus, PendingAddonItem, QueueKind, Setting, User,
};

#[derive(Serialize)]
pub struct OrderDetailResponse {
    pub data: OrderResource,
}

#[derive(Serialize)]
pub struct OrderResource {
    pub public_token: Uuid,
    pub ticket_number: Option<i32>,
    pub formatted_ticket: Option<String>,
    pub ticket_date: Option<Date>,
    pub status: OrderStatus,
    pub fulfillment_method: FulfillmentMethod,
    pub queue_kind: QueueKind,
    pub scheduled_pickup_at: Option<Timestamp>,
    pub waiting_count: Option<i64>,
    pub customer_name: String,
    pub customer_whatsapp: String,
    pub delivery: OrderDeliveryResource,
    pub pricing: OrderPricingResource,
    pub payment: OrderPaymentResource,
    pub alerts: OrderAlertsResource,
    pub actions: OrderActionsResource,
    pub notes: Option<String>,
    pub items: Vec<OrderItemResource>,
    pub pending_addon: Option<OrderAddonResource>,
    pub addons: Vec<OrderAddonResource>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Serialize)]
pub struct OrderDeliveryResource {
    pub address: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub distance_meters: Option<i32>,
    pub is_out_of_radius: bool,
    pub fee: i32,
    pub fee_refund_pending: bool,
    pub pending_switch_expires_at: Option<Timestamp>,
}

#[derive(Serialize)]
pub struct OrderPricingResource {
    pub currency: &'static str,
    pub subtotal: i32,
    pub discount_amount: i32,
    pub delivery_fee: i32,
    pub total_amount: i32,
}

#[derive(Serialize)]
pub struct OrderPaymentResource {
    pub method: PaymentMethod,
    pub status: PaymentStatus,
    pub expires_at: Option<Timestamp>,
    pub paid_at: Option<Timestamp>,
    pub instruction: Option<PaymentInstruction>,
}

#[derive(Serialize)]
pub struct OrderAlertsResource {
    pub needs_admin_review: bool,
    pub has_addon_alert: bool,
    pub addon_count: i16,
}

#[derive(Serialize)]
pub struct OrderActionsResource {
    pub can_add_items_same_ticket: bool,
    pub can_switch_fulfillment_method: bool,
    pub can_cancel: bool,
    pub is_in_kitchen_queue: bool,
    pub requires_admin_whatsapp_for_radius: bool,
}

#[derive(Serialize)]
pub struct OrderItemResource {
    pub id: i64,
    pub menu_id: Option<i64>,
    pub menu_variant_id: Option<i64>,
    pub menu_name: String,
    pub variant_name: Option<String>,
    pub unit_price: i32,
    pub quantity: i32,
    pub line_total: i32,
    pub notes: Option<String>,
    pub addon_batch: i16,
}

impl From<&OrderItem> for OrderItemResource {
    fn from(item: &OrderItem) -> Self {
        Self {
            id: item.id,
            menu_id: item.menu_id,
            menu_variant_id: item.menu_variant_id,
            menu_name: item.menu_name.clone(),
            variant_name: item.variant_name.clone(),
            unit_price: item.unit_price,
            quantity: item.quantity,
            line_total: item.line_total,
            notes: item.notes.clone(),
            addon_batch: item.addon_batch,
        }
    }
}

#[derive(Serialize)]
pub struct OrderAddonResource {
    pub public_token: Uuid,
    pub status: AddonStatus,
    pub payment_method: PaymentMethod,
    pub currency: &'static str,
    pub total_amount: i32,
    pub expires_at: Timestamp,
    pub paid_at: Option<Timestamp>,
    pub addon_batch: Option<i16>,
    pub payment_instruction: Option<PaymentInstruction>,
    pub items: Vec<PendingAddonItem>,
}

impl From<&OrderAddon> for OrderAddonResource {
    fn from(addon: &OrderAddon) -> Self {
        let payment_instruction = if addon.status == AddonStatus::PendingPayment {
            Some(
                addon
                    .payment_instruction
                    .as_ref()
                    .map(|instruction| instruction.0.clone())
                    .unwrap_or_else(|| {
                        PaymentInstruction::gateway_unavailable(
                            addon.payment_provider.clone(),
                            addon.payment_reference.clone(),
                        )
                    }),
            )
        } else {
            None
        };

        Self {
            public_token: addon.public_token,
            status: addon.status,
            payment_method: addon.payment_method,
            currency: "IDR",
            total_amount: addon.total_amount,
            expires_at: addon.expires_at,
            paid_at: addon.paid_at,
            addon_batch: addon.addon_batch,
            payment_instruction,
            items: addon.items_payload.0.clone(),
        }
    }
}

impl OrderResource {
    pub fn from_model(order: Order, waiting_count: Option<i64>, setting: &Setting) -> Self {
        let formatted_ticket = order.formatted_ticket();
        let has_pending_addon = order
            .addons
            .iter()
            .any(|addon| addon.status == AddonStatus::PendingPayment);
        let can_add_items_same_ticket =
            !has_pending_addon && order.can_add_items_on_same_ticket(order.payment_method, setting.max_add_on_count);
        let can_switch_fulfillment_method = order.can_switch_fulfillment_method();
        let can_cancel = order.can_cancel();
        let is_in_kitchen_queue = order.is_in_kitchen_queue();
        let requires_admin_whatsapp_for_radius =
            order.is_out_of_radius && order.status == OrderStatus::MenungguPembayaran;
        let has_payable_online_bill = (order.status == OrderStatus::MenungguPembayaran
            && order.payment_method.is_online()
            && order.payment_expires_at.is_some())
            || order.pending_delivery_switch_expires_at.is_some();
        let payment_instruction = if has_payable_online_bill {
            Some(
                order
                    .payment_instruction
                    .as_ref()
                    .map(|instruction| instruction.0.clone())
                    .unwrap_or_else(|| {
                        PaymentInstruction::gateway_unavailable(
                            order.payment_provider.clone(),
                            order.payment_reference.clone(),
                        )
                    }),
            )
        } else {
            None
        };
        let items = order.items.iter().map(OrderItemResource::from).collect();
        let pending_addon = order
            .addons
            .iter()
            .rev()
            .find(|addon| addon.status == AddonStatus::PendingPayment)
            .map(OrderAddonResource::from);
        let addons = order.addons.iter().map(OrderAddonResource::from).collect();

        Self {
            public_token: order.public_token,
            ticket_number: order.ticket_number,
            formatted_ticket,
            ticket_date: order.ticket_date,
            status: order.status,
            fulfillment_method: order.fulfillment_method,
            queue_kind: order.queue_kind,
            scheduled_pickup_at: order.scheduled_pickup_at,
            waiting_count,
            customer_name: order.customer_name,
            customer_whatsapp: order.customer_whatsapp,
            delivery: OrderDeliveryResource {
                address: order.delivery_address,
                lat: order.delivery_lat,
                lng: order.delivery_lng,
                distance_meters: order.delivery_distance_meters,
                is_out_of_radius: order.is_out_of_radius,
                fee: order.delivery_fee,
                fee_refund_pending: order.delivery_fee_refund_pending,
                pending_switch_expires_at: order.pending_delivery_switch_expires_at,
            },
            pricing: OrderPricingResource {
                currency: "IDR",
                subtotal: order.subtotal,
                discount_amount: order.discount_amount,
                delivery_fee: order.delivery_fee,
                total_amount: order.total_amount,
            },
            payment: OrderPaymentResource {
                method: order.payment_method,
                status: order.payment_status,
                expires_at: order.payment_expires_at,
                paid_at: order.paid_at,
                instruction: payment_instruction,
            },
            alerts: OrderAlertsResource {
                needs_admin_review: order.needs_admin_review,
                has_addon_alert: order.has_addon_alert,
                addon_count: order.addon_count,
            },
            actions: OrderActionsResource {
                can_add_items_same_ticket,
                can_switch_fulfillment_method,
                can_cancel,
                is_in_kitchen_queue,
                requires_admin_whatsapp_for_radius,
            },
            notes: order.notes,
            items,
            pending_addon,
            addons,
            created_at: order.created_at,
            updated_at: order.updated_at,
        }
    }
}

#[laravel::input]
pub struct StoreOrderItem {
    #[validate(min_value(1))]
    pub menu_id: i64,
    #[validate(min_value(1))]
    pub menu_variant_id: Option<i64>,
    #[validate(min_value(1), max_value(99))]
    pub quantity: i32,
    #[validate(max_length(255))]
    pub notes: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreOrder {
    #[validate(required, max_length(100))]
    pub customer_name: String,
    #[validate(required, max_length(32))]
    pub customer_whatsapp: String,
    pub fulfillment_method: FulfillmentMethod,
    pub payment_method: PaymentMethod,
    pub va_bank: Option<VaBank>,
    pub scheduled_pickup_at: Option<Timestamp>,
    #[validate(max_length(500))]
    pub delivery_address: Option<String>,
    #[validate(between(-90.0, 90.0))]
    pub delivery_lat: Option<f64>,
    #[validate(between(-180.0, 180.0))]
    pub delivery_lng: Option<f64>,
    #[validate(max_length(500))]
    pub notes: Option<String>,
    #[validate(required, min_items(1), max_items(50))]
    pub items: Vec<StoreOrderItem>,
}

pub async fn store(auth: Auth<User>, Valid(form): Valid<StoreOrder>) -> laravel::Result<Created<OrderDetailResponse>> {
    let user_id = auth.user().await?.map(|user| user.id);

    let order = orders::create(CreateOrderParams {
        user_id,
        customer_name: form.customer_name,
        customer_whatsapp: form.customer_whatsapp,
        fulfillment_method: form.fulfillment_method,
        payment_method: form.payment_method,
        va_bank: form.va_bank,
        scheduled_pickup_at: form.scheduled_pickup_at,
        delivery_address: form.delivery_address,
        delivery_lat: form.delivery_lat,
        delivery_lng: form.delivery_lng,
        notes: form.notes,
        items: form
            .items
            .into_iter()
            .map(|item| OrderItemInput {
                menu_id: item.menu_id,
                menu_variant_id: item.menu_variant_id,
                quantity: item.quantity,
                notes: item.notes,
            })
            .collect(),
    })
    .await?;

    let setting = Setting::current().await?;
    let waiting = orders::waiting_count(&order, &setting).await?;

    Ok(Created(OrderDetailResponse {
        data: OrderResource::from_model(order, waiting, &setting),
    }))
}

pub async fn show(order: Order) -> laravel::Result<Json<OrderDetailResponse>> {
    let setting = Setting::current().await?;
    let order = orders::load_with_items(order.id).await?;
    let waiting = orders::waiting_count(&order, &setting).await?;

    Ok(Json(OrderDetailResponse {
        data: OrderResource::from_model(order, waiting, &setting),
    }))
}
