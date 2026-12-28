use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("playlist_items", |table| {
            table.json("look").nullable();
        })
        .await
}
