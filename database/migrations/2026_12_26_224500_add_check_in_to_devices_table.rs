use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.string("model").nullable();
            table.integer("width").nullable();
            table.integer("height").nullable();
            table.string("last_screen").nullable();
            table.timestamp("last_seen_at").nullable();
        })
        .await
}
