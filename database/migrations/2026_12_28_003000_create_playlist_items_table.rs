use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("playlist_items", |table| {
            table.id();
            table.foreign_id("device_id").constrained().cascade_on_delete();
            table.integer("position");
            table.string("name").nullable();
            table.string("layout");
            table.json("slots");
            table.integer("duration").nullable();
            table.json("schedule").nullable();
            table.boolean("is_important").default(false);
            table.boolean("is_hidden").default(false);
            table.string("image_hash").nullable();
            table.timestamp("changed_at").nullable();
            table.timestamp("shown_at").nullable();
            table.timestamps();
        })
        .await
}
