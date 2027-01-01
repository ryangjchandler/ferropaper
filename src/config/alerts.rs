use laravel::config::Section;
use laravel::mail::Address;
use laravel::notification::{Receives, ReceivesMail};
use laravel_rust_ntfy::Ntfy;

/// Where to send alerts about devices. Nothing is sent without one of these.
#[derive(Debug, Clone, Section)]
pub struct Alerts {
    #[env("ALERT_EMAIL")]
    pub email: Option<String>,

    /// A topic on the ntfy server in `NTFY_URL`.
    #[env("NTFY_TOPIC")]
    pub ntfy_topic: Option<String>,
}

impl Alerts {
    pub fn are_on(&self) -> bool {
        self.email.is_some() || self.ntfy_topic.is_some()
    }
}

impl ReceivesMail for Alerts {
    fn mail_address(&self) -> Option<Address> {
        self.email.as_ref().map(Address::new)
    }
}

impl Receives<Ntfy> for Alerts {
    fn route(&self) -> Option<String> {
        self.ntfy_topic.clone()
    }
}
