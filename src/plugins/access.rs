use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use laravel::http::Method;
use laravel::http::client::{self, Client, reqwest};
use serde::Deserialize;
use url::Url;

const PERMISSIONS: &str = "plugins/permissions.json";
const MAX_REDIRECTS: usize = 5;

// Redirects are followed below instead, because each one needs the same checks as the first request...
static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new().configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()))
});

/// What `plugins/permissions.json` allows.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Permissions {
    /// The hosts each plugin may contact.
    hosts: HashMap<String, Vec<String>>,
    /// The one host that each secret may be sent to.
    secrets: BTreeMap<String, String>,
}

/// What one plugin may contact, and the secrets it may send there.
#[derive(Default)]
pub struct Access {
    pub hosts: Vec<String>,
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

impl Access {
    /// Read what the named plugin is allowed to do.
    pub async fn load(plugin: &str) -> laravel::Result<Result<Self, String>> {
        let json = match tokio::fs::read(laravel::config().app.base_path.join(PERMISSIONS)).await {
            Ok(json) => json,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Ok(Self::default())),
            Err(error) => return Err(error.into()),
        };
        let mut permissions: Permissions = match serde_json::from_slice(&json) {
            Ok(permissions) => permissions,
            Err(error) => return Ok(Err(format!("{PERMISSIONS}: {error}"))),
        };

        Ok(Ok(Self {
            hosts: permissions.hosts.remove(plugin).unwrap_or_default(),
            secrets: permissions
                .secrets
                .into_iter()
                .map(|(name, host)| Secret {
                    // The prefix keeps the app's own secrets, such as `APP_KEY`, out of reach...
                    value: std::env::var(format!("PLUGIN_{name}"))
                        .ok()
                        .filter(|value| !value.is_empty()),
                    name,
                    host,
                })
                .collect(),
        }))
    }

    /// What a plugin gets in place of a secret. The secret itself never enters the JavaScript engine.
    pub fn stand_in(&self, name: &str) -> Result<String, String> {
        let secret = self
            .secrets
            .iter()
            .find(|secret| secret.name == name)
            .ok_or_else(|| format!("The secret {name} isn't in {PERMISSIONS}"))?;

        if secret.value.is_none() {
            return Err(format!(
                "Set PLUGIN_{name} in Ferropaper's environment to use this plugin"
            ));
        }

        Ok(secret.stand_in())
    }

    /// Send a plugin's request and follow its redirects, returning the last status and body.
    pub async fn fetch(&self, outgoing: Outgoing, limit: Duration) -> Result<(u16, String), String> {
        let started = Instant::now();
        let Outgoing {
            url,
            method,
            mut headers,
            body,
        } = outgoing;
        // The URL can hold an API key and errors are shown on a public page, so don't repeat it...
        let mut url = Url::parse(&url).map_err(|_| "`fetch` needs a full URL".to_owned())?;
        let method = match method.as_str() {
            "GET" => Method::GET,
            "POST" => Method::POST,
            _ => return Err("`fetch` can only send GET and POST requests".to_owned()),
        };

        for _ in 0..=MAX_REDIRECTS {
            let host = host(&url);
            if !self.hosts.iter().any(|allowed| allowed.eq_ignore_ascii_case(&host)) {
                return Err(format!(
                    "This plugin isn't allowed to contact {host}. Allow it in {PERMISSIONS}"
                ));
            }

            let mut request = CLIENT
                .request(method.clone(), url.as_str())
                .timeout(limit.saturating_sub(started.elapsed()));
            if let Some(body) = &body {
                request = request.body(body.clone(), "text/plain;charset=UTF-8");
            }
            for (name, value) in &headers {
                request = request.header(name, self.reveal(value, &url)?);
            }

            let response = match request.await {
                Ok(response) => response,
                Err(client::Error::Connection(error)) if error.is_timeout() => {
                    return Err(format!("{host} took too long to respond"));
                }
                Err(_) => return Err(format!("Couldn't get a response from {host}")),
            };

            let next = response
                .header("location")
                .filter(|_| method == Method::GET && matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308))
                .and_then(|location| url.join(location).ok());
            let Some(next) = next else {
                return Ok((response.status().as_u16(), self.hide(response.text().into_owned())));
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

            if url.scheme() != "https" || !secret.host.eq_ignore_ascii_case(&host(url)) {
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

/// A URL's host, with its port when that isn't the usual one.
fn host(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();

    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}
