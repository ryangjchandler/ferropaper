use std::collections::{BTreeMap, BTreeSet};

use laravel::db;
use serde::{Deserialize, Serialize};
use url::Url;

use super::access::host;
use super::compiler;

/// What a plugin asks for with its `permissions` export.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(default, deny_unknown_fields)]
pub struct Permissions {
    /// The hosts it may contact.
    pub hosts: BTreeSet<String>,
    /// The settings that hold addresses it may contact too, whatever someone enters there.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub addresses: BTreeSet<String>,
    /// The secrets it may send, and the one host that each may go to.
    pub secrets: BTreeMap<String, String>,
}

impl Permissions {
    /// Read what a plugin asks for, without running it.
    pub fn requested(filename: &str, source: &str) -> Result<Self, String> {
        let Some(value) = compiler::exported_value(filename, source, "permissions")? else {
            return Ok(Self::default());
        };
        let permissions: Self =
            serde_json::from_value(value).map_err(|error| format!("{filename}: `permissions`: {error}"))?;

        permissions
            .check()
            .map_err(|message| format!("{filename}: `permissions`: {message}"))?;

        Ok(permissions)
    }

    /// Whether these allow everything that another set asks for.
    pub fn cover(&self, requested: &Self) -> bool {
        self.hosts.is_superset(&requested.hosts)
            && self.addresses.is_superset(&requested.addresses)
            && requested
                .secrets
                .iter()
                .all(|(name, host)| self.secrets.get(name) == Some(host))
    }

    // Someone decides whether to allow these by reading them, so each must be written exactly as it will be used...
    fn check(&self) -> Result<(), String> {
        for name in &self.hosts {
            let is_host = Url::parse(&format!("https://{name}")).is_ok_and(|url| host(&url) == *name);

            if !is_host {
                return Err(format!("{name:?} must be only a host, such as api.example.com"));
            }
        }

        for (name, host) in &self.secrets {
            let is_name = !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');

            if !is_name {
                return Err(format!("{name:?} must be a name such as API_TOKEN"));
            }
            if !self.hosts.contains(host) {
                return Err(format!("{name} goes to {host:?}, so add that to `hosts` too"));
            }
        }

        Ok(())
    }
}
