use std::ffi::OsString;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs};

use reqwest::{Client, StatusCode};
use serde::Deserialize;
use tokio::task::spawn_blocking;

use crate::web;

const REPOSITORY: &str = "aglab2/stardisplay-rs";
const API: &str = "https://api.github.com/repos";
const ASSET: &str = if cfg!(windows) { "stardisplay-windows-x64.exe" } else { "stardisplay-linux-x64.tar.gz" };
const PROGRAM: &str = "stardisplay";
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
const MAX_ANSWER: usize = 16 << 20;
const MAX_PROGRAM: usize = 256 << 20;

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("the answer is not valid: {0}")]
    Answer(#[from] serde_json::Error),
    #[error("the download is too large")]
    TooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Release {
    #[serde(rename = "tag_name")]
    pub version: String,
    #[serde(default, rename = "body")]
    changes: Option<String>,
    #[serde(rename = "html_url")]
    pub page: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

fn number(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(|part| part.parse().ok());
    let version = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(version)
}

impl Release {
    pub fn changes(&self) -> &str {
        self.changes.as_deref().unwrap_or_default()
    }

    fn url(&self) -> Option<&str> {
        self.assets.iter().find(|asset| asset.name == ASSET).map(|asset| asset.browser_download_url.as_str())
    }

    fn is_wanted(&self, current: &str, skipped: &str) -> bool {
        let known = number(current).max(number(skipped));
        self.url().is_some() && number(&self.version).is_some_and(|version| Some(version) > known)
    }
}

pub async fn check(skipped: String) -> Option<Release> {
    match latest(API).await {
        Ok(release) => release.filter(|release| release.is_wanted(env!("CARGO_PKG_VERSION"), &skipped)),
        Err(error) => {
            eprintln!("looking for a new version: {error}");
            None
        }
    }
}

async fn latest(api: &str) -> Result<Option<Release>, UpdateError> {
    let client = Client::builder().user_agent(web::USER_AGENT).timeout(CHECK_TIMEOUT).build()?;
    let response = client.get(format!("{api}/{REPOSITORY}/releases/latest")).send().await?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let answer = web::read(response.error_for_status()?, MAX_ANSWER).await?.ok_or(UpdateError::TooLarge)?;
    Ok(serde_json::from_slice(&answer)?)
}

pub async fn install(release: Release) -> Result<(), UpdateError> {
    let program = env::current_exe()?;
    let client = Client::builder().user_agent(web::USER_AGENT).timeout(DOWNLOAD_TIMEOUT).build()?;
    let response = client.get(release.url().unwrap_or_default()).send().await?.error_for_status()?;
    let data = web::read(response, MAX_PROGRAM).await?.ok_or(UpdateError::TooLarge)?;
    let replace = move || {
        let data = if ASSET.ends_with(".tar.gz") { unpack(&data)? } else { data };
        replace_and_start(&program, &data, env::args_os().skip(1).collect())
    };
    Ok(spawn_blocking(replace).await.map_err(io::Error::other)??)
}

fn unpack(data: &[u8]) -> io::Result<Vec<u8>> {
    for entry in tar::Archive::new(flate2::read::GzDecoder::new(data)).entries()? {
        let entry = entry?;
        if entry.path()?.file_name().is_some_and(|name| name == PROGRAM) && entry.header().entry_type().is_file() {
            let mut program = Vec::new();
            entry.take(MAX_PROGRAM as u64).read_to_end(&mut program)?;
            return Ok(program);
        }
    }
    Err(io::Error::other("the download does not contain Star Display"))
}

fn beside(program: &Path, suffix: &str) -> PathBuf {
    let mut name = program.file_stem().unwrap_or_default().to_owned();
    name.push(suffix);
    let mut path = program.with_file_name(name).into_os_string();
    if let Some(extension) = program.extension() {
        path.push(".");
        path.push(extension);
    }
    path.into()
}

pub fn remove_old_version() {
    if let Ok(program) = env::current_exe() {
        let _ = fs::remove_file(beside(&program, "-old"));
    }
}

// Windows does not delete a running program, but it can be moved
fn replace_and_start(program: &Path, data: &[u8], arguments: Vec<OsString>) -> io::Result<()> {
    let (new, old) = (beside(program, "-new"), beside(program, "-old"));
    let _ = fs::remove_file(&old);
    let written = fs::write(&new, data).and_then(|()| fs::set_permissions(&new, fs::metadata(program)?.permissions()));
    if let Err(error) = written {
        let _ = fs::remove_file(&new);
        return Err(error);
    }
    fs::rename(program, &old)?;
    let started = fs::rename(&new, program).and_then(|()| Command::new(program).args(arguments).spawn());
    if let Err(error) = started {
        let _ = fs::remove_file(&new);
        fs::rename(&old, program)?;
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str) -> Release {
        let assets = vec![Asset { name: ASSET.to_owned(), browser_download_url: "http://x".to_owned() }];
        Release { version: version.to_owned(), changes: None, page: String::new(), assets }
    }

    #[test]
    fn only_newer_versions_that_were_not_skipped_are_offered() {
        for (version, skipped, wanted) in [
            ("v1.2.4", "", true),
            ("1.10.0", "", true),
            ("v1.2.3", "", false),
            ("v1.2.2", "", false),
            ("v1.3.0", "v1.3.0", false),
            ("v1.3.1", "v1.3.0", true),
            ("nightly", "", false),
        ] {
            assert_eq!(release(version).is_wanted("1.2.3", skipped), wanted, "{version}, skipped {skipped}");
        }
        assert!(!Release { assets: Vec::new(), ..release("v9.0.0") }.is_wanted("1.2.3", ""));
    }

    #[test]
    fn the_answer_of_github_is_understood() {
        let answer = r#"{"tag_name":"v2.0.0","body":null,"html_url":"https://p","draft":false,"assets":[]}"#;
        let release: Release = serde_json::from_str(answer).unwrap();
        assert_eq!((release.version.as_str(), release.changes()), ("v2.0.0", ""));
    }

    #[test]
    fn the_program_is_found_in_the_archive() {
        let mut archive = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), Default::default()));
        for (path, data) in [("stardisplay/stardisplay-elevator", "no"), ("stardisplay/stardisplay", "yes")] {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_cksum();
            archive.append_data(&mut header, path, data.as_bytes()).unwrap();
        }
        let data = archive.into_inner().unwrap().finish().unwrap();
        assert_eq!(unpack(&data).unwrap(), b"yes");
        assert!(unpack(b"<html>").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_program_is_replaced_or_stays_as_it_was() {
        use std::os::unix::fs::PermissionsExt;
        let folder = env::temp_dir().join(format!("stardisplay-update-test-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("stardisplay");
        fs::write(&program, "old").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

        assert!(replace_and_start(&program, b"\x7fELF broken", Vec::new()).is_err());
        assert_eq!(fs::read(&program).unwrap(), b"old");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);

        let script = b"#!/bin/sh\necho \"$1\" > \"$0-ran\"\n";
        replace_and_start(&program, script, vec!["argument".into()]).unwrap();
        assert_eq!(fs::read(&program).unwrap(), script);
        assert_eq!(fs::read(folder.join("stardisplay-old")).unwrap(), b"old");
        let ran = folder.join("stardisplay-ran");
        let waited = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            fs::read(&ran).is_ok_and(|text| text == b"argument\n")
        });
        assert!(waited);
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(beside(Path::new("/a/Star Display.exe"), "-old"), Path::new("/a/Star Display-old.exe"));
    }
}
