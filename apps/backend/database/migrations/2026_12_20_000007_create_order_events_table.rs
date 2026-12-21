use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_events", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.string("event_type");
            table.string("from_status").nullable();
            table.string("to_status").nullable();
            table
                .enumeration("actor_type", ["guest", "member", "admin", "webhook", "system"])
                .default("system");
            table.jsonb("payload").nullable();
            table.timestamp("created_at").use_current();

            table.index(["order_id", "created_at"]);
        })
        .await
}
