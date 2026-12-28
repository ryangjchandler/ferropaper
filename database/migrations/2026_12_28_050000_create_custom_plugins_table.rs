use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("custom_plugins", |table| {
            table.id();
            table.string("name").unique();
            table.medium_text("code");
            table.timestamps();
        })
        .await
}
