use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("menu_variants", |table| {
            table.id();
            table.foreign_id("menu_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("group_name").nullable();
            table.integer("price_delta").default(0);
            table.boolean("is_default").default(false);
            table.boolean("is_available").default(true);
            table.integer("sort_order").default(0);
            table.timestamps();

            table.index(["menu_id", "sort_order"]);
        })
        .await
}
