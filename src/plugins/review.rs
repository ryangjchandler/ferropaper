use serde::Serialize;
use similar::{ChangeTag, TextDiff};

use super::PermissionRequest;
use super::github::Release;
use super::permissions::Permissions;
use crate::models::InstalledPlugin;

/// How many unchanged lines to show around each change.
const CONTEXT: usize = 3;

/// A release to read before installing it, compared with what's installed.
#[derive(Serialize)]
pub struct Review {
    name: String,
    version: String,
    commit: String,
    sha256: String,
    filename: &'static str,
    permissions: PermissionRequest,
    installed_version: Option<String>,
    /// Whether exactly this code is installed from this release.
    is_installed: bool,
    /// Whether the release has the same version as the installed one, but not the same commit.
    is_replaced: bool,
    /// The code, or only what changed since the installed code.
    lines: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    kind: &'static str,
    /// The line's number in the release, unless it was removed.
    number: Option<usize>,
    text: String,
}

impl Review {
    pub fn new(release: Release, installed: Option<InstalledPlugin>) -> Self {
        let sha256 = release.sha256();
        let is_same_version = installed
            .as_ref()
            .is_some_and(|installed| installed.version == release.version);
        let is_same_commit = installed
            .as_ref()
            .is_some_and(|installed| installed.commit == release.commit);

        Self {
            is_installed: is_same_version
                && is_same_commit
                && installed.as_ref().is_some_and(|installed| installed.sha256 == sha256),
            is_replaced: is_same_version && !is_same_commit,
            lines: match &installed {
                Some(installed) => changes(&installed.code, &release.code),
                None => all(&release.code),
            },
            permissions: PermissionRequest::new(
                release.permissions,
                installed
                    .as_ref()
                    .and_then(|installed| Permissions::requested(&installed.filename, &installed.code).ok())
                    .as_ref(),
            ),
            installed_version: installed.map(|installed| installed.version),
            name: release.name,
            version: release.version,
            commit: release.commit,
            sha256,
            filename: release.filename,
        }
    }
}

fn all(code: &str) -> Vec<Line> {
    code.lines()
        .enumerate()
        .map(|(index, text)| Line {
            kind: "same",
            number: Some(index + 1),
            text: text.to_owned(),
        })
        .collect()
}

fn changes(old: &str, new: &str) -> Vec<Line> {
    let diff = TextDiff::from_lines(old, new);
    let mut lines = Vec::new();

    for (index, group) in diff.grouped_ops(CONTEXT).iter().enumerate() {
        if index > 0 {
            lines.push(Line {
                kind: "gap",
                number: None,
                text: String::new(),
            });
        }
        lines.extend(group.iter().flat_map(|op| diff.iter_changes(op)).map(|change| Line {
            kind: match change.tag() {
                ChangeTag::Equal => "same",
                ChangeTag::Insert => "added",
                ChangeTag::Delete => "removed",
            },
            number: change.new_index().map(|index| index + 1),
            text: change.value().trim_end_matches(['\r', '\n']).to_owned(),
        }));
    }

    lines
}
