use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("check_ins", |table| {
            table.id();
            table.foreign_id("device_id").constrained().cascade_on_delete();
            table.foreign_id("playlist_item_id").nullable().constrained().null_on_delete();
            table.string("screen");
            table.string("trigger").nullable();
            table.json("passed_over");
            table.integer("refresh_rate");
            table.integer("battery_percent").nullable();
            table.integer("wifi_signal").nullable();
            table.timestamp("created_at");
            table.index(["device_id", "created_at"]);
        })
        .await
}
