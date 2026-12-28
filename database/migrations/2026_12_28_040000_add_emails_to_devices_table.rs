use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("devices", |table| {
            table.boolean("emails_low_battery").default(true);
            table.boolean("emails_when_offline").default(false);
            table.integer("low_battery_emails").default(0);
            table.timestamp("low_battery_emailed_at").nullable();
            table.timestamp("offline_emailed_at").nullable();
        })
        .await
}
