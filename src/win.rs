// SPDX-License-Identifier: GPL-3.0-or-later

use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;
use std::ptr::{null, null_mut};

use anyhow::{Context as _, Result, anyhow, bail};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HMODULE, HWND, RPC_E_CHANGED_MODE, S_FALSE,
    S_OK,
};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, SetProcessWorkingSetSize,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, MB_ICONERROR, MB_OK, MessageBoxW, PostMessageW, SW_SHOWNORMAL,
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn set_dpi_awareness() {
    // SAFETY: Process-wide DPI configuration; harmless if already set.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub fn single_instance(name: &str) -> bool {
    let name = wide(name);
    // SAFETY: `name` is NUL-terminated UTF-16; handle is intentionally leaked until process exit.
    unsafe {
        let handle = CreateMutexW(null(), 0, name.as_ptr());
        if handle.is_null() {
            return false;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return false;
        }
        true
    }
}

fn find_window_by_class(class: &str) -> Option<HWND> {
    let class = wide(class);
    // SAFETY: `class` is NUL-terminated UTF-16.
    let hwnd = unsafe { FindWindowW(class.as_ptr(), null()) };
    (!hwnd.is_null()).then_some(hwnd)
}

pub fn post_to_overlay(msg: u32) -> bool {
    match find_window_by_class(crate::overlay::CLASS_NAME) {
        // SAFETY: `PostMessageW` tolerates stale handles.
        Some(hwnd) => unsafe { PostMessageW(hwnd, msg, 0, 0) != 0 },
        None => false,
    }
}

#[cfg(feature = "settings-ui")]
pub fn focus_window_by_title(title: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    let title = wide(title);
    // SAFETY: `title` is NUL-terminated UTF-16; each call tolerates a stale handle.
    unsafe {
        let hwnd = FindWindowW(null(), title.as_ptr());
        if !hwnd.is_null() {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
        }
    }
}

pub fn trim_working_set() {
    // SAFETY: `(-1, -1)` is the documented working-set trim request.
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

pub fn shell_open(path: &Path) {
    let verb = wide("open");
    let file = wide_path(path);
    // SAFETY: `verb` and `file` are NUL-terminated UTF-16.
    unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
}

struct StaComGuard(bool);

impl StaComGuard {
    fn init() -> Result<Self> {
        // SAFETY: Initializes COM apartment state on the current thread; paired with `CoUninitialize` in `Drop`.
        let hr = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self(true))
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self(false))
        } else {
            bail!("COM initialization failed (HRESULT 0x{:08X})", hr as u32);
        }
    }
}

impl Drop for StaComGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: Matches the successful `CoInitializeEx` call on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

fn https_url(value: &str) -> Result<url::Url> {
    let url = url::Url::parse(value).map_err(|_| anyhow!("Invalid link"))?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        bail!("Only HTTPS links without credentials can be opened");
    }
    Ok(url)
}

/// Opens a validated HTTPS link in the default browser without spawning a shell process.
pub fn open_https_url(value: &str) -> Result<()> {
    let url = https_url(value)?;
    let _com = StaComGuard::init()?;
    let verb = wide("open");
    let target = wide(url.as_str());
    // SAFETY: `verb` and `target` are NUL-terminated UTF-16; COM is initialized on this thread.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if (result as isize) <= 32 {
        bail!("Windows could not open the link (code {})", result as isize);
    }
    Ok(())
}

pub fn message_box(title: &str, text: &str) {
    let (title, text) = (wide(title), wide(text));
    // SAFETY: `title` and `text` are NUL-terminated UTF-16.
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

pub fn atomic_write(path: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("nexory");
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, contents).with_context(|| format!("writing {}", tmp.display()))?;
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err).with_context(|| format!("replacing {}", path.display()));
    }
    Ok(())
}

fn uxtheme_proc(ordinal: usize) -> Option<unsafe extern "system" fn() -> isize> {
    static MODULE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let module = *MODULE.get_or_init(|| {
        let dll = wide("uxtheme.dll");
        // SAFETY: `dll` is NUL-terminated UTF-16; loaded from System32 for process lifetime.
        unsafe { LoadLibraryExW(dll.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) as usize }
    }) as HMODULE;
    if module.is_null() {
        return None;
    }
    // SAFETY: `module` is a live `uxtheme.dll` handle; `ordinal` is an `INTRESOURCE`.
    unsafe { GetProcAddress(module, ordinal as *const u8) }
}

pub fn enable_system_menu_theme() {
    const ALLOW_DARK: i32 = 1;
    const SET_PREFERRED_APP_MODE_ORDINAL: usize = 135;
    if let Some(proc) = uxtheme_proc(SET_PREFERRED_APP_MODE_ORDINAL) {
        // SAFETY: `uxtheme.dll` ordinal 135 is `SetPreferredAppMode(i32) -> i32`.
        unsafe {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(proc);
            set_mode(ALLOW_DARK);
        }
    }
    flush_menu_themes();
}

pub fn flush_menu_themes() {
    const FLUSH_MENU_THEMES_ORDINAL: usize = 136;
    if let Some(proc) = uxtheme_proc(FLUSH_MENU_THEMES_ORDINAL) {
        // SAFETY: `uxtheme.dll` ordinal 136 is `FlushMenuThemes()`.
        unsafe {
            let flush: unsafe extern "system" fn() = std::mem::transmute(proc);
            flush();
        }
    }
}

#[cfg(feature = "settings-ui")]
mod startup {
    use std::ptr::{null, null_mut};

    use anyhow::{Context as _, Result, anyhow, bail};
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };

    use super::wide;

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const RUN_VALUE_NAME: &str = "NexoryCrosshair";

    struct RegKey(HKEY);

    impl Drop for RegKey {
        fn drop(&mut self) {
            // SAFETY: Handle opened by `RegOpenKeyExW`/`RegCreateKeyExW` and closed once.
            unsafe { RegCloseKey(self.0) };
        }
    }

    pub fn enabled() -> bool {
        let subkey = wide(RUN_SUBKEY);
        let name = wide(RUN_VALUE_NAME);
        let mut handle: HKEY = null_mut();
        // SAFETY: NUL-terminated UTF-16 names; `RegKey` closes `handle` on drop.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_QUERY_VALUE,
                &raw mut handle,
            )
        };
        if status != ERROR_SUCCESS {
            return false;
        }
        let key = RegKey(handle);
        let (mut kind, mut bytes) = (0u32, 0u32);
        // SAFETY: Valid open key, NUL-terminated value name, and writable out-parameters.
        let query = unsafe {
            RegQueryValueExW(
                key.0,
                name.as_ptr(),
                null(),
                &raw mut kind,
                null_mut(),
                &raw mut bytes,
            )
        };
        query == ERROR_SUCCESS && bytes > 2
    }

    pub fn set_enabled(enabled: bool) -> Result<()> {
        let subkey = wide(RUN_SUBKEY);
        let name = wide(RUN_VALUE_NAME);
        let mut handle: HKEY = null_mut();
        // SAFETY: NUL-terminated UTF-16 subkey; `RegKey` closes `handle` on drop.
        let open = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                null(),
                0,
                KEY_SET_VALUE,
                null(),
                &raw mut handle,
                null_mut(),
            )
        };
        if open != ERROR_SUCCESS {
            bail!("opening Windows startup registry key failed (error {open})");
        }
        let key = RegKey(handle);
        if enabled {
            let exe = std::env::current_exe().context("locating executable")?;
            let command = wide(&format!("\"{}\"", exe.display()));
            let byte_len = (command.len() * size_of::<u16>()) as u32;
            // SAFETY: `key.0` is open for `KEY_SET_VALUE`; `command` is NUL-terminated UTF-16.
            let status = unsafe {
                RegSetValueExW(
                    key.0,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    command.as_ptr().cast(),
                    byte_len,
                )
            };
            if status != ERROR_SUCCESS {
                return Err(anyhow!(
                    "writing Windows startup entry failed (error {status})"
                ));
            }
        } else {
            // SAFETY: `key.0` is open for `KEY_SET_VALUE`; `name` is NUL-terminated UTF-16.
            let status = unsafe { RegDeleteValueW(key.0, name.as_ptr()) };
            if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
                return Err(anyhow!(
                    "removing Windows startup entry failed (error {status})"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(feature = "settings-ui")]
pub fn startup_enabled() -> bool {
    startup::enabled()
}

#[cfg(feature = "settings-ui")]
pub fn set_startup_enabled(enabled: bool) -> Result<()> {
    startup::set_enabled(enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sta_com_guard_handles_fresh_sta_and_mta_threads() {
        let sta = std::thread::spawn(|| {
            let guard = StaComGuard::init().unwrap();
            assert!(guard.0);
        });
        sta.join().unwrap();

        let mta = std::thread::spawn(|| {
            use windows_sys::Win32::System::Com::COINIT_MULTITHREADED;
            // SAFETY: Initializes MTA COM on this dedicated test thread and uninitializes before exit.
            let hr = unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) };
            assert!(hr == S_OK || hr == S_FALSE);
            {
                let guard = StaComGuard::init().unwrap();
                assert!(!guard.0);
            }
            // SAFETY: Matches the `CoInitializeEx` call above on this thread.
            unsafe { CoUninitialize() };
        });
        mta.join().unwrap();
    }

    #[test]
    fn shell_links_must_be_plain_https() {
        assert!(https_url("https://github.com/NexoryDevelopments/nexory-crosshair").is_ok());
        for bad in [
            "http://example.com/",
            "file:///C:/Windows/System32/cmd.exe",
            "ms-settings:privacy",
            "https://user:pass@example.com/",
            r"C:\Windows\System32\calc.exe",
            "\"https://example.com\" /select,C:\\",
        ] {
            assert!(open_https_url(bad).is_err(), "{bad}");
        }
    }
}
