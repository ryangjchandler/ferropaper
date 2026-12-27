use serde::Serialize;
use similar::{ChangeTag, TextDiff};

use super::PermissionRequest;
use super::github::Release;
use super::highlight::{Part, highlight};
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
    filename: String,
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
    parts: Vec<Part>,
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
                Some(installed) => changes(
                    (&installed.filename, &installed.code),
                    (&release.filename, &release.code),
                ),
                None => all(&release.filename, &release.code),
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

fn all(filename: &str, code: &str) -> Vec<Line> {
    highlight(filename, code)
        .into_iter()
        .enumerate()
        .map(|(index, parts)| Line {
            kind: "same",
            number: Some(index + 1),
            parts,
        })
        .collect()
}

/// Compare two files, each given as its name and code.
fn changes(old: (&str, &str), new: (&str, &str)) -> Vec<Line> {
    // Split them just as `highlight` does, so that line numbers match its lines...
    let [old_code, new_code] = [old, new].map(|(_, code)| code.split_inclusive('\n').collect::<Vec<_>>());
    let diff = TextDiff::from_slices(&old_code, &new_code);
    let [old_lines, new_lines] = [old, new].map(|(filename, code)| highlight(filename, code));
    let mut lines = Vec::new();

    for (index, group) in diff.grouped_ops(CONTEXT).iter().enumerate() {
        if index > 0 {
            lines.push(Line {
                kind: "gap",
                number: None,
                parts: Vec::new(),
            });
        }
        for change in group.iter().flat_map(|op| diff.iter_changes(op)) {
            let line = match change.new_index() {
                Some(index) => new_lines.get(index),
                None => change.old_index().and_then(|index| old_lines.get(index)),
            };

            lines.push(Line {
                kind: match change.tag() {
                    ChangeTag::Equal => "same",
                    ChangeTag::Insert => "added",
                    ChangeTag::Delete => "removed",
                },
                number: change.new_index().map(|index| index + 1),
                parts: line.cloned().unwrap_or_default(),
            });
        }
    }

    lines
}
