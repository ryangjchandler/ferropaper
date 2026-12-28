use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.string("name").nullable();
            table.integer("stale_after_days").nullable();
        })
        .await
}
