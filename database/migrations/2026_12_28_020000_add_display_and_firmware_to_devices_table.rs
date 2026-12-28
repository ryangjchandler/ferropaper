use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.integer("rotation").default(0);
            table.integer("bit_depth").nullable();
            table.string("text_scale").default("regular");
            table.boolean("is_dark").default(false);
            table.boolean("always_refreshes_fully").default(false);
            table.string("temperature_profile").default("default");
            table.boolean("updates_firmware").default(false);
            table.timestamp("firmware_offered_at").nullable();
        })
        .await
}
