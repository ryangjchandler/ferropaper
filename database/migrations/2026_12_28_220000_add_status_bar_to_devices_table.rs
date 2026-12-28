use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.boolean("shows_status_bar").default(false);
            table.json("status_bar").nullable();
        })
        .await
}
