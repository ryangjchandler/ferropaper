use laravel::model::model;
use laravel::time::Timestamp;

/// A plugin from a GitHub release, locked to the exact code that was installed.
#[model]
pub struct InstalledPlugin {
    pub id: u64,
    /// Its repository on GitHub in lowercase, such as `someone/trains`, then its folder if it has one.
    pub name: String,
    /// The release's tag.
    pub version: String,
    /// The commit that the tag pointed to, because a tag can move.
    pub commit: String,
    /// The hash of `code`, which has to match each time it runs.
    pub sha256: String,
    /// The file's path in the repository.
    pub filename: String,
    pub code: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
