use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::{InstalledPlugin, PluginApproval};
use crate::plugins::Permissions;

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
            permissions: approval.permissions,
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

    Ok(inertia::render("Plugins/Index", props! { approvals, installed }))
}
