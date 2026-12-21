use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |table| {
            table.jsonb("payment_instruction").nullable();
        })
        .await?;

    tx.schema()
        .alter("order_addons", |table| {
            table.jsonb("payment_instruction").nullable();
        })
        .await
}
