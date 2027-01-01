use std::collections::{BTreeSet, HashMap};
use std::net::IpAddr;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Map, Value};
use url::{Host, Url};

use crate::images;
use crate::permissions::Permissions;

const MAX_REDIRECTS: usize = 5;
/// The largest response a plugin can read, in bytes.
const MAX_RESPONSE: usize = 5 * 1024 * 1024;

/// What one plugin may contact, and the secrets it may send there.
pub struct Access {
    pub hosts: BTreeSet<String>,
    /// The hosts of the addresses someone entered in its settings.
    pub entered_hosts: BTreeSet<String>,
    pub secrets: Vec<Secret>,
}

pub struct Secret {
    pub name: String,
    pub host: String,
    pub value: Option<String>,
}

/// A request from a plugin.
#[derive(Deserialize)]
pub struct Outgoing {
    url: String,
    method: String,
    headers: HashMap<String, String>,
    body: Option<String>,
}

/// One request on its way out, after any secrets were put in. Redirects are requests of their own.
pub struct Hop<'a> {
    /// `GET` or `POST`.
    pub method: &'a str,
    pub url: &'a Url,
    pub headers: &'a [(String, String)],
    pub body: Option<&'a str>,
    /// How long the whole response may take.
    pub limit: Duration,
    /// The most bytes to read.
    pub max_bytes: usize,
}

impl Hop<'_> {
    /// Whether a response's body doesn't matter, because it says to look elsewhere.
    pub fn follows(&self, status: u16, location: Option<&str>) -> bool {
        self.method == "GET" && location.is_some() && matches!(status, 301 | 302 | 303 | 307 | 308)
    }
}

pub struct Received {
    pub status: u16,
    /// Where a redirect leads.
    pub location: Option<String>,
    pub body: Vec<u8>,
}

/// Why there's no response.
pub enum Failure {
    TimedOut,
    TooLarge,
    Unreachable,
    /// Something to say instead of the above.
    Other(String),
}

/// How requests get where they're going. [`Access`] has already checked that they may.
pub trait Transport: Send + Sync {
    fn send(&self, hop: &Hop) -> Result<Received, Failure>;
}

impl Access {
    /// Give a plugin what it was allowed, with its secrets' values from the environment.
    pub fn new(permissions: Permissions, settings: &Map<String, Value>) -> Self {
        // The prefix keeps the app's own secrets, such as `APP_KEY`, out of reach...
        Self::with_secrets(permissions, settings, |name| {
            std::env::var(format!("PLUGIN_{name}")).ok()
        })
    }

    /// Give a plugin what it was allowed, and look up each secret's value by its name.
    pub fn with_secrets(
        permissions: Permissions,
        settings: &Map<String, Value>,
        value: impl Fn(&str) -> Option<String>,
    ) -> Self {
        Self {
            entered_hosts: permissions
                .addresses
                .iter()
                .filter_map(|name| settings.get(name)?.as_str())
                .flat_map(str::lines)
                .filter_map(|address| Url::parse(address.trim()).ok())
                .map(|url| host(&url))
                .collect(),
            hosts: permissions.hosts,
            secrets: permissions
                .secrets
                .into_iter()
                .map(|(name, host)| Secret {
                    value: value(&name).filter(|value| !value.is_empty()),
                    name,
                    host,
                })
                .collect(),
        }
    }

    /// What a plugin gets in place of a secret. The secret itself never enters the JavaScript engine.
    pub fn stand_in(&self, name: &str) -> Result<String, String> {
        let secret = self
            .secrets
            .iter()
            .find(|secret| secret.name == name)
            .ok_or_else(|| format!("Add {name} to `secrets` in this plugin's `permissions`"))?;

        if secret.value.is_none() {
            return Err(format!(
                "Set PLUGIN_{name} in Ferropaper's environment to use this plugin"
            ));
        }

        Ok(secret.stand_in())
    }

    /// Send a plugin's request and return the response's status and text.
    pub fn fetch(
        &self,
        transport: &dyn Transport,
        outgoing: Outgoing,
        limit: Duration,
    ) -> Result<(u16, String), String> {
        let (status, body) = self.send(transport, outgoing, limit)?;

        Ok((status, self.hide(String::from_utf8_lossy(&body).into_owned())))
    }

    /// Send a plugin's request for an image, and return that as a data URL.
    pub fn fetch_image(
        &self,
        transport: &dyn Transport,
        outgoing: Outgoing,
        limit: Duration,
    ) -> Result<String, String> {
        let (status, body) = self.send(transport, outgoing, limit)?;
        if !(200..300).contains(&status) {
            return Err(format!("The image couldn't be fetched: status {status}"));
        }

        images::to_data_url(&body)
    }

    /// Send a plugin's request and follow its redirects, returning the last status and body.
    fn send(&self, transport: &dyn Transport, outgoing: Outgoing, limit: Duration) -> Result<(u16, Vec<u8>), String> {
        let started = Instant::now();
        let Outgoing {
            url,
            method,
            mut headers,
            body,
        } = outgoing;
        // The URL can hold an API key and errors are shown on a public page, so don't repeat it...
        let mut url = Url::parse(&url).map_err(|_| "`fetch` needs a full URL".to_owned())?;
        if !matches!(method.as_str(), "GET" | "POST") {
            return Err("`fetch` can only send GET and POST requests".to_owned());
        }

        // Photos and feeds often move, and nobody can know where to. That can't be a way into the local network...
        let may_move = self.entered_hosts.contains(&host(&url));

        for redirects in 0..=MAX_REDIRECTS {
            let host = host(&url);
            let is_allowed = self.hosts.contains(&host)
                || self.entered_hosts.contains(&host)
                || (redirects > 0 && may_move && has_public_name(&url));
            if !is_allowed {
                return Err(format!(
                    "This plugin isn't allowed to contact {host}. Add it to `hosts` in its `permissions`"
                ));
            }

            if is_link_local(&url) {
                return Err(format!("Plugins can't contact {host}"));
            }

            let revealed = headers
                .iter()
                .map(|(name, value)| Ok((name.clone(), self.reveal(value, &url)?)))
                .collect::<Result<Vec<_>, String>>()?;
            let hop = Hop {
                method: &method,
                url: &url,
                headers: &revealed,
                body: body.as_deref(),
                limit: limit.saturating_sub(started.elapsed()),
                max_bytes: MAX_RESPONSE,
            };
            let Received { status, location, body } = transport.send(&hop).map_err(|failure| match failure {
                Failure::TimedOut => format!("{host} took too long to respond"),
                Failure::TooLarge => format!("{host} sent more than {} MB", MAX_RESPONSE / 1024 / 1024),
                Failure::Unreachable => format!("Couldn't get a response from {host}"),
                Failure::Other(message) => message,
            })?;

            let next = location
                .filter(|location| hop.follows(status, Some(location)))
                .and_then(|location| url.join(&location).ok());
            let Some(next) = next else {
                return Ok((status, body));
            };

            // Headers were written for the first site, so they stay there...
            if next.origin() != url.origin() {
                headers.clear();
            }
            url = next;
        }

        Err(format!("{} redirected too many times", host(&url)))
    }

    /// Swap stand-ins for the secrets, as long as the request is going where they belong.
    fn reveal(&self, header: &str, url: &Url) -> Result<String, String> {
        let mut header = header.to_owned();

        for secret in &self.secrets {
            let stand_in = secret.stand_in();
            let Some(value) = secret.value.as_ref().filter(|_| header.contains(&stand_in)) else {
                continue;
            };

            if url.scheme() != "https" || secret.host != host(url) {
                return Err(format!("{} can only be sent to https://{}", secret.name, secret.host));
            }
            header = header.replace(&stand_in, value);
        }

        Ok(header)
    }

    /// Swap secrets for their stand-ins, in case a site repeats what it was sent.
    fn hide(&self, body: String) -> String {
        self.secrets.iter().fold(body, |body, secret| match &secret.value {
            Some(value) => body.replace(value, &secret.stand_in()),
            None => body,
        })
    }
}

impl Secret {
    fn stand_in(&self) -> String {
        format!("{{{{secret:{}}}}}", self.name)
    }
}

fn is_link_local(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => is_link_local_ip(ip.into()),
        Some(Host::Ipv6(ip)) => is_link_local_ip(ip.into()),
        _ => false,
    }
}

/// A URL's host, with its port when that isn't the usual one.
pub fn host(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();

    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

/// Endings that only local networks use.
const LOCAL_ENDINGS: [&str; 4] = [".local", ".lan", ".home.arpa", ".internal"];

/// Whether a name only works on a local network.
pub fn is_local_name(name: &str) -> bool {
    let name = name.trim_end_matches('.');

    !name.contains('.') || LOCAL_ENDINGS.iter().any(|ending| name.ends_with(ending))
}

/// Whether a URL has a name that looks public. Whoever sends the request makes sure that it is.
pub fn has_public_name(url: &Url) -> bool {
    matches!(url.host(), Some(Host::Domain(name)) if !is_local_name(name))
}

/// Whether an address only works on the same link. Cloud providers answer on these with a server's credentials.
pub fn is_link_local_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_unicast_link_local(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_names_say_so() {
        for name in ["homeassistant", "homeassistant.local", "nas.lan", "localhost"] {
            assert!(is_local_name(name), "{name}");
        }
        for name in ["example.com", "local.example.com", "example.com.", "notlocal.com"] {
            assert!(!is_local_name(name), "{name}");
        }
    }
}
