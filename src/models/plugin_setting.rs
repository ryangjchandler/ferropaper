use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

/// What was chosen for a plugin's settings on one device.
#[model(table = "plugin_settings")]
pub struct PluginSetting {
    pub id: u64,
    pub device_id: u64,
    /// The name of its file in `plugins/`.
    pub plugin: String,
    /// The chosen text or number under each setting's name.
    pub choices: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
