use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("playlist_switches", |table| {
            table.id();
            table.foreign_id("device_id").constrained().cascade_on_delete();
            table.foreign_id("saved_playlist_id").constrained().cascade_on_delete();
            table.time("time");
            table.json("days");
            table.timestamp("checked_at");
            table.timestamps();
        })
        .await
}
