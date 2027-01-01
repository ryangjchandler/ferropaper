use crate::config::display::Display;
use laravel::db::{self, Driver, Transaction};

/// Start each device's playlist with the plugin it was showing, and the settings chosen for it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Only MySQL databases are old enough to have any...
    if tx.driver() == Driver::Sqlite {
        return Ok(());
    }

    let plugin = laravel::config().section::<Display>().plugin.clone();

    db::query!(
        "INSERT INTO playlist_items (device_id, position, layout, slots, shown_at, created_at, updated_at)
        SELECT devices.id, 1, 'full',
            JSON_ARRAY(JSON_OBJECT(
                'plugin', COALESCE(devices.plugin, {plugin}),
                'choices', COALESCE(plugin_settings.choices, CAST('null' AS JSON))
            )),
            devices.last_seen_at, NOW(), NOW()
        FROM devices
        LEFT JOIN plugin_settings ON plugin_settings.device_id = devices.id
            AND plugin_settings.plugin = COALESCE(devices.plugin, {plugin})"
    )
    .insert()
    .await?;

    Ok(())
}
