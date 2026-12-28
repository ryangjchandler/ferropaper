use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.string("special_function").default("none");
            table
                .foreign_id("guest_item_id")
                .nullable()
                .references("playlist_items")
                .null_on_delete();
            table.integer("guest_minutes").default(60);
            table.timestamp("guest_until").nullable();
            table.boolean("repeats_screen").default(false);
            table.boolean("waits_for_update").default(true);
            table.boolean("shows_sleep_screen").default(false);
            table.boolean("shows_low_battery_screen").default(true);
        })
        .await
}
