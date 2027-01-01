//! Runs Ferropaper's plugins and draws what they return. The server and the npm package share this, so that a plugin's tests
//! see what a device would.

mod access;
pub mod compiler;
mod images;
mod layout;
mod permissions;
mod runtime;
pub mod screen;
mod settings;
mod webhook;

pub use access::{Access, Failure, Hop, Received, Secret, Transport, is_link_local_ip, is_local_name};
pub use images::to_data_url as image_to_data_url;
pub use permissions::Permissions;
pub use runtime::{Call, Drawing, Drawn, Fetched, Message};
pub use settings::{SettingSummary, Settings};
pub use webhook::WebhookKind;
