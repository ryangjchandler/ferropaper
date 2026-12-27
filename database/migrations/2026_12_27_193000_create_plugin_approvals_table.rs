use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plugin_approvals", |table| {
            table.id();
            table.string("plugin").unique();
            table.json("permissions");
            table.timestamps();
        })
        .await
}
