use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;

use crate::playlist::PassedOver;
use crate::special_function::SpecialFunction;

/// What a device was sent when it asked for a screen, and why.
#[model]
pub struct CheckIn {
    pub id: u64,
    pub device_id: u64,
    pub playlist_item_id: Option<u64>,
    /// What was sent, as it was called then.
    pub screen: String,
    /// Why the device woke, in the firmware's words.
    pub trigger: Option<String>,
    /// What someone asked for with its button.
    pub special_function: SpecialFunction,
    /// The playlist items whose turn it was, but had nothing to show.
    pub passed_over: Json<Vec<PassedOver>>,
    /// How many seconds it was told to sleep.
    pub refresh_rate: i32,
    pub battery_percent: Option<i32>,
    pub wifi_signal: Option<i32>,
    pub created_at: Timestamp,
}
