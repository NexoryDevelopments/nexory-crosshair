// SPDX-License-Identifier: GPL-3.0-or-later

use anyhow::{Context, Result};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use resvg::{tiny_skia, usvg};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};

use crate::config::{Config, Selected};
use crate::presets;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    ToggleVisible,
    Select(Selected),
    OpenSettings,
    OpenConfigFile,
    Reload,
    OpenUpdate,
    Quit,
}

const ID_TOGGLE: &str = "toggle";
const ID_SETTINGS: &str = "settings";
const ID_CONFIG: &str = "config";
const ID_RELOAD: &str = "reload";
const ID_UPDATE: &str = "update";
const ID_QUIT: &str = "quit";
const ID_PRESET_PREFIX: &str = "preset:";
const ID_CUSTOM_PREFIX: &str = "custom:";

#[derive(Clone, Copy, Default)]
pub struct Status<'a> {
    pub problem: Option<&'a str>,
    pub activity: Option<&'a str>,
    pub config_invalid: bool,
    pub update_available: Option<&'a str>,
}

pub struct Tray {
    icon: TrayIcon,
}

impl Tray {
    pub fn new(cfg: &Config, status: Status<'_>) -> Result<Self> {
        let icon = TrayIconBuilder::new()
            .with_icon(app_icon())
            .with_tooltip(tooltip(status))
            .with_menu(Box::new(build_menu(cfg, status)?))
            .with_menu_on_left_click(false)
            .build()
            .context("creating tray icon")?;
        Ok(Self { icon })
    }

    pub fn refresh(&self, cfg: &Config, status: Status<'_>) {
        if let Ok(menu) = build_menu(cfg, status) {
            self.icon.set_menu(Some(Box::new(menu)));
        }
        self.set_tooltip(status);
    }

    pub fn set_tooltip(&self, status: Status<'_>) {
        let _ = self.icon.set_tooltip(Some(tooltip(status)));
    }

    pub fn poll() -> Vec<TrayCommand> {
        let mut out = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            let id = event.id.0.as_str();
            out.push(match id {
                ID_TOGGLE => TrayCommand::ToggleVisible,
                ID_SETTINGS => TrayCommand::OpenSettings,
                ID_CONFIG => TrayCommand::OpenConfigFile,
                ID_RELOAD => TrayCommand::Reload,
                ID_UPDATE => TrayCommand::OpenUpdate,
                ID_QUIT => TrayCommand::Quit,
                _ => match parse_selection(id) {
                    Some(selected) => TrayCommand::Select(selected),
                    None => continue,
                },
            });
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                out.push(TrayCommand::OpenSettings);
            }
        }
        out
    }
}

fn parse_selection(id: &str) -> Option<Selected> {
    if let Some(preset) = id.strip_prefix(ID_PRESET_PREFIX) {
        return Some(Selected::Preset { id: preset.into() });
    }
    let custom = id.strip_prefix(ID_CUSTOM_PREFIX)?.parse().ok()?;
    Some(Selected::Custom { id: custom })
}

fn tooltip(status: Status<'_>) -> String {
    let text = match status.problem.or(status.activity) {
        Some(p) => format!("Nexory Crosshair – {p}"),
        None => return "Nexory Crosshair".to_owned(),
    };
    truncate_utf16(&text, 120)
}

fn truncate_utf16(text: &str, max_units: usize) -> String {
    if text.encode_utf16().count() <= max_units {
        return text.to_owned();
    }
    let budget = max_units.saturating_sub(1);
    let mut out = String::new();
    let mut units = 0;
    for ch in text.chars() {
        let len = ch.len_utf16();
        if units + len > budget {
            break;
        }
        out.push(ch);
        units += len;
    }
    out.push('…');
    out
}

fn escape_mnemonic(text: &str) -> String {
    text.replace('&', "&&")
}

fn build_menu(cfg: &Config, status: Status<'_>) -> Result<Menu> {
    let menu = Menu::new();
    if let Some(problem) = status.problem {
        let short = truncate_utf16(problem, 36);
        let action_id = if status.config_invalid {
            ID_CONFIG
        } else {
            ID_SETTINGS
        };
        menu.append(&MenuItem::with_id(
            action_id,
            format!("⚠ {}", escape_mnemonic(&short)),
            true,
            None,
        ))?;
        menu.append(&PredefinedMenuItem::separator())?;
    }
    menu.append(&CheckMenuItem::with_id(
        ID_TOGGLE,
        "Show crosshair",
        true,
        cfg.visible,
        None,
    ))?;

    let item = |selected: Selected, name: &str| {
        let id = match &selected {
            Selected::Preset { id } => format!("{ID_PRESET_PREFIX}{id}"),
            Selected::Custom { id } => format!("{ID_CUSTOM_PREFIX}{id}"),
        };
        CheckMenuItem::with_id(
            id,
            escape_mnemonic(name),
            true,
            selected == cfg.active,
            None,
        )
    };
    let crosshairs = Submenu::new("Crosshair", true);
    if !cfg.crosshairs.is_empty() {
        for crosshair in &cfg.crosshairs {
            crosshairs.append(&item(
                Selected::Custom { id: crosshair.id },
                &crosshair.name,
            ))?;
        }
        crosshairs.append(&PredefinedMenuItem::separator())?;
    }
    for preset in presets::all() {
        crosshairs.append(&item(
            Selected::Preset {
                id: preset.id.into(),
            },
            preset.name,
        ))?;
    }
    menu.append(&crosshairs)?;
    menu.append(&PredefinedMenuItem::separator())?;
    let settings_label = if cfg!(feature = "settings-ui") {
        "Settings…"
    } else {
        "Open config.toml"
    };
    menu.append(&MenuItem::with_id(ID_SETTINGS, settings_label, true, None))?;
    if !cfg!(feature = "settings-ui") || status.config_invalid {
        if cfg!(feature = "settings-ui") {
            menu.append(&MenuItem::with_id(
                ID_CONFIG,
                "Open config.toml",
                true,
                None,
            ))?;
        }
        menu.append(&MenuItem::with_id(ID_RELOAD, "Reload config", true, None))?;
    }
    if let Some(version) = status.update_available {
        menu.append(&MenuItem::with_id(
            ID_UPDATE,
            format!("New version available (v{})…", escape_mnemonic(version)),
            true,
            None,
        ))?;
    }
    menu.append(&MenuItem::with_id(ID_QUIT, "Quit", true, None))?;
    Ok(menu)
}

pub fn app_icon() -> Icon {
    // SAFETY: Stateless system-metric query.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64) as u32;
    let svg: &[u8] = if size <= 16 {
        include_bytes!("../assets/brand/icon-16.svg")
    } else {
        include_bytes!("../assets/brand/icon-small.svg")
    };
    let rgba = render_svg(svg, size).expect("bundled brand SVG renders");
    Icon::from_rgba(rgba, size, size).expect("valid RGBA icon")
}

fn render_svg(svg: &[u8], size: u32) -> Option<Vec<u8>> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut rgba = pixmap.take();
    for px in rgba.as_chunks_mut::<4>().0 {
        crate::render::unpremultiply_pixel(px);
    }
    Some(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_icons_render_at_every_tray_size() {
        for (svg, size) in [
            (&include_bytes!("../assets/brand/icon-16.svg")[..], 16),
            (&include_bytes!("../assets/brand/icon-small.svg")[..], 20),
            (&include_bytes!("../assets/brand/icon-small.svg")[..], 32),
        ] {
            let rgba = render_svg(svg, size).expect("renders");
            assert_eq!(rgba.len(), (size * size * 4) as usize);
            let at = |x: u32, y: u32| &rgba[((y * size + x) * 4) as usize..][..4];
            assert_eq!(at(size / 2, size / 2 + 1)[3], 255);
            let arm = (size / 2 - 1..=size / 2)
                .map(|x| at(x, size / 8 + 1)[0])
                .max()
                .unwrap();
            assert!(arm > 128, "top arm visible at {size}px (brightest {arm})");
            let (mut wx, mut wy, mut total) = (0.0f64, 0.0f64, 0.0f64);
            for y in 0..size {
                for x in 0..size {
                    let p = at(x, y);
                    if p[3] == 255 && p[0] > 40 {
                        let w = f64::from(p[0]);
                        wx += f64::from(x) * w;
                        wy += f64::from(y) * w;
                        total += w;
                    }
                }
            }
            let expected = f64::from(size - 1) / 2.0;
            assert!(
                (wx / total - expected).abs() < 0.05 && (wy / total - expected).abs() < 0.05,
                "icon mark off-center at {size}px: ({:.3}, {:.3}) vs ({expected:.3}, {expected:.3})",
                wx / total,
                wy / total,
            );
        }
    }

    #[test]
    fn tooltip_respects_utf16_limit_and_mnemonics_escape() {
        let wide = "🎮".repeat(100);
        let tip = tooltip(Status {
            problem: None,
            activity: Some(&wide),
            config_invalid: false,
            update_available: None,
        });
        assert!(tip.encode_utf16().count() <= 120);
        assert!(tip.ends_with('…'));
        assert_eq!(escape_mnemonic("Black & White"), "Black && White");
    }
}
