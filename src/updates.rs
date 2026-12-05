// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::c_void;
use std::fs::File;
use std::io::Read as _;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};
use semver::Version;
use serde::{Deserialize, Serialize};
use url::Url;
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES,
    WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts,
};

use crate::config;
use crate::win::{self, wide};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const CACHE_FILE: &str = "update-check.json";
const CACHE_AGE: u64 = 12 * 60 * 60;
const CACHE_LIMIT: u64 = 16 * 1024;
const REPO: &str = "/NexoryDevelopments/nexory-crosshair/releases/";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    UpToDate,
    Available { version: String, url: String },
}

pub fn cache_path() -> PathBuf {
    config::config_path().with_file_name(CACHE_FILE)
}

pub fn cached_status(path: &Path) -> Option<Status> {
    let current = Version::parse(VERSION).ok()?;
    let cache = read_cache(path)?;
    cache.release.status(&current)
}

pub fn is_cache_fresh(path: &Path) -> bool {
    let Ok(current) = Version::parse(VERSION) else {
        return false;
    };
    read_cache(path).is_some_and(|cache| {
        timestamp()
            .checked_sub(cache.last_checked)
            .is_some_and(|age| age < CACHE_AGE)
            && cache.release.status(&current).is_some()
    })
}

pub fn check_now() -> Option<Status> {
    check(&cache_path(), fetch)
}

pub fn refresh_in_background(done: u32) {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if is_cache_fresh(&cache_path()) || RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("update-check".into())
        .spawn(move || {
            let refreshed = std::env::current_exe().and_then(|exe| {
                std::process::Command::new(exe)
                    .arg("--check-updates")
                    .creation_flags(CREATE_NO_WINDOW)
                    .status()
            });
            if refreshed.is_ok_and(|status| status.success()) {
                win::post_to_overlay(done);
            }
            RUNNING.store(false, Ordering::Release);
        });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::Release);
    }
}

pub fn open_release(status: &Status) -> Result<()> {
    let Status::Available { url, .. } = status else {
        bail!("No new release is available.");
    };
    win::open_https_url(url)
}

#[derive(Deserialize, Serialize)]
struct Release {
    tag_name: String,
    html_url: String,
}

/// `raw` as an HTTPS `github.com` URL under this repository's releases path `{REPO}{kind}/…`.
fn release_url(raw: &str, kind: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    let prefix = format!("{REPO}{kind}/");
    let path = url.path();
    (url.scheme() == "https"
        && url.host_str() == Some("github.com")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && path
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(&prefix))
        && path.len() > prefix.len())
    .then_some(url)
}

impl Release {
    fn status(&self, current: &Version) -> Option<Status> {
        let latest = Version::parse(self.tag_name.trim_start_matches(['v', 'V'])).ok()?;
        let url = release_url(&self.html_url, "tag")?;
        if !latest.cmp_precedence(current).is_gt() {
            return Some(Status::UpToDate);
        }
        Some(Status::Available {
            version: latest.to_string(),
            url: url.into(),
        })
    }
}

#[derive(Deserialize, Serialize)]
struct Cache {
    #[serde(flatten)]
    release: Release,
    last_checked: u64,
}

fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn read_cache(path: &Path) -> Option<Cache> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(CACHE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > CACHE_LIMIT as usize {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

fn check(path: &Path, fetch: impl FnOnce() -> Result<Release>) -> Option<Status> {
    let current = Version::parse(VERSION).ok()?;
    let cached = read_cache(path).and_then(|cache| {
        Some((
            timestamp().checked_sub(cache.last_checked)?,
            cache.release.status(&current)?,
        ))
    });
    if let Some((age, status)) = &cached
        && *age < CACHE_AGE
    {
        return Some(status.clone());
    }
    if let Ok(release) = fetch()
        && let Some(status) = release.status(&current)
    {
        let cache = Cache {
            release,
            last_checked: timestamp(),
        };
        if let Ok(bytes) = serde_json::to_vec(&cache)
            && bytes.len() <= CACHE_LIMIT as usize
            && let Err(error) = win::atomic_write(path, &bytes)
        {
            eprintln!("Update cache: {error:#}");
        }
        return Some(status);
    }
    cached.map(|(_, status)| status)
}

struct Internet(*mut c_void);

impl Internet {
    fn new(handle: *mut c_void, what: &str) -> Result<Self> {
        if handle.is_null() {
            bail!("{what} failed: {}", std::io::Error::last_os_error());
        }
        Ok(Self(handle))
    }
}

impl Drop for Internet {
    fn drop(&mut self) {
        // SAFETY: The handle came from WinHTTP and is closed exactly once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn winhttp_ok(ok: i32, what: &str) -> Result<()> {
    if ok == 0 {
        bail!("{what} failed: {}", std::io::Error::last_os_error());
    }
    Ok(())
}

fn fetch() -> Result<Release> {
    let started = Instant::now();
    const TIMEOUT_MS: i32 = 2000;
    const MAX_BODY_BYTES: usize = 512 * 1024;
    let agent = wide("Nexory Crosshair");
    let host = wide("api.github.com");
    let verb = wide("GET");
    let object = wide("/repos/NexoryDevelopments/nexory-crosshair/releases/latest");
    // SAFETY: Every pointer is a live NUL-terminated UTF-16 string or stack out-parameter, and
    // each `Internet` guard closes the request, connection and session in reverse order.
    unsafe {
        let session = Internet::new(
            WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ),
            "WinHttpOpen",
        )?;
        winhttp_ok(
            WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS),
            "WinHttpSetTimeouts",
        )?;
        let connection = Internet::new(
            WinHttpConnect(session.0, host.as_ptr(), 443, 0),
            "WinHttpConnect",
        )?;
        let request = Internet::new(
            WinHttpOpenRequest(
                connection.0,
                verb.as_ptr(),
                object.as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ),
            "WinHttpOpenRequest",
        )?;
        let disabled =
            WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        winhttp_ok(
            WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&raw const disabled).cast(),
                size_of_val(&disabled) as u32,
            ),
            "WinHttpSetOption(DISABLE_FEATURE)",
        )?;
        let response_timeout = TIMEOUT_MS as u32;
        winhttp_ok(
            WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT,
                (&raw const response_timeout).cast(),
                size_of_val(&response_timeout) as u32,
            ),
            "WinHttpSetOption(RECEIVE_RESPONSE_TIMEOUT)",
        )?;
        winhttp_ok(
            WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0),
            "WinHttpSendRequest",
        )?;
        winhttp_ok(
            WinHttpReceiveResponse(request.0, null_mut()),
            "WinHttpReceiveResponse",
        )?;
        let mut status = 0u32;
        let mut size = size_of_val(&status) as u32;
        winhttp_ok(
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &raw mut size,
                null_mut(),
            ),
            "WinHttpQueryHeaders",
        )?;
        if status != 200 {
            bail!("GitHub returned HTTP {status}");
        }
        let mut body = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            if started.elapsed() >= Duration::from_secs(6) {
                bail!("GitHub release request timed out.");
            }
            let mut read = 0u32;
            winhttp_ok(
                WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &raw mut read,
                ),
                "WinHttpReadData",
            )?;
            if read == 0 {
                return Ok(serde_json::from_slice(&body)?);
            }
            if body.len() + read as usize > MAX_BODY_BYTES {
                bail!("GitHub release response is too large.");
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_release_is_compared_with_the_running_version() {
        let mut release = Release {
            tag_name: "v1.10.0".into(),
            html_url: "https://github.com/NexoryDevelopments/nexory-crosshair/releases/tag/v1.10.0"
                .into(),
        };
        for (running, newer) in [
            ("1.9.0", true),
            ("1.10.0-rc.1", true),
            ("1.10.0+build", false),
            ("1.11.0", false),
        ] {
            let status = release.status(&Version::parse(running).unwrap()).unwrap();
            assert_eq!(matches!(status, Status::Available { .. }), newer);
        }
        release.html_url = release.html_url.replace("github.com", "example.com");
        assert!(release.status(&Version::parse("1.9.0").unwrap()).is_none());
    }

    #[test]
    fn update_cache_skips_fetch_until_expired() {
        let path = std::env::temp_dir().join(format!(
            "nexory-crosshair-update-check-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let release = || Release {
            tag_name: format!("v{VERSION}"),
            html_url: format!(
                "https://github.com/NexoryDevelopments/nexory-crosshair/releases/tag/v{VERSION}"
            ),
        };
        assert!(check(&path, || bail!("offline")).is_none());
        assert_eq!(check(&path, || Ok(release())), Some(Status::UpToDate));
        assert_eq!(
            check(&path, || panic!("fresh cache fetched")),
            Some(Status::UpToDate)
        );
        assert!(is_cache_fresh(&path));
        let expired = Cache {
            release: release(),
            last_checked: timestamp() - CACHE_AGE,
        };
        std::fs::write(&path, serde_json::to_vec(&expired).unwrap()).unwrap();
        assert!(!is_cache_fresh(&path));
        let fetched = std::cell::Cell::new(false);
        assert_eq!(
            check(&path, || {
                fetched.set(true);
                bail!("offline")
            }),
            Some(Status::UpToDate)
        );
        assert!(fetched.get());
        std::fs::remove_file(path).unwrap();
    }
}
