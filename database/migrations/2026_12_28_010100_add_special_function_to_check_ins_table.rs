use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("check_ins", |table| {
            table.string("special_function").default("none");
        })
        .await
}
