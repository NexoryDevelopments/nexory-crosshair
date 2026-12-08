// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;
use std::ptr::null_mut;

use anyhow::{Context as _, Result};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PostQuitMessage, TranslateMessage, WM_TIMER,
};

use crate::config::{self, Config, MAX_OFFSET, Selected};
use crate::games::{self, Detector, Focus};
use crate::hotkeys::{Action, Hotkeys};
use crate::overlay::{
    self, Monitor, Overlay, TIMER_GIF, TIMER_SAVE, WM_APP_CATALOG, WM_APP_DISPLAY,
    WM_APP_FOREGROUND, WM_APP_OPEN_SETTINGS, WM_APP_RELOAD, WM_APP_UPDATE,
};
use crate::render::{self, Content};
use crate::tray::{self, Tray, TrayCommand};
use crate::updates;
use crate::win;

const OVERLAY_MUTEX: &str = "Local\\NexoryCrosshair.Overlay";
const SAVE_DEBOUNCE_MS: u32 = 750;

pub fn run() -> Result<()> {
    if !win::single_instance(OVERLAY_MUTEX) {
        win::post_to_overlay(WM_APP_OPEN_SETTINGS);
        return Ok(());
    }
    let path = config::config_path();
    let (cfg, config_error) = match Config::load(&path) {
        Ok(cfg) => (cfg, None),
        Err(e) => (
            Config::default(),
            Some(format!("config.toml invalid, using defaults: {e:#}")),
        ),
    };
    win::enable_system_menu_theme();
    let overlay = Overlay::new()?;
    let tray = Tray::new(&cfg, tray::Status::default())?;
    let monitor = if cfg.follow_active_monitor {
        overlay::foreground_monitor().unwrap_or_else(overlay::primary_monitor)
    } else {
        overlay::primary_monitor()
    };
    let mut app = App {
        path,
        cfg,
        errors: Errors {
            config: config_error,
            ..Errors::default()
        },
        overlay,
        tray,
        hotkeys: Hotkeys::new()?,
        detector: Detector::new(),
        focus: Focus::Other,
        content: None,
        content_key: None,
        monitor,
        update: None,
        save_pending: false,
        quit: false,
    };
    app.apply_config();
    if !app.cfg.start_minimized {
        app.open_settings();
    }
    win::trim_working_set();
    app.run_message_loop();
    app.flush_save();
    Ok(())
}

#[derive(Default)]
struct Errors {
    // While set, config.toml is never overwritten so a typo isn't clobbered with defaults.
    config: Option<String>,
    content: Option<String>,
    present: Option<String>,
    save: Option<String>,
    launch: Option<String>,
    hotkeys: Vec<String>,
}

impl Errors {
    fn summary(&self) -> Option<String> {
        let all: Vec<&str> = self
            .config
            .iter()
            .chain(&self.content)
            .chain(&self.present)
            .chain(&self.save)
            .chain(&self.launch)
            .chain(&self.hotkeys)
            .map(String::as_str)
            .collect();
        (!all.is_empty()).then(|| all.join(" | "))
    }
}

struct App {
    path: PathBuf,
    cfg: Config,
    errors: Errors,
    overlay: Overlay,
    tray: Tray,
    hotkeys: Hotkeys,
    detector: Detector,
    focus: Focus,
    content: Option<Content>,
    content_key: Option<String>,
    monitor: Monitor,
    update: Option<updates::Status>,
    save_pending: bool,
    quit: bool,
}

impl App {
    fn run_message_loop(&mut self) {
        // SAFETY: `MSG` is a plain C struct initialized before `GetMessageW` fills it.
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while !self.quit {
            // SAFETY: Runs on the thread that owns all overlay, tray, and hotkey windows.
            let r = unsafe { GetMessageW(&raw mut msg, null_mut(), 0, 0) };
            if r == 0 || r == -1 {
                break;
            }
            if msg.hwnd == self.overlay.hwnd() && self.handle_own_message(&msg) {
                continue;
            }
            // SAFETY: Dispatching the message just retrieved by `GetMessageW`.
            unsafe {
                TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
            }
            for command in Tray::poll() {
                self.on_tray(command);
            }
            for action in self.hotkeys.poll() {
                self.on_action(action);
            }
        }
    }

    fn handle_own_message(&mut self, msg: &MSG) -> bool {
        match msg.message {
            WM_TIMER if msg.wParam == TIMER_GIF => self.on_gif_tick(),
            WM_TIMER if msg.wParam == TIMER_SAVE => {
                self.overlay.kill_timer(TIMER_SAVE);
                self.flush_save();
            }
            WM_APP_RELOAD => self.reload_from_disk(),
            WM_APP_OPEN_SETTINGS => self.open_settings(),
            WM_APP_FOREGROUND => self.on_foreground_changed(),
            WM_APP_DISPLAY => self.on_display_changed(),
            WM_APP_CATALOG => {
                self.detector.forget();
                self.update_focus();
            }
            WM_APP_UPDATE => {
                if self.cfg.check_for_updates {
                    self.update = updates::cached_status(&updates::cache_path());
                    self.refresh_tray();
                }
            }
            _ => return false,
        }
        true
    }

    fn apply_config(&mut self) {
        self.cfg.sanitize();
        self.errors.hotkeys = self.hotkeys.bind(&self.cfg.hotkeys);
        if self.cfg.auto_show.enabled && self.cfg.auto_show.discord_catalog {
            games::refresh_catalog_in_background(WM_APP_CATALOG);
        }
        if self.cfg.check_for_updates {
            self.update = updates::cached_status(&updates::cache_path());
            updates::refresh_in_background(WM_APP_UPDATE);
        } else {
            self.update = None;
        }
        self.focus = self.classify_focus();
        self.load_content(false);
        self.present();
        self.refresh_tray();
    }

    fn is_shown(&self) -> bool {
        if !self.cfg.visible {
            return false;
        }
        if self.cfg.hide_in_settings && self.focus == Focus::Editor {
            return false;
        }
        !self.cfg.auto_show.enabled || self.focus != Focus::Other
    }

    fn classify_focus(&mut self) -> Focus {
        if self.cfg.auto_show.enabled {
            self.detector.classify_foreground(&self.cfg.auto_show)
        } else if self.cfg.hide_in_settings && self.detector.is_foreground_editor() {
            Focus::Editor
        } else {
            Focus::Other
        }
    }

    fn update_focus(&mut self) {
        let focus = self.classify_focus();
        if focus != self.focus {
            self.focus = focus;
            self.present();
            self.refresh_tooltip();
        }
    }

    fn activity(&self) -> Option<String> {
        if !self.cfg.visible {
            return Some("hidden".into());
        }
        if self.cfg.hide_in_settings && self.focus == Focus::Editor {
            return Some("hidden in settings".into());
        }
        if !self.cfg.auto_show.enabled {
            return None;
        }
        Some(match &self.focus {
            Focus::Game(title) => title.clone(),
            Focus::Editor => "editing".into(),
            Focus::Other => "waiting for a game".into(),
        })
    }

    fn with_tray_status(&self, f: impl FnOnce(tray::Status<'_>)) {
        let problem = self.errors.summary();
        let activity = self.activity();
        let update_available = self
            .update
            .as_ref()
            .filter(|_| self.cfg.check_for_updates)
            .and_then(|status| match status {
                updates::Status::Available { version, .. } => Some(version.as_str()),
                updates::Status::UpToDate => None,
            });
        f(tray::Status {
            problem: problem.as_deref(),
            activity: activity.as_deref(),
            config_invalid: self.errors.config.is_some(),
            update_available,
        });
    }

    fn refresh_tray(&self) {
        self.with_tray_status(|status| self.tray.refresh(&self.cfg, status));
    }

    fn refresh_tooltip(&self) {
        self.with_tray_status(|status| self.tray.set_tooltip(status));
    }

    fn load_content(&mut self, force: bool) {
        let Some(crosshair) = self.cfg.active() else {
            self.content = None;
            self.content_key = None;
            self.errors.content = Some("no crosshair selected".into());
            return;
        };
        let key = render::content_key(&crosshair, self.monitor.height);
        if !force && self.content_key.as_ref() == Some(&key) {
            return;
        }
        self.overlay.kill_timer(TIMER_GIF);
        self.content = None;
        match render::load_content(&crosshair, self.monitor.height) {
            Ok(content) => {
                self.content = Some(content);
                self.errors.content = None;
            }
            Err(e) => self.errors.content = Some(format!("{}: {e:#}", crosshair.name)),
        }
        self.content_key = Some(key);
        win::trim_working_set();
    }

    fn present(&mut self) {
        let (Some(content), true) = (&self.content, self.is_shown()) else {
            self.overlay.hide();
            return;
        };
        let placement = self.cfg.active_placement();
        let frame = content.frame();
        let x = self.monitor.center_x - frame.anchor_x + placement.offset_x;
        let y = self.monitor.center_y - frame.anchor_y + placement.offset_y;
        if let Err(e) = self.overlay.present(frame, x, y, placement.opacity) {
            self.errors.present = Some(format!("{e:#}"));
            self.refresh_tray();
            return;
        }
        if self.errors.present.take().is_some() {
            self.refresh_tray();
        }
        match content {
            Content::Animated(gif) => self.overlay.set_timer(TIMER_GIF, gif.delay_ms()),
            Content::Static(_) => self.overlay.release_surface(),
        }
    }

    fn on_gif_tick(&mut self) {
        if let Some(Content::Animated(gif)) = &mut self.content {
            gif.advance();
            self.present();
        } else {
            self.overlay.kill_timer(TIMER_GIF);
        }
    }

    fn set_monitor(&mut self, monitor: Monitor) {
        if monitor != self.monitor {
            self.monitor = monitor;
            self.load_content(false);
            self.present();
        }
    }

    fn on_foreground_changed(&mut self) {
        if self.cfg.follow_active_monitor
            && let Some(monitor) = overlay::foreground_monitor()
        {
            self.set_monitor(monitor);
        }
        self.update_focus();
        self.overlay.reassert_topmost();
    }

    fn on_display_changed(&mut self) {
        win::flush_menu_themes();
        self.monitor = if self.cfg.follow_active_monitor {
            overlay::foreground_monitor().unwrap_or_else(overlay::primary_monitor)
        } else {
            overlay::primary_monitor()
        };
        self.load_content(false);
        self.present();
    }

    fn schedule_save(&mut self) {
        if self.errors.config.is_none() {
            self.save_pending = true;
            self.overlay.set_timer(TIMER_SAVE, SAVE_DEBOUNCE_MS);
        }
    }

    fn flush_save(&mut self) {
        if !self.save_pending || self.errors.config.is_some() {
            return;
        }
        self.save_pending = false;
        match self.cfg.save(&self.path) {
            Ok(()) => {
                if self.errors.save.take().is_some() {
                    self.refresh_tray();
                }
            }
            Err(e) => {
                self.errors.save = Some(format!("saving config: {e:#}"));
                self.refresh_tray();
            }
        }
    }

    fn reload_from_disk(&mut self) {
        self.overlay.kill_timer(TIMER_SAVE);
        self.save_pending = false;
        self.errors.save = None;
        match Config::load(&self.path) {
            Ok(cfg) => {
                if self.errors.config.is_none()
                    && self.content_key.is_some()
                    && cfg.same_settings(&self.cfg)
                {
                    self.cfg.ui = cfg.ui;
                    return;
                }
                let monitor_mode_changed =
                    cfg.follow_active_monitor != self.cfg.follow_active_monitor;
                self.cfg = cfg;
                self.errors.config = None;
                if monitor_mode_changed {
                    self.on_display_changed();
                }
            }
            Err(e) => self.errors.config = Some(format!("config.toml invalid: {e:#}")),
        }
        self.apply_config();
    }

    fn on_tray(&mut self, command: TrayCommand) {
        match command {
            TrayCommand::ToggleVisible => self.on_action(Action::ToggleVisible),
            TrayCommand::Select(selected) => self.select(selected),
            TrayCommand::OpenSettings => self.open_settings(),
            TrayCommand::OpenConfigFile => {
                self.flush_save();
                win::shell_open(&self.path);
            }
            TrayCommand::Reload => {
                self.content_key = None;
                self.reload_from_disk();
            }
            TrayCommand::OpenUpdate => {
                if self.cfg.check_for_updates
                    && let Some(status) = &self.update
                {
                    let _ = updates::open_release(status);
                }
            }
            TrayCommand::Quit => {
                self.quit = true;
                // SAFETY: Signals the current thread's message loop to exit cleanly.
                unsafe { PostQuitMessage(0) };
            }
        }
    }

    fn on_action(&mut self, action: Action) {
        match action {
            Action::ToggleVisible => {
                self.cfg.visible = !self.cfg.visible;
                self.present();
                self.refresh_tray();
                self.schedule_save();
            }
            Action::NextPreset | Action::PrevPreset => {
                let step = if action == Action::NextPreset { 1 } else { -1 };
                if let Some(next) = self.cfg.cycle(step) {
                    self.select(next);
                }
            }
            Action::Nudge(dx, dy) => {
                let active = self.cfg.active.clone();
                if let Some(p) = self.cfg.placement_mut(&active) {
                    p.offset_x = p.offset_x.saturating_add(dx).clamp(-MAX_OFFSET, MAX_OFFSET);
                    p.offset_y = p.offset_y.saturating_add(dy).clamp(-MAX_OFFSET, MAX_OFFSET);
                    self.present();
                    self.schedule_save();
                }
            }
            Action::ResetOffset => {
                let active = self.cfg.active.clone();
                if let Some(p) = self.cfg.placement_mut(&active) {
                    (p.offset_x, p.offset_y) = (0, 0);
                    self.present();
                    self.schedule_save();
                }
            }
            Action::OpenSettings => self.open_settings(),
        }
    }

    fn select(&mut self, selected: Selected) {
        if self.cfg.resolve(&selected).is_some() {
            self.cfg.active = selected;
            self.load_content(false);
            self.present();
            self.refresh_tray();
            self.schedule_save();
        }
    }

    fn open_settings(&mut self) {
        self.flush_save();
        if !cfg!(feature = "settings-ui") {
            win::shell_open(&self.path);
            return;
        }
        let spawned = std::env::current_exe()
            .context("locating executable")
            .and_then(|exe| {
                std::process::Command::new(exe)
                    .arg("--settings")
                    .spawn()
                    .context("starting settings")
            });
        match spawned {
            Ok(_) => {
                if self.errors.launch.take().is_some() {
                    self.refresh_tray();
                }
            }
            Err(e) => {
                self.errors.launch = Some(format!("{e:#}"));
                self.refresh_tray();
            }
        }
    }
}
