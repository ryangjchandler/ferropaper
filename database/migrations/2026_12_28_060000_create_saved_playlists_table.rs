use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("saved_playlists", |table| {
            table.id();
            table.string("name").unique();
            table.json("items");
            table.timestamps();
        })
        .await
}
