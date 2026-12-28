use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table
                .foreign_id("saved_playlist_id")
                .nullable()
                .constrained()
                .null_on_delete();
        })
        .await
}
