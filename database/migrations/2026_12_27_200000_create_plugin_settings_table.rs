use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plugin_settings", |table| {
            table.id();
            table.foreign_id("device_id").constrained().cascade_on_delete();
            table.string("plugin");
            table.json("choices");
            table.timestamps();
            table.unique(["device_id", "plugin"]);
        })
        .await
}
