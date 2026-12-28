use laravel::cache;
use laravel::http::client;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

const URL: &str = "https://trmnl.com/api/firmware";

/// The newest firmware TRMNL has published for one of its devices.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Firmware {
    /// TRMNL's name for the device, which isn't the one the device uses.
    model: String,
    #[serde(rename = "latest")]
    pub version: String,
    pub url: String,
}

#[derive(Deserialize)]
struct List {
    data: Vec<Firmware>,
}

impl Firmware {
    /// Whether TRMNL publishes firmware for this model. Boards from other makers can't be updated over Wi-Fi, and the
    /// wrong firmware would leave a device with the wrong driver for its panel.
    pub fn exists_for(model: &str) -> bool {
        published_name(model).is_some()
    }

    /// The newest firmware for a model, or `None` if there is none or TRMNL can't be reached.
    pub async fn latest(model: &str) -> laravel::Result<Option<Self>> {
        let Some(name) = published_name(model) else {
            return Ok(None);
        };

        let list: Vec<Self> = match cache::get("firmware").await? {
            Some(list) => list,
            None => {
                let (list, lifetime) = match fetch().await {
                    Ok(list) => (list, 6.hours()),
                    Err(error) => {
                        tracing::warn!(%error, "TRMNL's firmware list isn't available");

                        (Vec::new(), 10.minutes())
                    }
                };
                cache::put("firmware", &list, lifetime).await?;

                list
            }
        };

        Ok(list.into_iter().find(|firmware| firmware.model == name))
    }

    pub fn is_newer_than(&self, installed: &str) -> bool {
        match (parts(&self.version), parts(installed)) {
            (Some(latest), Some(installed)) => latest > installed,
            _ => false,
        }
    }
}

async fn fetch() -> laravel::Result<Vec<Firmware>> {
    let list: List = client::get(URL).timeout(5.seconds()).await?.json()?;

    Ok(list.data)
}

fn published_name(model: &str) -> Option<&'static str> {
    match model {
        "og" => Some("og_plus"),
        "og_4clr" => Some("og_bwry"),
        "x" => Some("v2"),
        "trmnl_frame" => Some("frame"),
        _ => None,
    }
}

fn parts(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}
