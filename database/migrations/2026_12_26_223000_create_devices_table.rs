use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("devices", |table| {
            table.id();
            table.string("mac_address").unique();
            table.string("friendly_id").unique();
            table.string("api_key");
            table.timestamps();
        })
        .await
}
