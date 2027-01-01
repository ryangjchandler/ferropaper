use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::PluginApproval;
use crate::plugins;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePluginApproval {
    /// The request that was on the page.
    #[validate(required)]
    request: String,
}

pub async fn update(
    Params(plugin): Params<String>,
    Valid(form): Valid<UpdatePluginApproval>,
) -> laravel::Result<Redirect> {
    // The file can change while the page is open, so only allow what was read...
    if !plugins::approve(&plugin, &form.request).await? {
        invalid!(request => "This plugin has changed what it asks for. Check it again.");
    }

    Ok(Redirect::back())
}

pub async fn destroy(Params(plugin): Params<String>) -> laravel::Result<Redirect> {
    PluginApproval::query()
        .filter(PluginApproval::plugin.eq(plugin))
        .delete()
        .await?;

    Ok(Redirect::back())
}
