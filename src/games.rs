// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, HashMap, btree_map::Entry};
use std::ffi::c_void;
use std::io::{BufRead as _, BufReader, Read as _};
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context as _, Result, bail};
use serde::Deserialize;
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND};
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::config::{self, AutoShow};
use crate::win::{self, wide};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CATALOG_FILE: &str = "games.tsv";
const FRESH_FOR: Duration = Duration::from_hours(24);
const MAX_DOWNLOAD: usize = 48 * 1024 * 1024;
const DOWNLOAD_DEADLINE: Duration = Duration::from_secs(60);
const MAX_CATALOG: u64 = 8 * 1024 * 1024;
const MAX_REMEMBERED: usize = 64;

pub fn catalog_path() -> PathBuf {
    config::config_path().with_file_name(CATALOG_FILE)
}

pub fn is_catalog_stale(path: &Path) -> bool {
    let age = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok());
    age.is_none_or(|age| age >= FRESH_FOR)
}

pub fn refresh_catalog_in_background(done: u32) {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if !is_catalog_stale(&catalog_path()) || RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("game-catalog".into())
        .spawn(move || {
            let refreshed = std::env::current_exe().and_then(|exe| {
                std::process::Command::new(exe)
                    .arg("--refresh-games")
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

pub fn refresh_catalog() -> Result<()> {
    let games = parse_catalog(&download_catalog()?)?;
    write_catalog(&catalog_path(), &games)
}

fn write_catalog(path: &Path, games: &BTreeMap<String, String>) -> Result<()> {
    let mut text = String::with_capacity(games.len() * 48);
    for (exe, title) in games {
        text.push_str(exe);
        text.push('\t');
        text.push_str(title);
        text.push('\n');
    }
    win::atomic_write(path, text)
}

#[derive(Deserialize)]
struct Application {
    name: String,
    #[serde(default)]
    executables: Option<Vec<Executable>>,
}

#[derive(Deserialize)]
struct Executable {
    os: String,
    name: String,
    #[serde(default)]
    is_launcher: bool,
    #[serde(default)]
    arguments: Option<String>,
}

fn parse_catalog(json: &[u8]) -> Result<BTreeMap<String, String>> {
    let applications: Vec<Application> =
        serde_json::from_slice(json).context("parsing Discord's game list")?;
    // `None` marks executables claimed by multiple titles so they are dropped.
    let mut games = BTreeMap::<String, Option<String>>::new();
    for app in applications {
        let title = app.name.trim();
        if title.is_empty() || title.len() > 256 || title.chars().any(char::is_control) {
            continue;
        }
        for exe in app.executables.into_iter().flatten() {
            let key = exe.name.trim().to_lowercase().replace('\\', "/");
            let file_name = key.rsplit('/').next().unwrap_or_default();
            if exe.os != "win32"
                || exe.is_launcher
                || exe.arguments.is_some_and(|args| !args.trim().is_empty())
                || !Path::new(&key)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                || key.starts_with('>')
                || file_name.contains("uninstall")
                || key.len() > 512
                || key.chars().any(char::is_control)
                || key.split('/').any(|part| {
                    part.is_empty() || part == "." || part == ".." || part.contains(':')
                })
            {
                continue;
            }
            match games.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(Some(title.to_owned()));
                }
                Entry::Occupied(mut entry) if entry.get().as_deref() != Some(title) => {
                    entry.insert(None);
                }
                Entry::Occupied(_) => {}
            }
        }
    }
    let games: BTreeMap<String, String> = games
        .into_iter()
        .filter_map(|(key, title)| Some((key, title?)))
        .collect();
    if games.is_empty() {
        bail!("Discord's game list contained no Windows games");
    }
    Ok(games)
}

fn match_catalog_line<'a>(line: &'a str, path: &str) -> Option<(&'a str, &'a str)> {
    let (key, title) = line.split_once('\t')?;
    let matches = path == key
        || path
            .strip_suffix(key)
            .is_some_and(|parent| parent.ends_with('/'));
    matches.then_some((key, title))
}

#[cfg(test)]
fn lookup<'a>(catalog: &'a str, path: &str) -> Option<&'a str> {
    let mut best: Option<(&str, &str)> = None;
    for line in catalog.lines() {
        if let Some((key, title)) = match_catalog_line(line, path)
            && best.is_none_or(|(longest, _)| key.len() > longest.len())
        {
            best = Some((key, title));
        }
    }
    best.map(|(_, title)| title)
}

fn lookup_in_file(catalog_path: &Path, path: &str) -> Option<String> {
    let file = std::fs::File::open(catalog_path).ok()?;
    let mut reader = BufReader::with_capacity(8 * 1024, file.take(MAX_CATALOG));
    let mut line = String::with_capacity(128);
    let mut best: Option<(usize, String)> = None;
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let trimmed = line.trim_end_matches(['\r', '\n']);
                if let Some((key, title)) = match_catalog_line(trimmed, path)
                    && best.as_ref().is_none_or(|(len, _)| key.len() > *len)
                {
                    best = Some((key.len(), title.to_owned()));
                }
            }
            Err(_) => return None,
        }
    }
    best.map(|(_, title)| title)
}

fn normalize(path: &Path) -> String {
    path.to_string_lossy().to_lowercase().replace('\\', "/")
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
        // SAFETY: the handle came from WinHTTP and is closed exactly once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn check(ok: i32, what: &str) -> Result<()> {
    if ok == 0 {
        bail!("{what} failed: {}", std::io::Error::last_os_error());
    }
    Ok(())
}

fn download_catalog() -> Result<Vec<u8>> {
    let agent = wide("Nexory Crosshair");
    let host = wide("discord.com");
    let verb = wide("GET");
    let object = wide("/api/v10/applications/detectable");
    // SAFETY: every pointer is a live NUL-terminated string or an out-parameter on this stack
    // frame, and each handle is used only while its `Internet` wrapper is alive.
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
        check(
            WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 30_000),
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
        check(
            WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0),
            "WinHttpSendRequest",
        )?;
        check(
            WinHttpReceiveResponse(request.0, null_mut()),
            "WinHttpReceiveResponse",
        )?;
        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        check(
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
            bail!("Discord's game list returned HTTP {status}");
        }
        let started = Instant::now();
        let mut body = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            check(
                WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &raw mut read,
                ),
                "WinHttpReadData",
            )?;
            if read == 0 {
                return Ok(body);
            }
            if body.len() + read as usize > MAX_DOWNLOAD || started.elapsed() > DOWNLOAD_DEADLINE {
                bail!("Discord's game list exceeded the download limit");
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focus {
    Game(String),
    Editor,
    Other,
}

struct Identity {
    exe: String,
    title: Option<String>,
    is_self: bool,
}

pub struct Detector {
    own_image: Option<String>,
    remembered: HashMap<(u32, u64), Identity>,
}

impl Detector {
    pub fn new() -> Self {
        Self {
            own_image: std::env::current_exe().ok().map(|p| normalize(&p)),
            remembered: HashMap::new(),
        }
    }

    pub fn forget(&mut self) {
        self.remembered.clear();
    }

    pub fn classify_foreground(&mut self, rules: &AutoShow) -> Focus {
        // SAFETY: Stateless query; null is handled by `classify`.
        let hwnd = unsafe { GetForegroundWindow() };
        self.classify(hwnd, rules)
    }

    pub fn is_foreground_editor(&self) -> bool {
        // SAFETY: Stateless query; null is handled below.
        let hwnd = unsafe { GetForegroundWindow() };
        let mut pid = 0;
        // SAFETY: `pid` is a valid out-parameter.
        unsafe { GetWindowThreadProcessId(hwnd, &raw mut pid) };
        if hwnd.is_null() || pid == 0 {
            return false;
        }
        if pid == std::process::id() {
            return true;
        }
        let Some(process) = ProcessHandle::open(pid) else {
            return false;
        };
        if let Some(created) = process.creation_time()
            && let Some(identity) = self.remembered.get(&(pid, created))
        {
            return identity.is_self;
        }
        let Some(path) = process.image_path() else {
            return false;
        };
        self.own_image.as_deref() == Some(normalize(&path).as_str())
    }

    fn classify(&mut self, hwnd: HWND, rules: &AutoShow) -> Focus {
        let mut pid = 0;
        // SAFETY: `pid` is a valid out-parameter.
        unsafe { GetWindowThreadProcessId(hwnd, &raw mut pid) };
        if hwnd.is_null() || pid == 0 {
            return Focus::Other;
        }
        if pid == std::process::id() {
            return Focus::Editor;
        }
        let Some(process) = ProcessHandle::open(pid) else {
            return Focus::Other;
        };
        let Some(created) = process.creation_time() else {
            return Focus::Other;
        };
        if !self.remembered.contains_key(&(pid, created)) {
            let Some(identity) = self.identify(&process) else {
                return Focus::Other;
            };
            if self.remembered.len() >= MAX_REMEMBERED {
                self.remembered.clear();
            }
            self.remembered.insert((pid, created), identity);
        }
        decide(&self.remembered[&(pid, created)], rules)
    }

    fn identify(&self, process: &ProcessHandle) -> Option<Identity> {
        let path = normalize(&process.image_path()?);
        let exe = path.rsplit('/').next().unwrap_or_default().to_owned();
        let title = lookup_in_file(&catalog_path(), &path);
        Some(Identity {
            exe,
            title,
            is_self: self.own_image.as_deref() == Some(path.as_str()),
        })
    }
}

fn decide(identity: &Identity, rules: &AutoShow) -> Focus {
    match rules.rules.get(&identity.exe) {
        Some(true) => Focus::Game(
            identity
                .title
                .clone()
                .unwrap_or_else(|| identity.exe.clone()),
        ),
        Some(false) => Focus::Other,
        None if identity.is_self => Focus::Editor,
        None => match &identity.title {
            Some(title) if rules.discord_catalog => Focus::Game(title.clone()),
            _ => Focus::Other,
        },
    }
}

struct ProcessHandle(HANDLE);

impl ProcessHandle {
    fn open(pid: u32) -> Option<Self> {
        // SAFETY: plain call; failure (protected or exited process) returns null.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        (!handle.is_null()).then_some(Self(handle))
    }

    fn creation_time(&self) -> Option<u64> {
        let mut times = [FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        }; 4];
        let [created, exited, kernel, user] = &mut times;
        // SAFETY: valid handle and four writable FILETIMEs.
        let ok = unsafe { GetProcessTimes(self.0, created, exited, kernel, user) };
        (ok != 0)
            .then(|| u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime))
    }

    fn image_path(&self) -> Option<PathBuf> {
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: `buf` holds `len` UTF-16 units; the call writes at most that many.
        let ok = unsafe {
            QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &raw mut len)
        };
        if ok == 0 {
            return None;
        }
        Some(std::ffi::OsString::from_wide(&buf[..len as usize]).into())
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenProcess and is closed exactly once.
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(feature = "settings-ui")]
pub fn running_apps() -> Vec<String> {
    use windows_sys::Win32::Foundation::LPARAM;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GetWindow, GetWindowTextLengthW, IsWindowVisible,
    };

    unsafe extern "system" fn collect(hwnd: HWND, windows: LPARAM) -> i32 {
        // SAFETY: `windows` is the `Vec` passed to EnumWindows below, alive for the whole call.
        let windows = unsafe { &mut *(windows as *mut Vec<HWND>) };
        // SAFETY: plain queries on a window handle supplied by EnumWindows.
        let listed = unsafe {
            IsWindowVisible(hwnd) != 0
                && GetWindow(hwnd, GW_OWNER).is_null()
                && GetWindowTextLengthW(hwnd) > 0
        };
        if listed {
            windows.push(hwnd);
        }
        1
    }

    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the callback only touches `windows` through the LPARAM, during this call.
    unsafe { EnumWindows(Some(collect), (&raw mut windows) as LPARAM) };
    let own = std::env::current_exe().ok().map(|p| normalize(&p));
    let mut apps: Vec<String> = windows
        .into_iter()
        .filter_map(|hwnd| {
            let mut pid = 0;
            // SAFETY: `pid` is a valid out-parameter for `GetWindowThreadProcessId`.
            unsafe { GetWindowThreadProcessId(hwnd, &raw mut pid) };
            if pid == 0 {
                return None;
            }
            let path = normalize(&ProcessHandle::open(pid)?.image_path()?);
            (own.as_deref() != Some(path.as_str()))
                .then(|| path.rsplit('/').next().unwrap_or_default().to_owned())
        })
        .filter(|exe| {
            !exe.is_empty()
                && !matches!(
                    exe.as_str(),
                    "explorer.exe"
                        | "applicationframehost.exe"
                        | "textinputhost.exe"
                        | "systemsettings.exe"
                )
        })
        .collect();
    apps.sort();
    apps.dedup();
    apps
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISCORD_SAMPLE: &[u8] = br#"[
        {"name":"DayZ","executables":[
            {"os":"win32","name":"dayz_x64.exe","is_launcher":false},
            {"os":"win32","name":"DayZ/DayZUninstaller.exe","is_launcher":false},
            {"os":"darwin","name":"DayZ.app","is_launcher":false}]},
        {"name":"Counter-Strike 2","executables":[
            {"os":"win32","name":"game/bin/win64/cs2.exe","is_launcher":false},
            {"os":"win32","name":"steam.exe","is_launcher":true}]},
        {"name":"Half-Life 2","executables":[{"os":"win32","name":">hl2.exe","is_launcher":false}]},
        {"name":"Some Mod","executables":[{"os":"win32","name":"mod.exe","arguments":"-game x"}]},
        {"name":"One","executables":[{"os":"win32","name":"shared.exe"}]},
        {"name":"Two","executables":[{"os":"win32","name":"shared.exe"}]},
        {"name":"Escape","executables":[{"os":"win32","name":"../evil.exe"}]},
        {"name":"No executables"}
    ]"#;

    #[test]
    fn keeps_only_unambiguous_windows_game_executables() {
        let games = parse_catalog(DISCORD_SAMPLE).unwrap();
        assert_eq!(
            games,
            BTreeMap::from([
                ("dayz_x64.exe".into(), "DayZ".into()),
                ("game/bin/win64/cs2.exe".into(), "Counter-Strike 2".into()),
            ])
        );
    }

    #[test]
    fn rejects_an_empty_list() {
        assert!(parse_catalog(b"[]").is_err());
        assert!(parse_catalog(b"not json").is_err());
    }

    #[test]
    fn lookup_matches_whole_trailing_path_parts_and_prefers_the_longest() {
        let catalog =
            "cs2.exe\tGeneric\ndayz_x64.exe\tDayZ\ngame/bin/win64/cs2.exe\tCounter-Strike 2\n";
        let steam = "c:/program files (x86)/steam/steamapps/common/";
        assert_eq!(
            lookup(catalog, &format!("{steam}dayz/dayz_x64.exe")),
            Some("DayZ")
        );
        assert_eq!(
            lookup(
                catalog,
                &format!("{steam}counter-strike global offensive/game/bin/win64/cs2.exe")
            ),
            Some("Counter-Strike 2")
        );
        assert_eq!(lookup(catalog, "d:/other/cs2.exe"), Some("Generic"));
        assert_eq!(lookup(catalog, "c:/tools/notdayz_x64.exe"), None);
        assert_eq!(lookup(catalog, "dayz_x64.exe"), Some("DayZ"));
    }

    #[test]
    fn catalog_file_round_trips_and_freshness_follows_mtime() {
        let dir = std::env::temp_dir().join(format!("nexory-games-{}", std::process::id()));
        let path = dir.join(CATALOG_FILE);
        assert!(is_catalog_stale(&path), "a missing catalog is stale");
        let games = parse_catalog(DISCORD_SAMPLE).unwrap();
        write_catalog(&path, &games).unwrap();
        assert!(!is_catalog_stale(&path));
        assert_eq!(
            lookup_in_file(&path, "e:/games/dayz/dayz_x64.exe").as_deref(),
            Some("DayZ")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rules_override_the_catalog_and_the_editor_stays_visible() {
        let identity = |exe: &str, title: Option<&str>, is_self| Identity {
            exe: exe.into(),
            title: title.map(Into::into),
            is_self,
        };
        let dayz = identity("dayz_x64.exe", Some("DayZ"), false);
        let notepad = identity("notepad.exe", None, false);
        let mut rules = AutoShow::default();

        assert_eq!(decide(&dayz, &rules), Focus::Game("DayZ".into()));
        assert_eq!(decide(&notepad, &rules), Focus::Other);
        assert_eq!(
            decide(&identity("nexory-crosshair.exe", None, true), &rules),
            Focus::Editor
        );

        rules.discord_catalog = false;
        assert_eq!(
            decide(&dayz, &rules),
            Focus::Other,
            "catalog off: only rules count"
        );

        rules.rules.insert("notepad.exe".into(), true);
        rules.rules.insert("dayz_x64.exe".into(), false);
        rules.discord_catalog = true;
        assert_eq!(decide(&notepad, &rules), Focus::Game("notepad.exe".into()));
        assert_eq!(
            decide(&dayz, &rules),
            Focus::Other,
            "a rule overrides the catalog"
        );
    }

    #[test]
    fn the_null_window_is_never_a_game() {
        assert_eq!(
            Detector::new().classify(null_mut(), &AutoShow::default()),
            Focus::Other
        );
    }
}
