//! Updating Bolid itself. Asks GitHub for the latest release when the user
//! clicks (or when Bolid starts, if the user switched that on), and installs
//! it only after a click. Nothing about the PC is sent: it is a plain request
//! for a public page.
//!
//! The installer must come from Bolid's own GitHub releases and match the
//! SHA-256 GitHub publishes for it. That catches a damaged or swapped
//! download; it does not replace a code signature, which Bolid doesn't have.

use crate::i18n::t;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/Racosti/Bolid/releases/latest";
const DOWNLOADS: &str = "https://github.com/racosti/bolid/releases/download/";
const INSTALLER: &str = "Bolid-setup.exe";
const MAX_SIZE: u64 = 200 * 1024 * 1024;
/// Silent apart from a progress bar, start Bolid afterwards, keep settings.
const INSTALL_ARGS: &str = "/P /R /UPDATE";

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Offer {
    version: String,
    url: String,
    sha256: String,
    size: u64,
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub current: &'static str,
    /// The newer version, or None when this is the latest.
    pub newer: Option<String>,
    pub size: u64,
    /// Bolid was installed with its installer, so it can update itself.
    /// Otherwise (.msi, copied folder) the UI opens the download page.
    pub can_install: bool,
}

fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.strip_prefix('v').unwrap_or(s).split('.').map(|p| p.parse::<u32>().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

/// The offer in GitHub's answer, if it is newer than `current`. A newer release
/// without a trustworthy installer is an error, never a silent "up to date".
fn offer(json: &str, current: &str) -> Result<Option<Offer>, String> {
    let odd = || t("Nie rozumiem odpowiedzi GitHuba. Spróbuj później.", "GitHub's answer makes no sense. Try again later.");
    let r: Release = serde_json::from_str(json).map_err(|_| odd())?;
    let new = version(&r.tag_name).ok_or_else(odd)?;
    if version(current).is_some_and(|cur| new <= cur) {
        return Ok(None);
    }
    let asset = r.assets.into_iter().find(|a| a.name == INSTALLER).ok_or_else(|| {
        t(
            "Nowa wersja jest właśnie publikowana. Spróbuj za kilka minut.",
            "A new version is being published right now. Try again in a few minutes.",
        )
    })?;
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(odd)?
        .to_ascii_lowercase();
    let url = asset.browser_download_url;
    if !url.to_ascii_lowercase().starts_with(DOWNLOADS) || asset.size == 0 || asset.size > MAX_SIZE {
        return Err(odd());
    }
    let [a, b, c] = new;
    Ok(Some(Offer { version: format!("{a}.{b}.{c}"), url, sha256, size: asset.size }))
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .https_only(true)
        .user_agent(format!("Bolid/{CURRENT}"))
        .build()
        .new_agent()
}

fn latest() -> Result<Option<Offer>, String> {
    let text = agent(Duration::from_secs(15))
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(1024 * 1024).read_to_string())
        .map_err(|e| t(format!("Nie udało się sprawdzić wersji: {e}"), format!("Could not check the version: {e}")))?;
    offer(&text, CURRENT)
}

/// The NSIS installer leaves its uninstaller next to the program.
fn can_install() -> bool {
    cfg!(windows) && std::env::current_exe().is_ok_and(|p| p.with_file_name("uninstall.exe").is_file())
}

pub fn check() -> Result<Status, String> {
    let o = latest()?;
    Ok(Status {
        current: CURRENT,
        size: o.as_ref().map_or(0, |o| o.size),
        newer: o.map(|o| o.version),
        can_install: can_install(),
    })
}

fn dir() -> std::path::PathBuf {
    crate::fixes::data_dir().join("updates")
}

/// Remove installers left by earlier updates.
pub fn clean_up() {
    let _ = std::fs::remove_dir_all(dir());
}

/// Copy at most `size` bytes and return the SHA-256 of what was written.
fn save(mut from: impl Read, to: &mut impl Write, size: u64) -> std::io::Result<(u64, String)> {
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > size {
            return Err(std::io::Error::other("larger than announced"));
        }
        hash.update(&buf[..n]);
        to.write_all(&buf[..n])?;
    }
    Ok((total, hash.finalize().iter().map(|b| format!("{b:02x}")).collect()))
}

/// Download and check the installer for `version`, the one the user agreed to.
pub fn download(version: &str) -> Result<std::path::PathBuf, String> {
    if !can_install() {
        return Err(t("Ta kopia Bolida nie umie się sama zaktualizować.", "This copy of Bolid can't update itself."));
    }
    let o = latest()?.filter(|o| o.version == version).ok_or_else(|| {
        t(
            "W międzyczasie zmieniła się najnowsza wersja. Sprawdź jeszcze raz.",
            "The latest version changed in the meantime. Check again.",
        )
    })?;
    let failed = |e: String| t(format!("Nie udało się pobrać aktualizacji: {e}"), format!("Could not download the update: {e}"));
    let path = dir().join(format!("Bolid-setup-{}.exe", o.version));
    let result = (|| {
        std::fs::create_dir_all(dir()).map_err(|e| failed(e.to_string()))?;
        let mut file = std::fs::File::create(&path).map_err(|e| failed(e.to_string()))?;
        let mut r = agent(Duration::from_secs(600)).get(&o.url).call().map_err(|e| failed(e.to_string()))?;
        let (size, sha) = save(r.body_mut().as_reader(), &mut file, o.size).map_err(|e| failed(e.to_string()))?;
        file.sync_all().map_err(|e| failed(e.to_string()))?;
        if size != o.size || sha != o.sha256 {
            return Err(t(
                "Pobrany plik różni się od opublikowanego, więc go nie uruchamiam. Nic się nie zmieniło.",
                "The downloaded file differs from the published one, so it won't be started. Nothing has changed.",
            ));
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    crate::fixes::log(&format!("UPDATE {CURRENT} -> {}", o.version));
    Ok(path)
}

pub fn start_installer(path: &std::path::Path) -> Result<(), String> {
    crate::shell::open(&path.to_string_lossy(), INSTALL_ARGS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(tag: &str, url: &str, digest: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","assets":[{{"name":"other.msi","size":1,"browser_download_url":"x"}},{{"name":"Bolid-setup.exe","size":5,"browser_download_url":"{url}","digest":{digest}}}]}}"#)
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version("v1.10.0") > version("1.9.9"));
        assert_eq!(version("v1.0"), None);
        assert_eq!(version("1.0.0-beta"), None);
        assert_eq!(version("1.0.0.1"), None);
    }

    #[test]
    fn offers_only_newer_and_only_our_installer() {
        let good = "https://github.com/Racosti/Bolid/releases/download/v1.1.0/Bolid-setup.exe";
        let sha = format!("\"sha256:{}\"", "aB".repeat(32));
        let o = offer(&json("v1.1.0", good, &sha), "1.0.0").unwrap().unwrap();
        assert_eq!((o.version.as_str(), o.sha256.as_str()), ("1.1.0", "ab".repeat(32).as_str()));
        assert_eq!(offer(&json("v1.0.0", good, &sha), "1.0.0"), Ok(None));
        assert_eq!(offer(&json("v0.9.0", good, &sha), "1.0.0"), Ok(None));
        for bad in [
            json("v1.1.0", "https://evil.example/Bolid-setup.exe", &sha),
            json("v1.1.0", "https://github.com/Racosti/Bolid-x/releases/download/v1/Bolid-setup.exe", &sha),
            json("v1.1.0", good, "null"),
            json("v1.1.0", good, "\"sha256:12\""),
            json("latest", good, &sha),
            r#"{"tag_name":"v1.1.0","assets":[]}"#.into(),
            "<html>".into(),
        ] {
            assert!(offer(&bad, "1.0.0").is_err(), "{bad}");
        }
    }

    #[test]
    fn hashes_what_it_saves_and_stops_at_the_announced_size() {
        let mut out = vec![];
        let (n, sha) = save(&b"hello"[..], &mut out, 5).unwrap();
        assert_eq!((n, out.as_slice()), (5, &b"hello"[..]));
        assert_eq!(sha, "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824");
        assert!(save(&b"hello!"[..], &mut vec![], 5).is_err());
    }
}
