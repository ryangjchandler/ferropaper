use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("log_entries", |table| {
            table.id();
            table.foreign_id("device_id").constrained().cascade_on_delete();
            table.string("source");
            table.text("message");
            table.json("details");
            table.timestamp("created_at");
            table.index(["device_id", "created_at"]);
        })
        .await
}
