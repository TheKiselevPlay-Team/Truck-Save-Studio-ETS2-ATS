//! Anonymous HTTPS requests to the project's stable GitHub Releases channel.
//! Neither the game path nor any application settings are part of a request.
mod install;
#[cfg(test)]
mod tests;

use crate::backup::digest;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{io::Read, time::Duration};
use url::Url;

pub use install::finish_restart;

const REPO: &str = "TheKiselevPlay-Team/Truck-Save-Studio-ETS2-ATS";
const EXE: &str = "truck-save-studio.exe";
const ZIP: &str = "truck-save-studio.zip";
const SUMS: &str = "SHA256SUMS.txt";
const MAX_EXE: u64 = 64 * 1024 * 1024;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CHANGELOG: &str = include_str!("../CHANGELOG.md");

#[derive(Deserialize)]
struct Metadata {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: String,
    assets: Vec<Asset>,
}
#[derive(Clone, Deserialize)]
struct Asset {
    name: String,
    state: String,
    browser_download_url: String,
    size: u64,
    digest: String,
}

#[derive(Clone)]
pub struct Release {
    version: String,
    notes: String,
    archive: Asset,
    sums: Asset,
}

pub struct Download {
    bytes: Vec<u8>,
    hash: String,
    version: String,
}

fn version_number(value: &str) -> Result<[u32; 3]> {
    let mut parts = value.split('.');
    let mut result = [0; 3];
    for part in &mut result {
        let piece = parts.next().context("updateInvalid")?;
        *part = piece.parse().context("updateInvalid")?;
        ensure!(part.to_string() == piece, "updateInvalid");
    }
    ensure!(parts.next().is_none(), "updateInvalid");
    Ok(result)
}

/// The same two headings are used in the embedded changelog and release body.
/// Only plain list items are shown. Remote Markdown is never interpreted as UI.
pub fn changes(notes: &str, english: bool) -> Vec<String> {
    let mut ru = Vec::new();
    let mut en = Vec::new();
    let mut section = None;
    for line in notes.lines() {
        match line.trim() {
            "### Что нового" => section = Some(false),
            "### What's new" => section = Some(true),
            heading if heading.starts_with("## ") && (!ru.is_empty() || !en.is_empty()) => break,
            heading if heading.starts_with('#') => section = None,
            item => {
                if let (Some(lang), Some(entry)) = (section, item.strip_prefix("- ")) {
                    let list = if lang { &mut en } else { &mut ru };
                    if list.len() < 24 {
                        list.push(
                            entry
                                .replace("**", "")
                                .replace(char::from(96), "")
                                .chars()
                                .filter(|v| !v.is_control())
                                .take(600)
                                .collect(),
                        );
                    }
                }
            }
        }
    }
    if english && !en.is_empty() { en } else { ru }
}

fn agent(timeout: u64) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(timeout)))
        .user_agent("Truck-Save-Studio")
        .build()
        .into()
}

fn cdn_url(location: &str) -> Result<Url> {
    let url = Url::parse(location).context("updateInvalid")?;
    ensure!(
        url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && matches!(
                url.host_str(),
                Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
            ),
        "updateInvalid"
    );
    Ok(url)
}

fn request(client: &ureq::Agent, url: &str, asset: bool) -> Result<impl Read> {
    let mut response = client.get(url).call().context("updateOffline")?;
    if asset && response.status().is_redirection() {
        let location = response
            .headers()
            .get("location")
            .context("updateInvalid")?
            .to_str()
            .context("updateInvalid")?;
        let target = cdn_url(location)?;
        response = client
            .get(target.as_str())
            .call()
            .context("updateOffline")?;
    }
    match response.status().as_u16() {
        200 => Ok(response.into_body().into_reader()),
        403 | 429 => bail!("updateLimit"),
        _ => bail!("updateOffline"),
    }
}

pub fn latest() -> Result<Release> {
    let mut data = Vec::new();
    const LIMIT: u64 = 512 * 1024;
    request(
        &agent(20),
        &format!("https://api.github.com/repos/{REPO}/releases/latest"),
        false,
    )?
    .take(LIMIT + 1)
    .read_to_end(&mut data)
    .context("updateOffline")?;
    ensure!(data.len() as u64 <= LIMIT, "updateInvalid");
    Release::parse(&data)
}

impl Release {
    fn parse(data: &[u8]) -> Result<Self> {
        let m: Metadata = serde_json::from_slice(data).context("updateInvalid")?;
        ensure!(!m.draft && !m.prerelease, "updateInvalid");
        let version = m.tag_name.strip_prefix('v').context("updateInvalid")?;
        version_number(version)?;
        let asset = |name: &str, max: u64| -> Result<Asset> {
            let mut items = m.assets.iter().filter(|a| a.name == name);
            let file = items.next().context("updateInvalid")?;
            ensure!(
                items.next().is_none()
                    && file.state == "uploaded"
                    && (1..=max).contains(&file.size)
                    && file.browser_download_url
                        == format!("https://github.com/{REPO}/releases/download/v{version}/{name}"),
                "updateInvalid"
            );
            let hash = file
                .digest
                .strip_prefix("sha256:")
                .context("updateInvalid")?;
            ensure!(
                hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()),
                "updateInvalid"
            );
            Ok(file.clone())
        };
        Ok(Self {
            version: version.to_owned(),
            archive: asset(ZIP, MAX_EXE)?,
            sums: asset(SUMS, 1024)?,
            notes: m.body,
        })
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn size(&self) -> u64 {
        self.archive.size
    }
    pub fn newer(&self) -> bool {
        matches!((version_number(&self.version),version_number(VERSION)),(Ok(a),Ok(b)) if a>b)
    }
    pub fn changes(&self, english: bool) -> Vec<String> {
        changes(&self.notes, english)
    }

    pub fn download(&self, progress: impl FnMut(u64) -> bool) -> Result<Download> {
        let client = agent(180);
        let sums = self.sums.receive(
            request(&client, &self.sums.browser_download_url, true)?,
            |_| true,
        )?;
        let hash = executable_hash(&sums)?;
        let archive = self.archive.receive(
            request(&client, &self.archive.browser_download_url, true)?,
            progress,
        )?;
        let bytes = unpack_program(&archive, hash)?;
        Ok(Download {
            bytes,
            hash: hash.to_owned(),
            version: self.version.clone(),
        })
    }
}

fn executable_hash(data: &[u8]) -> Result<&str> {
    let line = std::str::from_utf8(data)
        .context("updateInvalid")?
        .trim_end_matches(['\r', '\n']);
    let (hash, name) = line.split_once("  ").context("updateInvalid")?;
    ensure!(
        name == EXE && hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()),
        "updateInvalid"
    );
    Ok(hash)
}

// Read only the root executable into memory. No archive path is used to
// write a file. The existing installer stages the verified bytes itself.
fn unpack_program(data: &[u8], expected: &str) -> Result<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).context("updateInvalid")?;
    ensure!((1..=128).contains(&archive.len()), "updateInvalid");
    let entry = archive.by_name(EXE).context("updateInvalid")?;
    let size = entry.size();
    ensure!(
        entry.is_file()
            && !entry.is_symlink()
            && entry.name() == EXE
            && (1..=MAX_EXE).contains(&size),
        "updateInvalid"
    );
    let mut bytes = Vec::with_capacity(size as usize);
    entry
        .take(size + 1)
        .read_to_end(&mut bytes)
        .context("updateInvalid")?;
    ensure!(
        bytes.len() as u64 == size && digest(&bytes) == expected && is_windows_x64(&bytes),
        "updateInvalid"
    );
    Ok(bytes)
}

impl Asset {
    fn hash(&self) -> &str {
        self.digest.trim_start_matches("sha256:")
    }
    fn receive(
        &self,
        mut reader: impl Read,
        mut progress: impl FnMut(u64) -> bool,
    ) -> Result<Vec<u8>> {
        let mut data = Vec::with_capacity(self.size as usize);
        let mut buf = [0; 32 * 1024];
        loop {
            let n = reader.read(&mut buf).context("updateOffline")?;
            if n == 0 {
                break;
            }
            ensure!((data.len() + n) as u64 <= self.size, "updateInvalid");
            data.extend_from_slice(&buf[..n]);
            ensure!(progress(data.len() as u64), "updateCancelled");
        }
        ensure!(
            data.len() as u64 == self.size && digest(&data) == self.hash(),
            "updateInvalid"
        );
        Ok(data)
    }
}

fn is_windows_x64(data: &[u8]) -> bool {
    let Some(offset) = data.get(60..64).and_then(|s| <[u8; 4]>::try_from(s).ok()) else {
        return false;
    };
    let pe = u32::from_le_bytes(offset) as usize;
    data.starts_with(b"MZ")
        && pe >= 64
        && data.get(pe..pe + 6) == Some(b"PE\0\0\x64\x86")
        && data.get(pe + 24..pe + 26) == Some(b"\x0b\x02")
}
