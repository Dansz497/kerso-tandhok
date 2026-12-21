use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("menus", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.enumeration("category", ["makanan", "minuman"]);
            table.text("description").nullable();
            table.integer("base_price").default(0);
            table.string("badge").nullable();
            table.string("image_url").nullable();
            table.boolean("is_available").default(true);
            table.boolean("is_active").default(true);
            table.integer("sort_order").default(0);
            table.timestamps();

            table.check("menus_base_price_check", col("base_price").ge(0));
            table.index(["is_active", "category", "sort_order"]);
        })
        .await
}
