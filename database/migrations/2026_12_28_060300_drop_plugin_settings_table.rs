use laravel::db::Transaction;

/// Playlist items hold these since `move_plugins_to_playlist_items`.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().drop("plugin_settings").await
}
