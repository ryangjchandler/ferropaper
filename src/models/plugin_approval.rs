use laravel::model::model;
use laravel::time::Timestamp;

use crate::plugins::Permissions;

/// What a plugin asked to do when it was last allowed to.
#[model]
pub struct PluginApproval {
    pub id: u64,
    /// The name of its file in `plugins/`.
    pub plugin: String,
    pub permissions: Permissions,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
