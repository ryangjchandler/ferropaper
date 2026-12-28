use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("playlist_switches", |table| {
            table
                .foreign_id("returns_to_id")
                .nullable()
                .references("saved_playlists")
                .null_on_delete();
        })
        .await
}
