use laravel::db::Transaction;

/// Nobody could sign in before this, so the table is empty.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.rename_column("email", "username");
            table.drop_column("name");
            table.drop_column("email_verified_at");
        })
        .await
}
