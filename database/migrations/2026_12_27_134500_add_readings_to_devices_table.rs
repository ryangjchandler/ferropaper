use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.double("battery_voltage").nullable();
            table.integer("battery_percent").nullable();
            table.boolean("is_charging").nullable();
            table.integer("wifi_signal").nullable();
            table.string("firmware_version").nullable();
        })
        .await
}
