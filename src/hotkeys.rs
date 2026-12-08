// SPDX-License-Identifier: GPL-3.0-or-later

use std::str::FromStr;

use anyhow::{Context, Result};
use global_hotkey::hotkey::{HotKey, HotKeyParseError};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ToggleVisible,
    NextPreset,
    PrevPreset,
    Nudge(i32, i32),
    ResetOffset,
    OpenSettings,
}

pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    bound: Vec<(HotKey, Action)>,
}

impl Hotkeys {
    pub fn new() -> Result<Self> {
        Ok(Self {
            manager: GlobalHotKeyManager::new().context("initialising global hotkeys")?,
            bound: Vec::new(),
        })
    }

    pub fn bind(&mut self, cfg: &config::Hotkeys) -> Vec<String> {
        for (hotkey, _) in self.bound.drain(..) {
            let _ = self.manager.unregister(hotkey);
        }
        if !cfg.enabled {
            return Vec::new();
        }
        let mut problems = Vec::new();
        for (name, text, action) in bindings(cfg) {
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            let mut hotkey = match parse(text) {
                Ok(h) => h,
                Err(e) => {
                    problems.push(format!("shortcut {name}: {e}"));
                    continue;
                }
            };
            hotkey.repeat = matches!(action, Action::Nudge(..));
            match self.manager.register(hotkey) {
                Ok(()) => self.bound.push((hotkey, action)),
                Err(global_hotkey::Error::AlreadyRegistered(_)) => {
                    problems.push(format!("{text} is already in use"));
                }
                Err(_) => problems.push(format!("{text} couldn't be registered")),
            }
        }
        problems
    }

    pub fn poll(&self) -> Vec<Action> {
        let mut out = Vec::new();
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state == HotKeyState::Pressed
                && let Some((_, action)) = self.bound.iter().find(|(h, _)| h.id() == event.id)
            {
                out.push(*action);
            }
        }
        out
    }
}

pub fn bindings(cfg: &config::Hotkeys) -> [(&'static str, &str, Action); 9] {
    [
        ("toggle", &cfg.toggle, Action::ToggleVisible),
        ("next_preset", &cfg.next_preset, Action::NextPreset),
        ("prev_preset", &cfg.prev_preset, Action::PrevPreset),
        ("nudge_up", &cfg.nudge_up, Action::Nudge(0, -1)),
        ("nudge_down", &cfg.nudge_down, Action::Nudge(0, 1)),
        ("nudge_left", &cfg.nudge_left, Action::Nudge(-1, 0)),
        ("nudge_right", &cfg.nudge_right, Action::Nudge(1, 0)),
        ("reset_offset", &cfg.reset_offset, Action::ResetOffset),
        ("open_settings", &cfg.open_settings, Action::OpenSettings),
    ]
}

pub fn parse(text: &str) -> Result<HotKey, String> {
    HotKey::from_str(text.trim()).map_err(|e| match e {
        HotKeyParseError::UnsupportedKey(key) => {
            format!("\"{key}\" isn't a key name. Use names like X, F9, Up, Space or Numpad5.")
        }
        HotKeyParseError::EmptyToken(_) | HotKeyParseError::InvalidFormat(_) => {
            "Use modifiers followed by one key, like Alt+Shift+X.".to_owned()
        }
    })
}

#[cfg(feature = "settings-ui")]
pub fn validate(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    parse(text).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_disabled_and_unbound() {
        let defaults = config::Hotkeys::default();
        assert!(!defaults.enabled);
        for (name, text, _) in bindings(&defaults) {
            assert!(text.is_empty(), "{name} should be unbound by default");
        }
        for sample in ["Alt+Shift+X", "Ctrl+Alt+F9", "Alt+Shift+Up"] {
            assert!(parse(sample).is_ok(), "{sample}");
        }
    }

    #[test]
    fn parse_errors_are_written_for_people() {
        assert_eq!(
            parse("Alt+Shift+Nope").unwrap_err(),
            "\"Nope\" isn't a key name. Use names like X, F9, Up, Space or Numpad5."
        );
        assert_eq!(
            parse("Alt+X+Y").unwrap_err(),
            "Use modifiers followed by one key, like Alt+Shift+X."
        );
    }

    #[cfg(feature = "settings-ui")]
    #[test]
    fn an_empty_shortcut_is_valid_and_means_off() {
        assert!(validate("").is_ok());
        assert!(validate("  ").is_ok());
        assert!(validate("Alt+Shift+Nope").is_err());
    }
}
