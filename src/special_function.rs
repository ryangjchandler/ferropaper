use laravel::http::Request;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::Device;

/// What a device does when someone double-clicks its button or holds it for a second, in the firmware's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SpecialFunction {
    None,
    Identify,
    Sleep,
    AddWifi,
    RestartPlaylist,
    Rewind,
    /// Ours, which the firmware has never heard of.
    NextPage,
    GuestMode,
    ToggleHold,
    SendToMe,
}

impl SpecialFunction {
    /// The function someone just asked for, if any.
    pub fn requested(request: &Request, device: &Device) -> Self {
        match request.header("special_function") {
            None => Self::None,
            // An OG only says that the one it was assigned was used...
            Some("true") => device.special_function,
            // ...while an X has a menu of them.
            Some(name) => serde_json::from_value(name.into()).unwrap_or(Self::None),
        }
    }

    /// What to assign a device, which only keeps names it knows.
    pub fn assigned(self) -> Self {
        match self {
            // This one shows whatever it's sent...
            Self::NextPage => Self::GuestMode,
            function => function,
        }
    }

    /// The `action` that the firmware expects back. It draws nothing if this is wrong.
    pub fn action(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Identify => Some("identify"),
            Self::Sleep => Some("sleep"),
            Self::AddWifi => Some("add_wifi"),
            Self::RestartPlaylist => Some("restart_playlist"),
            Self::SendToMe => Some("send_to_me"),
            // The firmware can only go back to a screen itself if it still has a copy, but takes a new one this way...
            Self::Rewind | Self::NextPage | Self::GuestMode | Self::ToggleHold => Some("guest_mode"),
        }
    }

    /// Whether the firmware ignores the refresh rate it's sent back, and keeps the one it had.
    pub fn keeps_refresh_rate(self) -> bool {
        matches!(
            self,
            Self::Identify | Self::AddWifi | Self::RestartPlaylist | Self::SendToMe
        )
    }
}
