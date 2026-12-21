use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_addons", |table| {
            table.id();
            table.uuid("public_token").unique();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.enumeration("payment_method", ["qris", "ewallet", "va"]);
            table
                .enumeration(
                    "status",
                    ["pending_payment", "paid", "expired", "needs_admin_review"],
                )
                .default("pending_payment");
            table.integer("total_amount");
            table.jsonb("items_payload");
            table.string("payment_provider").nullable();
            table.string("payment_reference").nullable().index();
            table.timestamp("expires_at");
            table.timestamp("paid_at").nullable();
            table.small_integer("addon_batch").nullable();
            table.timestamps();

            table.check("order_addons_total_check", col("total_amount").ge(0));
            table.index(["order_id", "status"]);
            table.index(["status", "expires_at"]);
        })
        .await
}
