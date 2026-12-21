use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.id();
            table.uuid("public_token").unique();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.date("ticket_date").nullable();
            table.integer("ticket_number").nullable();
            table.string("customer_name");
            table.string("customer_whatsapp");
            table.enumeration("fulfillment_method", ["pickup", "delivery"]);
            table
                .enumeration("queue_kind", ["now", "scheduled_pickup"])
                .default("now");
            table.timestamp("scheduled_pickup_at").nullable();
            table.text("delivery_address").nullable();
            table.double("delivery_lat").nullable();
            table.double("delivery_lng").nullable();
            table.integer("delivery_distance_meters").nullable();
            table.boolean("is_out_of_radius").default(false);
            table.integer("delivery_fee").default(0);
            table.integer("subtotal").default(0);
            table.integer("discount_amount").default(0);
            table.integer("total_amount").default(0);
            table.enumeration("payment_method", ["qris", "ewallet", "va", "cash_on_pickup"]);
            table
                .enumeration(
                    "payment_status",
                    [
                        "unpaid",
                        "paid",
                        "expired",
                        "needs_admin_review",
                        "cash_on_pickup",
                        "refunded",
                    ],
                )
                .default("unpaid");
            table.string("payment_provider").nullable();
            table.string("payment_reference").nullable().index();
            table.timestamp("payment_expires_at").nullable();
            table.timestamp("paid_at").nullable();
            table
                .enumeration(
                    "status",
                    [
                        "menunggu_pembayaran",
                        "pesanan_dibuat",
                        "memasak",
                        "proses_pengantaran",
                        "selesai",
                        "dibatalkan",
                        "kedaluwarsa",
                    ],
                )
                .default("menunggu_pembayaran");
            table.boolean("needs_admin_review").default(false);
            table.boolean("has_addon_alert").default(false);
            table.small_integer("addon_count").default(0);
            table
                .timestamp("pending_delivery_switch_expires_at")
                .nullable();
            table.boolean("delivery_fee_refund_pending").default(false);
            table.text("notes").nullable();
            table.timestamps();

            table.check("orders_delivery_fee_check", col("delivery_fee").ge(0));
            table.check("orders_subtotal_check", col("subtotal").ge(0));
            table.check("orders_discount_check", col("discount_amount").ge(0));
            table.check("orders_total_check", col("total_amount").ge(0));
            table.check("orders_addon_count_check", col("addon_count").ge(0));
            table.unique(["ticket_date", "ticket_number"]);
            table.index(["status", "queue_kind", "ticket_date", "ticket_number"]);
            table.index(["payment_status", "payment_expires_at"]);
        })
        .await
}
