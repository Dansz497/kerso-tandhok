use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("settings", |table| {
            table.id();
            table.string("store_name").default("Kerso Tandhok");
            table.boolean("is_open").default(true);
            table.double("store_lat").nullable();
            table.double("store_lng").nullable();
            table.integer("delivery_rate_per_km").default(4000);
            table.integer("max_delivery_radius_meters").default(4000);
            table.integer("payment_countdown_seconds").default(600);
            table.integer("payment_grace_seconds").default(120);
            table.small_integer("max_add_on_count").nullable().default(1);
            table.boolean("daily_ticket_reset").default(true);
            table.string("admin_whatsapp").nullable();
            table.string("open_hours_text").nullable();
            table.timestamps();

            table.check("settings_delivery_rate_check", col("delivery_rate_per_km").ge(0));
            table.check("settings_radius_check", col("max_delivery_radius_meters").gt(0));
            table.check("settings_countdown_check", col("payment_countdown_seconds").gt(0));
            table.check("settings_grace_check", col("payment_grace_seconds").ge(0));
        })
        .await
}
