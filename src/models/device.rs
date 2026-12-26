use laravel::http::Request;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

#[model]
pub struct Device {
    pub id: u64,
    pub mac_address: String,
    pub friendly_id: String,
    #[serde(skip)]
    pub api_key: String,
    pub model: Option<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub last_screen: Option<String>,
    pub last_seen_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Device {
    /// Find the device that sent a setup request, registering it on first contact.
    pub async fn register(request: &Request) -> laravel::Result<Self> {
        let mac_address = mac_address(request).or_abort(422)?;

        Self::first_or_create(
            Self::mac_address.eq(mac_address),
            create!(Device {
                friendly_id: laravel::str::random(6).to_uppercase(),
                api_key: laravel::str::random(40),
                ..
            }),
        )
        .await
    }

    /// Find the registered device that sent a request, checking its API key.
    pub async fn authenticate(request: &Request) -> laravel::Result<Self> {
        let mac_address = mac_address(request).or_abort(401)?;
        let device = Self::query()
            .filter(Self::mac_address.eq(mac_address))
            .first()
            .await?
            .or_abort(401)?;

        // MySQL compares strings without case, so check the key here...
        if request.header("access-token") != Some(device.api_key.as_str()) {
            laravel::abort!(401);
        }

        Ok(device)
    }

    /// Record the panel the device reported and the screen it was just sent.
    pub async fn check_in(&mut self, request: &Request, screen: &str) -> laravel::Result<()> {
        update!(self {
            model: request.header("model").map(str::to_owned),
            width: request.header("width").and_then(|width| width.parse::<i32>().ok()),
            height: request.header("height").and_then(|height| height.parse::<i32>().ok()),
            last_screen: screen,
            last_seen_at: laravel::now(),
        })
        .await
    }
}

fn mac_address(request: &Request) -> Option<String> {
    let id = request.header("id")?;
    let octets: Vec<&str> = id.split(':').collect();
    let is_valid = octets.len() == 6
        && octets
            .iter()
            .all(|octet| octet.len() == 2 && octet.bytes().all(|byte| byte.is_ascii_hexdigit()));

    is_valid.then(|| id.to_uppercase())
}
