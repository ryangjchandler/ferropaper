use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.time("quiet_from").nullable();
            table.time("quiet_until").nullable();
            table.timestamp("asleep_until").nullable();
        })
        .await
}
