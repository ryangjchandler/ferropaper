use laravel::model::create;
use laravel::prelude::*;
use laravel::task;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::models::{PlaylistItem, Webhook};
use crate::plugins::{self, WebhookKind};

/// The most data to keep for each webhook, in bytes of JSON.
const MAX_DATA: usize = 100 * 1024;

/// What to keep of the data that was sent before, in TRMNL's words.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum MergeStrategy {
    DeepMerge,
    Stream,
}

#[derive(Debug, Deserialize)]
struct Push {
    merge_variables: Map<String, Value>,
    merge_strategy: Option<MergeStrategy>,
    /// The most items to keep in each list that's added to.
    stream_limit: Option<usize>,
}

/// Take data or an image for a plugin. This speaks the same language as TRMNL's private plugins and Webhook Image, so
/// software written for those only needs another address.
pub async fn store(Params(key): Params<String>, request: Request) -> laravel::Result<(StatusCode, Json<Value>)> {
    let kind = kind(&key).await?.or_abort(404)?;
    let refuse = |message: String| Ok((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "message": message }))));

    let (data, answer) = match kind {
        WebhookKind::Data => {
            let push: Push = match serde_json::from_slice(request.content().or_abort(400)?) {
                Ok(push) => push,
                Err(error) => return refuse(format!("Send a JSON object with `merge_variables`: {error}")),
            };
            let data = push.merge_into(Webhook::last_sent(&key).await?);
            let size = serde_json::to_vec(&data)?.len();
            if size > MAX_DATA {
                return refuse(format!("That makes {size} bytes of data, and the most is {MAX_DATA}."));
            }

            (data.clone(), json!({ "merge_variables": data }))
        }
        WebhookKind::Image => {
            let content = request.content().or_abort(400)?.to_vec();

            match task::spawn_blocking(move || plugins::image_to_data_url(&content)).await? {
                Ok(image) => (
                    image.into(),
                    json!({ "message": "The image will show when its turn comes." }),
                ),
                Err(message) => return refuse(message),
            }
        }
    };
    Webhook::update_or_create(Webhook::key.eq(&key), create!(Webhook { data, .. })).await?;

    Ok((StatusCode::OK, Json(answer)))
}

/// Show what was sent last.
pub async fn show(Params(key): Params<String>) -> laravel::Result<Json<Value>> {
    kind(&key)
        .await?
        .filter(|kind| *kind == WebhookKind::Data)
        .or_abort(404)?;
    let data = Webhook::last_sent(&key).await?.unwrap_or_else(|| json!({}));

    Ok(Json(json!({ "status": 200, "merge_variables": data })))
}

/// What the slot with this key accepts, if there is one.
async fn kind(key: &str) -> laravel::Result<Option<WebhookKind>> {
    let items = PlaylistItem::query().get().await?;
    let slot = items
        .iter()
        .flat_map(|item| item.slots.iter())
        .find(|slot| slot.key.as_deref() == Some(key));

    match slot {
        Some(slot) => plugins::webhook_kind(&slot.plugin).await,
        None => Ok(None),
    }
}

impl Push {
    fn merge_into(self, stored: Option<Value>) -> Value {
        let mut data = self.merge_variables;

        match (self.merge_strategy, stored) {
            (Some(MergeStrategy::DeepMerge), Some(mut stored)) => {
                deep_merge(&mut stored, data.into());

                return stored;
            }
            (Some(MergeStrategy::Stream), stored) => {
                for (name, value) in &mut data {
                    let Value::Array(items) = value else {
                        continue;
                    };
                    if let Some(Value::Array(earlier)) = stored.as_ref().and_then(|stored| stored.get(name)) {
                        items.splice(0..0, earlier.iter().cloned());
                    }
                    let extra = items.len().saturating_sub(self.stream_limit.unwrap_or(usize::MAX));
                    items.drain(..extra);
                }
            }
            _ => {}
        }

        data.into()
    }
}

/// Add to objects at every level, and replace anything else.
fn deep_merge(stored: &mut Value, new: Value) {
    match (stored, new) {
        (Value::Object(stored), Value::Object(new)) => {
            for (name, value) in new {
                deep_merge(stored.entry(name).or_insert(Value::Null), value);
            }
        }
        (stored, new) => *stored = new,
    }
}
