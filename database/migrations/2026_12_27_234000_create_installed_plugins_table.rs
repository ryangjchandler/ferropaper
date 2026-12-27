use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("installed_plugins", |table| {
            table.id();
            table.string("name").unique();
            table.string("version");
            table.string("commit");
            table.string("sha256");
            table.string("filename");
            table.medium_text("code");
            table.timestamps();
        })
        .await
}
