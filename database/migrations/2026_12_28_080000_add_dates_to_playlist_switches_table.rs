use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("playlist_switches", |table| {
            table.json("dates").nullable();
        })
        .await
}
