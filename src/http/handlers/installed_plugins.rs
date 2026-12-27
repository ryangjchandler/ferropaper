use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Device, InstalledPlugin, PluginSetting};
use crate::plugins::{Release, Review};

#[laravel::query]
pub struct ReviewPlugin {
    source: Option<String>,
}

/// Show what installing or updating a plugin would bring in, without storing any of it.
pub async fn create(Query(query): Query<ReviewPlugin>) -> laravel::Result<Page> {
    let source = query.source.unwrap_or_default();

    let (review, error) = if source.is_empty() {
        (None, None)
    } else {
        match Release::latest(&source).await {
            Ok(release) => {
                let installed = find(&release.name).await?;

                (Some(Review::new(release, installed)), None)
            }
            Err(message) => (None, Some(message)),
        }
    };

    Ok(inertia::render(
        "InstalledPlugins/Create",
        props! { source, review, error },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct InstallPlugin {
    #[validate(required)]
    source: String,
    /// The commit and hash that were reviewed.
    #[validate(required)]
    commit: String,
    #[validate(required)]
    sha256: String,
}

pub async fn store(Valid(form): Valid<InstallPlugin>) -> laravel::Result<Redirect> {
    let release = match Release::latest(&form.source).await {
        Ok(release) => release,
        Err(message) => invalid!(source => message),
    };
    // Fetch it again rather than trust the form, and only install what was on the page...
    let sha256 = release.sha256();
    if release.commit != form.commit || sha256 != form.sha256 {
        invalid!(source => "There's a newer release than the one you reviewed. Review it again.");
    }

    InstalledPlugin::update_or_create(
        InstalledPlugin::name.eq(release.name),
        create!(InstalledPlugin {
            version: release.version,
            commit: release.commit,
            sha256,
            filename: release.filename,
            code: release.code,
            ..
        }),
    )
    .await?;

    Ok(Redirect::to("/"))
}

pub async fn destroy(Params(name): Params<String>) -> laravel::Result<Redirect> {
    let plugin = find(&name).await?.or_abort(404)?;

    db::transaction(async |_| {
        // Devices go back to the default plugin...
        for mut device in Device::query().filter(Device::plugin.eq(&name)).get().await? {
            update!(device { plugin: None }).await?;
        }
        PluginSetting::query()
            .filter(PluginSetting::plugin.eq(&name))
            .delete()
            .await?;
        plugin.delete().await
    })
    .await?;

    Ok(Redirect::back())
}

async fn find(name: &str) -> laravel::Result<Option<InstalledPlugin>> {
    InstalledPlugin::query()
        .filter(InstalledPlugin::name.eq(name))
        .first()
        .await
}
