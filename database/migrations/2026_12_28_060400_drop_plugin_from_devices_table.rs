use laravel::db::Transaction;

/// Playlist items hold this since `move_plugins_to_playlist_items`.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.drop_column("plugin");
        })
        .await
}
