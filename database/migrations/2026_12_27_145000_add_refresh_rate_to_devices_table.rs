use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.integer("refresh_rate").default(300);
            table.timestamp("due_at").nullable();
        })
        .await
}
