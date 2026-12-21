use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_items", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.foreign_id("menu_id").nullable().constrained().null_on_delete();
            table
                .foreign_id("menu_variant_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.string("menu_name");
            table.string("variant_name").nullable();
            table.integer("unit_price");
            table.integer("quantity");
            table.integer("line_total");
            table.string("notes").nullable();
            table.small_integer("addon_batch").default(0);
            table.timestamps();

            table.check("order_items_unit_price_check", col("unit_price").ge(0));
            table.check("order_items_quantity_check", col("quantity").gt(0));
            table.check("order_items_line_total_check", col("line_total").ge(0));
            table.check("order_items_addon_batch_check", col("addon_batch").ge(0));
            table.index(["order_id", "addon_batch"]);
        })
        .await
}
