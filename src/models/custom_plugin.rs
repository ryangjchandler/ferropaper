use laravel::model::model;
use laravel::time::Timestamp;

/// A plugin that someone wrote or uploaded in the browser.
#[model]
pub struct CustomPlugin {
    pub id: u64,
    /// Works like the name of a file in `plugins/`, and is never the same as one.
    pub name: String,
    pub code: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
