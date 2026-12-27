use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use laravel::http::Method;
use laravel::http::client::{self, Client, StreamedResponse, reqwest};
use laravel::stream::StreamExt;
use serde::Deserialize;
use url::{Host, Url};

use super::network::{self, Resolver};
use super::permissions::Permissions;

const MAX_REDIRECTS: usize = 5;
/// The largest response a plugin can read, in bytes.
const MAX_RESPONSE: usize = 5 * 1024 * 1024;

// Redirects are followed below instead, because each one needs the same checks as the first request...
static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new().configure_transport(|transport| {
        transport
            .redirect(reqwest::redirect::Policy::none())
            .dns_resolver(Arc::new(Resolver))
    })
});

/// What one plugin may contact, and the secrets it may send there.
pub struct Access {
    pub hosts: BTreeSet<String>,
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
    /// Give a plugin what it was allowed, with its secrets' values from the environment.
    pub fn new(permissions: Permissions) -> Self {
        Self {
            hosts: permissions.hosts,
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
            if !self.hosts.contains(&host) {
                return Err(format!(
                    "This plugin isn't allowed to contact {host}. Add it to `hosts` in its `permissions`"
                ));
            }

            if is_link_local(&url) {
                return Err(format!("Plugins can't contact {host}"));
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

            let describe = |error| match error {
                client::Error::Connection(error) if error.is_timeout() => format!("{host} took too long to respond"),
                _ => format!("Couldn't get a response from {host}"),
            };
            let response = request.stream().await.map_err(describe)?;

            let next = response
                .header("location")
                .filter(|_| method == Method::GET && matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308))
                .and_then(|location| url.join(location).ok());
            let Some(next) = next else {
                let status = response.status().as_u16();
                // The request's own limit starts again with each part of the body...
                let body = tokio::time::timeout(limit.saturating_sub(started.elapsed()), read(response))
                    .await
                    .map_err(|_| format!("{host} took too long to respond"))?
                    .map_err(describe)?
                    .ok_or_else(|| format!("{host} sent more than {} MB", MAX_RESPONSE / 1024 / 1024))?;

                return Ok((status, self.hide(body)));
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

/// Read a response's body, or `None` if it's too large.
async fn read(response: StreamedResponse) -> Result<Option<String>, client::Error> {
    let mut chunks = response.chunks();
    let mut body = Vec::new();

    while let Some(chunk) = chunks.next().await {
        let chunk = chunk?;
        if body.len() + chunk.len() > MAX_RESPONSE {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }

    Ok(Some(String::from_utf8_lossy(&body).into_owned()))
}

fn is_link_local(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => network::is_link_local(ip.into()),
        Some(Host::Ipv6(ip)) => network::is_link_local(ip.into()),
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
