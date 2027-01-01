use serde::{Deserialize, Serialize};

use crate::compiler;

/// What other software can send to a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebhookKind {
    Data,
    Image,
}

impl WebhookKind {
    /// Read a plugin's `webhook`, without running it.
    pub fn declared(filename: &str, source: &str) -> Result<Option<Self>, String> {
        compiler::declared_value(filename, source, "webhook")?
            .map(serde_json::from_value)
            .transpose()
            .map_err(|_| format!("{filename}: `webhook` must be \"data\" or \"image\""))
    }
}
