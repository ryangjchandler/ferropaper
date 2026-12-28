use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.integer("custom_width").nullable();
            table.integer("custom_height").nullable();
        })
        .await
}
