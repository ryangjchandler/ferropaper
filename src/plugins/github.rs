use std::borrow::Cow;
use std::time::Duration;

use laravel::http::client::StreamedResponse;
use percent_encoding::percent_decode_str;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use url::Url;

use super::compiler;
use super::network;
use super::permissions::Permissions;
use super::settings::Settings;

const TIMEOUT: Duration = Duration::from_secs(10);
/// The largest plugin that can be installed, in bytes.
pub const MAX_CODE: usize = 256 * 1024;
/// Large repositories have many thousands of tags.
const MAX_TAGS: usize = 10 * 1024 * 1024;

/// The file at the top of a repository that lists its plugins, when it has more than one.
const LIST: &str = "ferropaper.json";
const MAX_LIST: usize = 64 * 1024;

/// What a repository's latest release has to install.
pub enum Latest {
    Plugin(Release),
    /// The names of several plugins to choose from, such as `someone/plugins/trains`.
    Plugins(Vec<String>),
}

/// A plugin's code in a repository's latest release.
pub struct Release {
    /// The repository in lowercase, such as `someone/trains`, then the plugin's folder if it has one.
    pub name: String,
    /// The release's tag.
    pub version: String,
    pub commit: String,
    /// The file's path in the repository.
    pub filename: String,
    pub code: String,
    pub permissions: Permissions,
}

#[derive(Deserialize)]
struct List {
    /// The folder each plugin is in.
    plugins: Vec<String>,
}

impl Latest {
    /// Fetch a repository's latest release, or say why nothing in it can be installed.
    ///
    /// GitHub's API only allows 60 requests an hour from each address without a token, and servers in a cloud often
    /// share one. These pages are what browsers and Git use instead.
    pub async fn fetch(source: &str) -> Result<Self, String> {
        let Source { repository, folder } =
            Source::parse(source).ok_or("Enter a GitHub repository, such as someone/trains.")?;

        let version = latest_version(&repository).await?;
        let commit = commit(&repository, &version).await?;
        let (name, start) = match &folder {
            Some(folder) => (format!("{repository}/{folder}"), format!("{folder}/")),
            None => (repository.clone(), String::new()),
        };

        for extension in ["tsx", "jsx"] {
            let filename = format!("{start}plugin.{extension}");
            let Some(code) = file(&repository, &commit, &filename, MAX_CODE).await? else {
                continue;
            };

            check_characters(&code).map_err(|message| format!("{filename}: {message}"))?;
            compiler::compile(&filename, &code)?;
            Settings::declared(&filename, &code)?;

            return Ok(Self::Plugin(Release {
                permissions: Permissions::requested(&filename, &code)?,
                name,
                version,
                commit,
                filename,
                code,
            }));
        }

        if folder.is_none()
            && let Some(list) = file(&repository, &commit, LIST, MAX_LIST).await?
        {
            return Ok(Self::Plugins(listed(&repository, &list)?));
        }

        Err(match folder {
            Some(folder) => format!("The latest release, {version}, has no {folder}/plugin.tsx."),
            None => format!("The latest release, {version}, has no plugin.tsx or {LIST} at the top of the repository."),
        })
    }
}

impl Release {
    pub fn sha256(&self) -> String {
        sha256(&self.code)
    }
}

pub fn sha256(code: impl AsRef<[u8]>) -> String {
    Sha256::digest(code).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Where a plugin is on GitHub, all in lowercase.
#[derive(Debug, PartialEq)]
struct Source {
    /// Such as `someone/trains`.
    repository: String,
    /// The plugin's folder, if it isn't at the top of the repository.
    folder: Option<String>,
}

impl Source {
    /// Read `someone/trains` or `someone/plugins/trains`, or a link to either on GitHub.
    fn parse(source: &str) -> Option<Self> {
        let source = source.trim().to_lowercase();
        let link = ["https://github.com/", "http://github.com/", "github.com/"]
            .iter()
            .find_map(|start| source.strip_prefix(start));
        let path = link.unwrap_or(&source).split(['?', '#']).next()?;

        let mut segments = path.trim_end_matches('/').splitn(3, '/');
        let (owner, repository) = (segments.next()?, segments.next()?);
        let repository = repository.strip_suffix(".git").unwrap_or(repository);
        let rest = segments.next();

        let folder = if link.is_some() {
            // Links to a folder or file name a branch first, and other links are to parts of GitHub, such as releases...
            rest.and_then(|rest| rest.strip_prefix("tree/").or_else(|| rest.strip_prefix("blob/")))
                .and_then(|rest| rest.split_once('/'))
                .map(|(_, path)| path)
        } else {
            rest
        };
        // A path to the plugin's own file means the folder it's in...
        let folder = folder
            .map(|path| match path.rsplit_once('/') {
                Some((folder, "plugin.tsx" | "plugin.jsx")) => folder,
                None if matches!(path, "plugin.tsx" | "plugin.jsx") => "",
                _ => path,
            })
            .filter(|folder| !folder.is_empty());

        let is_owner = !owner.is_empty() && owner.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');

        (is_owner && is_segment(repository) && folder.is_none_or(is_folder)).then(|| Self {
            repository: format!("{owner}/{repository}"),
            folder: folder.map(str::to_owned),
        })
    }
}

fn is_segment(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
}

fn is_folder(folder: &str) -> bool {
    folder.len() <= 100 && folder.split('/').all(is_segment)
}

/// The names of the plugins in a repository's list.
fn listed(repository: &str, list: &str) -> Result<Vec<String>, String> {
    let List { plugins } = serde_json::from_str(list).map_err(|error| format!("{LIST}: {error}"))?;
    if plugins.is_empty() {
        return Err(format!("{LIST} doesn't list any plugins."));
    }

    plugins
        .iter()
        .map(|folder| {
            // Names are in lowercase, so a folder that isn't couldn't be found again...
            if is_folder(folder) && !folder.bytes().any(|byte| byte.is_ascii_uppercase()) {
                Ok(format!("{repository}/{folder}"))
            } else {
                Err(format!(
                    "{LIST}: `{folder}` must be a folder's path, in lowercase letters, numbers, `-`, `_` and `.`."
                ))
            }
        })
        .collect()
}

/// Follow the link to the latest release, which leaves out drafts and pre-releases, as far as its tag.
async fn latest_version(name: &str) -> Result<String, String> {
    let response = get(&format!("https://github.com/{name}/releases/latest")).await?;
    if response.status() == 404 {
        return Err(format!("There's no public repository at github.com/{name}."));
    }

    let location = response
        .header("location")
        .and_then(|location| Url::parse(location).ok())
        .ok_or_else(|| unexpected(&response))?;
    let path = location.path().trim_start_matches('/');

    // Someone else can take a repository's old name after it moves, so don't follow it there...
    if Source::parse(&format!("https://github.com/{path}")).is_none_or(|source| source.repository != name) {
        let new_name: Vec<&str> = path.split('/').take(2).collect();

        return Err(format!("This repository has moved to {}.", new_name.join("/")));
    }

    let (_, tag) = path
        .split_once("/releases/tag/")
        .ok_or("This repository has no releases yet.")?;

    percent_decode_str(tag)
        .decode_utf8()
        .map(Cow::into_owned)
        .map_err(|_| unexpected(&response))
}

/// Find the commit a tag points to, in the list Git asks for before it fetches.
async fn commit(name: &str, tag: &str) -> Result<String, String> {
    let response = get(&format!(
        "https://github.com/{name}.git/info/refs?service=git-upload-pack"
    ))
    .await?;
    let refs = read(response, MAX_TAGS).await?;
    let refs = String::from_utf8_lossy(&refs);

    // An annotated tag is an object of its own, listed again with the commit it holds...
    [format!(" refs/tags/{tag}^{{}}"), format!(" refs/tags/{tag}")]
        .iter()
        .find_map(|ending| {
            let start = refs.lines().find_map(|line| line.strip_suffix(ending.as_str()))?;

            start.get(start.len().checked_sub(40)?..)
        })
        .filter(|commit| commit.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .map(str::to_owned)
        .ok_or_else(|| format!("GitHub has no commit for {tag}."))
}

/// Fetch a text file at a commit, or `None` if there isn't one.
async fn file(repository: &str, commit: &str, path: &str, limit: usize) -> Result<Option<String>, String> {
    let url = format!("https://raw.githubusercontent.com/{repository}/{commit}/{path}");
    let response = get(&url).await?;
    if response.status() == 404 {
        return Ok(None);
    }

    String::from_utf8(read(response, limit).await?)
        .map(Some)
        .map_err(|_| format!("{path} isn't UTF-8 text."))
}

async fn get(url: &str) -> Result<StreamedResponse, String> {
    let response = network::CLIENT
        .get(url)
        .timeout(TIMEOUT)
        .stream()
        .await
        .map_err(|_| "Couldn't get a response from GitHub.".to_owned())?;

    if response.failed() && response.status() != 404 {
        return Err(unexpected(&response));
    }

    Ok(response)
}

async fn read(response: StreamedResponse, limit: usize) -> Result<Vec<u8>, String> {
    if response.status() != 200 {
        return Err(unexpected(&response));
    }

    tokio::time::timeout(TIMEOUT, network::read(response, limit))
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or("GitHub took too long to respond.")?
        .ok_or_else(|| format!("GitHub sent more than {} KB.", limit / 1024))
}

fn unexpected(response: &StreamedResponse) -> String {
    format!("GitHub answered with status {}.", response.status().as_u16())
}

/// Refuse characters that make code read differently from how it runs.
fn check_characters(code: &str) -> Result<(), String> {
    let hidden = |c: &char| {
        matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
            || (c.is_control() && !matches!(c, '\n' | '\t'))
    };

    // JavaScript ends a line at a carriage return, so one by itself can hide code after a comment...
    let code = code.replace("\r\n", "\n");

    match code.chars().position(|c| hidden(&c)) {
        Some(index) => {
            let line = code.chars().take(index).filter(|c| *c == '\n').count() + 1;

            Err(format!(
                "Line {line} has a hidden character, which can disguise what code does."
            ))
        }
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_come_from_names_and_links() {
        for (source, repository, folder) in [
            ("Someone/Trains.rs", "someone/trains.rs", None),
            (" https://github.com/someone/trains/ ", "someone/trains", None),
            ("https://github.com/someone/trains.git", "someone/trains", None),
            ("github.com/someone/trains/releases/tag/v1", "someone/trains", None),
            ("https://github.com/someone/trains?tab=readme", "someone/trains", None),
            ("https://github.com/someone/trains/tree/main", "someone/trains", None),
            (
                "https://github.com/someone/trains/blob/main/plugin.tsx",
                "someone/trains",
                None,
            ),
            ("someone/plugins/Trains", "someone/plugins", Some("trains")),
            (
                "someone/plugins/my-plugin.tsx",
                "someone/plugins",
                Some("my-plugin.tsx"),
            ),
            ("someone/plugins/uk/trains/", "someone/plugins", Some("uk/trains")),
            (
                "https://github.com/someone/plugins/tree/main/uk/trains",
                "someone/plugins",
                Some("uk/trains"),
            ),
            (
                "https://github.com/someone/plugins/blob/main/trains/plugin.tsx#L4",
                "someone/plugins",
                Some("trains"),
            ),
        ] {
            let expected = Source {
                repository: repository.to_owned(),
                folder: folder.map(str::to_owned),
            };

            assert_eq!(Source::parse(source), Some(expected), "{source}");
        }

        for source in [
            "",
            "trains",
            "https://gitlab.com/a/b",
            "a/..",
            "a b/c",
            "a/b%2fc",
            "https://github.com/a",
            "a/b/../c",
            "a/b//c",
            "a/b/c%2f..",
            "https://github.com/a/b/tree/main/../c",
        ] {
            assert_eq!(Source::parse(source), None, "{source}");
        }
    }
}
