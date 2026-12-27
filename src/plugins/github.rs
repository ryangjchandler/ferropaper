use std::borrow::Cow;
use std::time::Duration;

use laravel::http::client::StreamedResponse;
use percent_encoding::percent_decode_str;
use sha2::{Digest, Sha256};
use url::Url;

use super::compiler;
use super::network;
use super::permissions::Permissions;
use super::settings::Settings;

const TIMEOUT: Duration = Duration::from_secs(10);
/// The largest plugin that can be installed, in bytes.
const MAX_CODE: usize = 256 * 1024;
/// Large repositories have many thousands of tags.
const MAX_TAGS: usize = 10 * 1024 * 1024;

/// A plugin's code in a repository's latest release.
pub struct Release {
    /// The repository in lowercase, such as `someone/trains`.
    pub name: String,
    /// The release's tag.
    pub version: String,
    pub commit: String,
    pub filename: &'static str,
    pub code: String,
    pub permissions: Permissions,
}

impl Release {
    /// Fetch a repository's latest release, or say why it can't be installed.
    ///
    /// GitHub's API only allows 60 requests an hour from each address without a token, and servers in a cloud often
    /// share one. These pages are what browsers and Git use instead.
    pub async fn latest(source: &str) -> Result<Self, String> {
        let name = repository(source).ok_or("Enter a GitHub repository, such as someone/trains.")?;

        let version = latest_version(&name).await?;
        let commit = commit(&name, &version).await?;

        for filename in ["plugin.tsx", "plugin.jsx"] {
            let url = format!("https://raw.githubusercontent.com/{name}/{commit}/{filename}");
            let response = get(&url).await?;
            if response.status() == 404 {
                continue;
            }

            let code = String::from_utf8(read(response, MAX_CODE).await?)
                .map_err(|_| format!("{filename} isn't UTF-8 text."))?;
            check_characters(&code).map_err(|message| format!("{filename}: {message}"))?;
            compiler::compile(filename, &code)?;
            Settings::declared(filename, &code)?;

            return Ok(Self {
                permissions: Permissions::requested(filename, &code)?,
                name,
                version,
                commit,
                filename,
                code,
            });
        }

        Err(format!(
            "The latest release, {version}, has no plugin.tsx at the top of the repository."
        ))
    }

    pub fn sha256(&self) -> String {
        sha256(&self.code)
    }
}

pub fn sha256(code: &str) -> String {
    Sha256::digest(code).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Read `someone/trains` from that, or from any link to the repository.
fn repository(source: &str) -> Option<String> {
    let source = source.trim();
    let path = ["https://github.com/", "http://github.com/", "github.com/"]
        .iter()
        .find_map(|start| source.strip_prefix(start));

    let mut segments = path.unwrap_or(source).split('/');
    let (owner, repository) = (segments.next()?, segments.next()?);
    // A link can lead further into the repository, but anything else can't...
    if path.is_none() && segments.next().is_some() {
        return None;
    }
    let repository = repository.split(['?', '#']).next()?;
    let repository = repository.strip_suffix(".git").unwrap_or(repository);

    let is_owner = !owner.is_empty() && owner.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    let is_repository = !matches!(repository, "" | "." | "..")
        && repository
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte));

    (is_owner && is_repository).then(|| format!("{owner}/{repository}").to_lowercase())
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
    if repository(&format!("https://github.com/{path}")).as_deref() != Some(name) {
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
        matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
            || (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    };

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
    fn repositories_come_from_names_and_links() {
        for source in [
            "Someone/Trains.rs",
            " https://github.com/someone/trains.rs ",
            "https://github.com/someone/trains.rs.git",
            "github.com/someone/trains.rs/releases/tag/v1",
            "https://github.com/someone/trains.rs?tab=readme",
        ] {
            assert_eq!(repository(source).as_deref(), Some("someone/trains.rs"), "{source}");
        }

        for source in [
            "",
            "trains",
            "a/b/c",
            "https://gitlab.com/a/b",
            "a/..",
            "a b/c",
            "a/b%2fc",
            "https://github.com/a",
        ] {
            assert_eq!(repository(source), None, "{source}");
        }
    }
}
