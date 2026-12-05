// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering};

use anyhow::{Result, anyhow, bail, ensure};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromPoint, MonitorFromWindow, ReleaseDC, SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MOVESIZEEND, GetClassNameW, GetForegroundWindow, HTTRANSPARENT, HWND_TOPMOST,
    KillTimer, MA_NOACTIVATE, OBJID_WINDOW, PostMessageW, RegisterClassExW, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetTimer, SetWindowPos, ShowWindow,
    ULW_ALPHA, UpdateLayeredWindow, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
    WM_CLOSE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_SETTINGCHANGE,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::render::Frame;
use crate::win::wide;

pub const CLASS_NAME: &str = "NexoryCrosshairOverlay";

pub const WM_APP_RELOAD: u32 = WM_APP + 1;
pub const WM_APP_OPEN_SETTINGS: u32 = WM_APP + 2;
pub const WM_APP_FOREGROUND: u32 = WM_APP + 3;
pub const WM_APP_DISPLAY: u32 = WM_APP + 4;
pub const WM_APP_CATALOG: u32 = WM_APP + 5;
pub const WM_APP_UPDATE: u32 = WM_APP + 6;

pub const TIMER_GIF: usize = 1;
pub const TIMER_SAVE: usize = 2;

static OVERLAY_HWND: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub handle: HMONITOR,
    pub center_x: i32,
    pub center_y: i32,
    pub height: u32,
}

pub struct Overlay {
    hwnd: HWND,
    surface: Option<Surface>,
    hooks: Vec<HWINEVENTHOOK>,
    shown: bool,
}

impl Overlay {
    pub fn new() -> Result<Self> {
        let class = wide(CLASS_NAME);
        // SAFETY: standard window-class registration and creation; all pointers outlive the calls.
        let hwnd = unsafe {
            let hinstance = GetModuleHandleW(null());
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: hinstance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            if RegisterClassExW(&raw const wc) == 0 {
                bail!(
                    "RegisterClassExW failed: {}",
                    std::io::Error::last_os_error()
                );
            }
            CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                hinstance,
                null(),
            )
        };
        if hwnd.is_null() {
            bail!(
                "CreateWindowExW failed: {}",
                std::io::Error::last_os_error()
            );
        }
        OVERLAY_HWND.store(hwnd, Ordering::Release);

        let mut hooks = Vec::new();
        for event in [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MOVESIZEEND] {
            // SAFETY: out-of-context hook: the callback runs on this thread from GetMessageW.
            let hook = unsafe {
                SetWinEventHook(
                    event,
                    event,
                    null_mut(),
                    Some(on_win_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if !hook.is_null() {
                hooks.push(hook);
            }
        }
        Ok(Self {
            hwnd,
            surface: None,
            hooks,
            shown: false,
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn present(&mut self, frame: &Frame, x: i32, y: i32, opacity: f32) -> Result<()> {
        let (w, h) = (frame.width as i32, frame.height as i32);
        let expected_bytes = (frame.width as usize)
            .checked_mul(frame.height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| {
                anyhow!(
                    "frame dimensions overflow: {}x{}",
                    frame.width,
                    frame.height
                )
            })?;
        ensure!(
            frame.bgra.len() == expected_bytes,
            "frame buffer length {} does not match {}x{} BGRA",
            frame.bgra.len(),
            frame.width,
            frame.height
        );
        if self.surface.as_ref().is_none_or(|s| s.w != w || s.h != h) {
            self.surface = None;
            self.surface = Some(Surface::new(w, h)?);
        }
        let surface = self.surface.as_ref().expect("surface was just created");
        // SAFETY: `Surface::new` allocated `w * h * 4` bytes and length was verified above.
        unsafe {
            std::ptr::copy_nonoverlapping(frame.bgra.as_ptr(), surface.bits, frame.bgra.len());
        }

        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let dst = POINT { x, y };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        // SAFETY: Valid owned window and memory DC with our DIB selected; stack structs outlive the call.
        let ok = unsafe {
            let screen = GetDC(null_mut());
            let ok = UpdateLayeredWindow(
                self.hwnd,
                screen,
                &raw const dst,
                &raw const size,
                surface.dc,
                &raw const src,
                0,
                &raw const blend,
                ULW_ALPHA,
            );
            if !screen.is_null() {
                ReleaseDC(null_mut(), screen);
            }
            ok
        };
        if ok == 0 {
            bail!(
                "UpdateLayeredWindow failed: {}",
                std::io::Error::last_os_error()
            );
        }
        if !self.shown {
            // SAFETY: `self.hwnd` is our owned top-level overlay window.
            unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
            self.shown = true;
        }
        Ok(())
    }

    pub fn release_surface(&mut self) {
        self.surface = None;
    }

    pub fn hide(&mut self) {
        self.kill_timer(TIMER_GIF);
        if self.shown {
            // SAFETY: `self.hwnd` is our owned top-level overlay window.
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
        }
        self.surface = None;
    }

    pub fn reassert_topmost(&self) {
        if self.shown {
            // SAFETY: `self.hwnd` is our owned top-level overlay window.
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
        }
    }

    pub fn set_timer(&self, id: usize, ms: u32) {
        // SAFETY: `self.hwnd` is owned by this thread.
        unsafe { SetTimer(self.hwnd, id, ms.max(10), None) };
    }

    pub fn kill_timer(&self, id: usize) {
        // SAFETY: `self.hwnd` is owned by this thread.
        unsafe { KillTimer(self.hwnd, id) };
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        OVERLAY_HWND.store(null_mut(), Ordering::Release);
        self.surface = None;
        // SAFETY: handles were created by us and are released exactly once.
        unsafe {
            for hook in self.hooks.drain(..) {
                UnhookWinEvent(hook);
            }
            DestroyWindow(self.hwnd);
        }
    }
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl Surface {
    fn new(w: i32, h: i32) -> Result<Self> {
        ensure!(w > 0 && h > 0, "invalid surface size {w}x{h}");
        // SAFETY: GDI object creation; every failure path releases everything already allocated.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                bail!("CreateCompatibleDC failed");
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(
                dc,
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                null_mut(),
                0,
            );
            if bitmap.is_null() || bits.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(dc);
                return Err(anyhow!("CreateDIBSection({w}x{h}) failed"));
            }
            let previous = SelectObject(dc, bitmap);
            Ok(Self {
                dc,
                bitmap,
                previous,
                bits: bits.cast(),
                w,
                h,
            })
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: deselect before deleting; each handle is released exactly once.
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_CLOSE => 0,
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            // SAFETY: Posting to our own window.
            unsafe { PostMessageW(hwnd, WM_APP_DISPLAY, 0, 0) };
            // SAFETY: Default window procedure with original arguments.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        // SAFETY: Default window procedure with original arguments.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn on_win_event(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_object != OBJID_WINDOW {
        return;
    }
    let target = OVERLAY_HWND.load(Ordering::Acquire);
    if !target.is_null() {
        // SAFETY: posting to our own (possibly just-destroyed, which is harmless) window.
        unsafe { PostMessageW(target, WM_APP_FOREGROUND, 0, 0) };
    }
}

fn monitor_info(handle: HMONITOR) -> Option<Monitor> {
    // SAFETY: `MONITORINFO` is plain data with `cbSize` set before calling `GetMonitorInfoW`.
    unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(handle, &raw mut mi) == 0 {
            return None;
        }
        let RECT {
            left,
            top,
            right,
            bottom,
        } = mi.rcMonitor;
        Some(Monitor {
            handle,
            center_x: left + (right - left) / 2,
            center_y: top + (bottom - top) / 2,
            height: (bottom - top).max(1) as u32,
        })
    }
}

pub fn primary_monitor() -> Monitor {
    // SAFETY: Stateless query for the monitor containing screen origin `(0, 0)`.
    let handle = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    monitor_info(handle).unwrap_or(Monitor {
        handle,
        center_x: 960,
        center_y: 540,
        height: 1080,
    })
}

pub fn foreground_monitor() -> Option<Monitor> {
    // SAFETY: Plain Win32 queries; stale handles fail harmlessly.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return None;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(
            class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
                | "XamlExplorerHostIslandWindow"
        ) {
            return None;
        }
        monitor_info(MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY))
    }
}
