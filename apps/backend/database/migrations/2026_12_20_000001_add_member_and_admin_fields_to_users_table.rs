use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("password").nullable().change();
            table.string("whatsapp").nullable().unique();
            table.string("provider").nullable();
            table.string("provider_id").nullable();
            table.boolean("is_admin").default(false);

            table.unique(["provider", "provider_id"]);
        })
        .await
}
