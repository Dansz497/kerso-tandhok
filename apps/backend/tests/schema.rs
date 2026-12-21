use app::models::{
    ActorType, FulfillmentMethod, Menu, MenuCategory, MenuVariant, Order, OrderEvent, OrderItem,
    OrderStatus, PaymentMethod, PaymentStatus, QueueKind, Setting, User,
};
use laravel::model::{create, update};
use laravel::str;
use laravel::testing::prelude::*;

#[laravel::test]
async fn settings_calculate_proportional_delivery_fee(_app: Application) -> laravel::Result<()> {
    let setting = create!(Setting {}).await?;

    assert_eq!(setting.store_name, "Kerso Tandhok");
    assert!(setting.is_open);
    assert_eq!(setting.delivery_rate_per_km, 4000);
    assert_eq!(setting.max_delivery_radius_meters, 4000);
    assert_eq!(setting.payment_countdown_seconds, 600);
    assert_eq!(setting.payment_grace_seconds, 120);

    assert_eq!(setting.delivery_fee_for_meters(10), 40);
    assert_eq!(setting.delivery_fee_for_meters(500), 2000);
    assert_eq!(setting.delivery_fee_for_meters(1000), 4000);
    assert_eq!(setting.delivery_fee_for_meters(4000), 16000);
    assert!(!setting.is_out_of_radius(4000));
    assert!(setting.is_out_of_radius(4001));

    Ok(())
}

#[laravel::test]
async fn dynamic_catalog_and_guest_order_persist_in_postgres(
    _app: Application,
) -> laravel::Result<()> {
    let menu = create!(Menu {
        name: "Soto",
        slug: "soto",
        category: MenuCategory::Makanan,
        base_price: 0,
        badge: "Best Seller",
    })
    .await?;

    let variant = create!(MenuVariant {
        menu: &menu,
        name: "Porsi Biasa",
        group_name: "Porsi",
        price_delta: 0,
        is_default: true,
    })
    .await?;

    let loaded_menu = Menu::query()
        .with(Menu::variants)
        .find_or_fail(menu.id)
        .await?;
    assert_eq!(loaded_menu.variants.len(), 1);
    assert_eq!(loaded_menu.variants[0].id, variant.id);

    let mut order = create!(Order {
        public_token: str::uuid7(),
        customer_name: "Budi",
        customer_whatsapp: "081234567890",
        fulfillment_method: FulfillmentMethod::Delivery,
        delivery_distance_meters: 500,
        delivery_fee: 2000,
        subtotal: 0,
        total_amount: 2000,
        payment_method: PaymentMethod::Qris,
    })
    .await?;

    assert!(order.user_id.is_none());
    assert_eq!(order.status, OrderStatus::MenungguPembayaran);
    assert_eq!(order.queue_kind, QueueKind::Now);
    assert_eq!(order.payment_status, PaymentStatus::Unpaid);
    assert!(!order.is_in_kitchen_queue());
    assert!(order.can_add_items_on_same_ticket(PaymentMethod::Qris, Some(1)));
    assert!(order.can_switch_fulfillment_method());

    create!(OrderItem {
        order: &order,
        menu: &menu,
        menu_variant: &variant,
        menu_name: "Soto",
        variant_name: "Porsi Biasa",
        unit_price: 0,
        quantity: 2,
        line_total: 0,
        notes: "Tanpa seledri",
    })
    .await?;

    create!(OrderEvent {
        order: &order,
        event_type: "order_created",
        to_status: "menunggu_pembayaran",
        actor_type: ActorType::Guest,
        payload: json!({ "distance_meters": 500 }),
    })
    .await?;

    update!(order {
        status: OrderStatus::PesananDibuat,
        payment_status: PaymentStatus::Paid,
        ticket_number: 1,
    })
    .await?;

    assert_eq!(order.formatted_ticket().as_deref(), Some("#001"));
    assert!(order.is_in_kitchen_queue());
    assert!(order.can_add_items_on_same_ticket(PaymentMethod::Qris, Some(1)));
    assert!(!order.can_add_items_on_same_ticket(PaymentMethod::CashOnPickup, Some(1)));
    assert!(order.can_switch_fulfillment_method());

    update!(order {
        status: OrderStatus::Memasak,
    })
    .await?;
    assert!(!order.can_add_items_on_same_ticket(PaymentMethod::Qris, Some(1)));
    assert!(order.can_switch_fulfillment_method());

    update!(order {
        status: OrderStatus::ProsesPengantaran,
    })
    .await?;
    assert!(!order.can_switch_fulfillment_method());

    let loaded_order = Order::query()
        .with((Order::items, Order::events))
        .find_or_fail(order.id)
        .await?;
    assert_eq!(loaded_order.items.len(), 1);
    assert_eq!(loaded_order.events.len(), 1);

    Ok(())
}

#[laravel::test]
async fn admin_websocket_channel_blocks_guests_and_non_admins(
    app: Application,
) -> laravel::Result<()> {
    let payload = json!({
        "channel_name": "private-admin.orders",
        "socket_id": "1234.5678",
    });

    app.post("/broadcasting/auth")
        .json(&payload)
        .await
        .assert_forbidden();

    let member = User::factory().create().await?;
    app.post("/broadcasting/auth")
        .acting_as(&member)
        .json(&payload)
        .await
        .assert_forbidden();

    Ok(())
}

fn app_with_reverb() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "kerso-test"),
            ("REVERB_APP_KEY", "kerso-test-key"),
            ("REVERB_APP_SECRET", "kerso-test-secret"),
        ])
        .create()
}

#[laravel::test(app = app_with_reverb)]
async fn admin_websocket_channel_authorizes_admins(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/broadcasting/auth")
        .acting_as(&admin)
        .json(json!({
            "channel_name": "private-admin.orders",
            "socket_id": "1234.5678",
        }))
        .await
        .assert_ok()
        .assert_json_matches(|json| json.has("auth").etc());

    Ok(())
}
