use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A blob holds 64 KB, which is less than a screen in grays can take...
    tx.query("ALTER TABLE devices MODIFY last_image MEDIUMBLOB NULL")
        .statement()
        .await?;

    Ok(())
}
