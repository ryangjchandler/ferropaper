use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{CustomPlugin, InstalledPlugin, PluginApproval};
use crate::plugins::{self, Permissions};

#[derive(Serialize)]
struct ApprovalSummary {
    plugin: String,
    permissions: Permissions,
}

#[derive(Serialize)]
struct InstalledSummary {
    name: String,
    version: String,
    commit: String,
}

pub async fn index() -> laravel::Result<Page> {
    let approvals: Vec<ApprovalSummary> = PluginApproval::query()
        .order_by(PluginApproval::plugin.asc())
        .get()
        .await?
        .into_iter()
        .map(|approval| ApprovalSummary {
            plugin: approval.plugin,
            permissions: approval.permissions.0,
        })
        .collect();

    let installed: Vec<InstalledSummary> = InstalledPlugin::query()
        .order_by(InstalledPlugin::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|plugin| InstalledSummary {
            name: plugin.name,
            version: plugin.version,
            commit: plugin.commit,
        })
        .collect();

    let (screens, widgets) = plugins::by_use().await?;
    let mut blocked = Vec::new();
    for name in plugins::names().await? {
        if plugins::permission_request(&name).await?.is_some() {
            blocked.push(name);
        }
    }

    Ok(inertia::render(
        "Plugins/Index",
        props! {
            custom => CustomPlugin::query().order_by(CustomPlugin::name.asc()).pluck(CustomPlugin::name).await?,
            installed,
            included => plugins::included().await?,
            screens,
            widgets,
            blocked,
            approvals,
        },
    ))
}

/// Download any plugin's code.
pub async fn download(Params(name): Params<String>) -> laravel::Result<Download> {
    let (filename, code) = plugins::read(&name).await?.ok().or_abort(404)?;
    let (_, extension) = filename.rsplit_once('.').or_abort(404)?;
    // An installed plugin's name is a path...
    let name = name.rsplit('/').next().unwrap_or_default();

    Ok(Download::new(format!("{name}.{extension}"), code))
}
