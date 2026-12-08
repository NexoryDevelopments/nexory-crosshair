// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::design::Design;
use crate::presets;
use crate::win;

pub const MAX_OFFSET: i32 = 4000;

// TOML requires plain keys before tables and arrays of tables.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub visible: bool,
    pub hide_in_settings: bool,
    pub follow_active_monitor: bool,
    pub start_minimized: bool,
    pub check_for_updates: bool,
    pub active: Selected,
    pub hotkeys: Hotkeys,
    pub auto_show: AutoShow,
    pub ui: UiState,
    pub preset_placements: BTreeMap<String, Placement>,
    #[serde(alias = "presets")]
    pub crosshairs: Vec<Crosshair>,
    #[serde(skip_serializing)]
    active_preset: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Selected {
    Preset { id: String },
    Custom { id: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoShow {
    pub enabled: bool,
    pub discord_catalog: bool,
    pub rules: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiState {
    pub sidebar_my_crosshairs_open: bool,
    pub sidebar_presets_open: bool,
    pub section_geometry_open: bool,
    pub section_options_open: bool,
    pub section_transform_open: bool,
    pub section_fill_open: bool,
    pub section_outline_open: bool,
    pub section_placement_open: bool,
    pub section_shadow_open: bool,
    pub preview_zoom: u32,
    pub preview_backdrop: String,
    pub link_line_lengths: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub enabled: bool,
    pub toggle: String,
    pub next_preset: String,
    pub prev_preset: String,
    pub nudge_up: String,
    pub nudge_down: String,
    pub nudge_left: String,
    pub nudge_right: String,
    pub reset_offset: String,
    pub open_settings: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Crosshair {
    pub id: u32,
    pub name: String,
    #[serde(flatten)]
    pub placement: Placement,
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub scale: f32,
    pub opacity: f32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub smooth: bool,
    pub shadow: Shadow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    CsCode {
        code: String,
        #[serde(default)]
        render_height: u32,
    },
    Image {
        path: PathBuf,
    },
    Design(Design),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shadow {
    pub enabled: bool,
    pub offset_x: i32,
    pub offset_y: i32,
    pub blur: u32,
    pub opacity: f32,
    pub color: [u8; 3],
}

impl Default for Config {
    fn default() -> Self {
        Self {
            visible: true,
            hide_in_settings: true,
            follow_active_monitor: true,
            start_minimized: true,
            check_for_updates: false,
            active: Selected::Preset {
                id: presets::all()[0].id.into(),
            },
            hotkeys: Hotkeys::default(),
            auto_show: AutoShow::default(),
            ui: UiState::default(),
            preset_placements: BTreeMap::new(),
            crosshairs: Vec::new(),
            active_preset: None,
        }
    }
}

impl Default for AutoShow {
    fn default() -> Self {
        Self {
            enabled: false,
            discord_catalog: true,
            rules: BTreeMap::new(),
        }
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            sidebar_my_crosshairs_open: true,
            sidebar_presets_open: true,
            section_geometry_open: true,
            section_options_open: true,
            section_transform_open: true,
            section_fill_open: true,
            section_outline_open: true,
            section_placement_open: true,
            section_shadow_open: true,
            preview_zoom: 2,
            preview_backdrop: "dark".into(),
            link_line_lengths: true,
        }
    }
}

impl UiState {
    fn sanitize(&mut self) {
        if !matches!(self.preview_zoom, 1 | 2 | 4 | 8) {
            self.preview_zoom = 2;
        }
        if !matches!(
            self.preview_backdrop.as_str(),
            "dark" | "mid" | "light" | "grid"
        ) {
            self.preview_backdrop = "dark".into();
        }
    }
}

impl Default for Crosshair {
    fn default() -> Self {
        Self {
            id: 0,
            name: "New crosshair".into(),
            placement: Placement::default(),
            source: Source::Design(Design::default()),
        }
    }
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            scale: 1.0,
            opacity: 1.0,
            offset_x: 0,
            offset_y: 0,
            smooth: true,
            shadow: Shadow::default(),
        }
    }
}

impl Placement {
    fn sanitize(&mut self) {
        let finite_or = |v: f32, fallback: f32| if v.is_finite() { v } else { fallback };
        self.scale = finite_or(self.scale, 1.0).clamp(0.05, 16.0);
        self.opacity = finite_or(self.opacity, 1.0).clamp(0.0, 1.0);
        self.offset_x = self.offset_x.clamp(-MAX_OFFSET, MAX_OFFSET);
        self.offset_y = self.offset_y.clamp(-MAX_OFFSET, MAX_OFFSET);
        self.shadow.blur = self.shadow.blur.min(16);
        self.shadow.offset_x = self.shadow.offset_x.clamp(-16, 16);
        self.shadow.offset_y = self.shadow.offset_y.clamp(-16, 16);
        self.shadow.opacity = finite_or(self.shadow.opacity, 0.6).clamp(0.0, 1.0);
    }
}

impl Default for Shadow {
    fn default() -> Self {
        Self {
            enabled: false,
            offset_x: 1,
            offset_y: 1,
            blur: 1,
            opacity: 0.6,
            color: [0, 0, 0],
        }
    }
}

impl Config {
    pub fn same_settings(&self, other: &Self) -> bool {
        let Self {
            visible,
            hide_in_settings,
            follow_active_monitor,
            start_minimized,
            check_for_updates,
            active,
            hotkeys,
            auto_show,
            ui: _,
            preset_placements,
            crosshairs,
            active_preset: _,
        } = self;
        *visible == other.visible
            && *hide_in_settings == other.hide_in_settings
            && *follow_active_monitor == other.follow_active_monitor
            && *start_minimized == other.start_minimized
            && *check_for_updates == other.check_for_updates
            && *active == other.active
            && *hotkeys == other.hotkeys
            && *auto_show == other.auto_show
            && *preset_placements == other.preset_placements
            && *crosshairs == other.crosshairs
    }

    pub fn active(&self) -> Option<Crosshair> {
        self.resolve(&self.active)
    }

    pub fn resolve(&self, selected: &Selected) -> Option<Crosshair> {
        match selected {
            Selected::Custom { id } => self.custom(*id).cloned(),
            Selected::Preset { id } => presets::get(id).map(|preset| Crosshair {
                id: 0,
                name: preset.name.into(),
                placement: self.preset_placements.get(id).cloned().unwrap_or_default(),
                source: preset.source.clone(),
            }),
        }
    }

    pub fn active_placement(&self) -> Placement {
        match &self.active {
            Selected::Custom { id } => self.custom(*id).map(|c| c.placement.clone()),
            Selected::Preset { id } => self.preset_placements.get(id).cloned(),
        }
        .unwrap_or_default()
    }

    pub fn custom(&self, id: u32) -> Option<&Crosshair> {
        self.crosshairs.iter().find(|c| c.id == id)
    }

    pub fn custom_mut(&mut self, id: u32) -> Option<&mut Crosshair> {
        self.crosshairs.iter_mut().find(|c| c.id == id)
    }

    pub fn placement_mut(&mut self, selected: &Selected) -> Option<&mut Placement> {
        match selected {
            Selected::Custom { id } => self.custom_mut(*id).map(|c| &mut c.placement),
            Selected::Preset { id } => presets::get(id)
                .is_some()
                .then(|| self.preset_placements.entry(id.clone()).or_default()),
        }
    }

    pub fn next_custom_id(&self) -> u32 {
        self.crosshairs.iter().map(|c| c.id).max().unwrap_or(0) + 1
    }

    #[cfg(any(feature = "settings-ui", test))]
    pub fn add_custom(&mut self, name: String, placement: Placement, source: Source) -> Selected {
        let id = self.next_custom_id();
        self.crosshairs.push(Crosshair {
            id,
            name,
            placement,
            source,
        });
        Selected::Custom { id }
    }

    pub fn cycle(&self, step: isize) -> Option<Selected> {
        let order: Vec<Selected> = if self.crosshairs.is_empty() {
            presets::all()
                .iter()
                .map(|p| Selected::Preset { id: p.id.into() })
                .collect()
        } else {
            self.crosshairs
                .iter()
                .map(|c| Selected::Custom { id: c.id })
                .collect()
        };
        let current = order.iter().position(|s| *s == self.active).unwrap_or(0);
        let next = (current as isize + step).rem_euclid(order.len() as isize) as usize;
        order.get(next).cloned()
    }

    pub fn sanitize(&mut self) {
        self.migrate_from_preset_list();
        let mut seen = std::collections::BTreeSet::new();
        let mut next = self.next_custom_id();
        for c in &mut self.crosshairs {
            if c.id == 0 || !seen.insert(c.id) {
                c.id = next;
                seen.insert(next);
                next += 1;
            }
            c.placement.sanitize();
            if let Source::Design(design) = &mut c.source {
                design.sanitize();
            }
        }
        for placement in self.preset_placements.values_mut() {
            placement.sanitize();
        }
        self.preset_placements
            .retain(|id, _| presets::get(id).is_some());
        if self.resolve(&self.active).is_none() {
            self.active = match self.crosshairs.first() {
                Some(c) => Selected::Custom { id: c.id },
                None => Self::default().active,
            };
        }
        let rules = std::mem::take(&mut self.auto_show.rules);
        self.auto_show.rules = rules
            .into_iter()
            .map(|(exe, game)| (exe.trim().to_lowercase(), game))
            .filter(|(exe, _)| !exe.is_empty())
            .collect();
        self.ui.sanitize();
    }

    fn migrate_from_preset_list(&mut self) {
        let Some(legacy_active) = self.active_preset.take() else {
            return;
        };
        let mut selected = None;
        let mut kept = Vec::new();
        for (ix, crosshair) in std::mem::take(&mut self.crosshairs).into_iter().enumerate() {
            if let Some(id) = presets::replacing_legacy_default(&crosshair.name, &crosshair.source)
            {
                if crosshair.placement != Placement::default() {
                    self.preset_placements
                        .entry(id.into())
                        .or_insert(crosshair.placement);
                }
                if ix == legacy_active {
                    selected = Some(Selected::Preset { id: id.into() });
                }
            } else {
                let id = kept.len() as u32 + 1;
                if ix == legacy_active {
                    selected = Some(Selected::Custom { id });
                }
                kept.push(Crosshair { id, ..crosshair });
            }
        }
        self.crosshairs = kept;
        if let Some(selected) = selected {
            self.active = selected;
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut cfg: Self =
                    toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
                cfg.sanitize();
                Ok(cfg)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let cfg = Self::default();
                cfg.save(path)?;
                Ok(cfg)
            }
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = toml::to_string_pretty(self).context("serialising config")?;
        win::atomic_write(path, text)
    }
}

pub fn config_path() -> PathBuf {
    if let Some(portable) = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("config.toml")))
        && portable.is_file()
    {
        return portable;
    }
    let base = std::env::var_os("APPDATA").map_or_else(|| PathBuf::from("."), PathBuf::from);
    base.join("NexoryCrosshair").join("config.toml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_round_trips_through_toml() {
        let mut cfg = Config::default();
        cfg.add_custom(
            "Mine".into(),
            Placement::default(),
            Source::Design(Design::default()),
        );
        cfg.preset_placements.insert(
            "dot".into(),
            Placement {
                offset_x: 2,
                ..Placement::default()
            },
        );
        let text = toml::to_string_pretty(&cfg).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), cfg);
    }

    #[test]
    fn image_source_and_partial_files_parse() {
        let mut cfg: Config = toml::from_str(
            r#"
            [[crosshairs]]
            name = "gif"
            source = { kind = "image", path = 'C:\x\cross.gif' }
            "#,
        )
        .unwrap();
        cfg.sanitize();
        assert_eq!(
            cfg.crosshairs[0].source,
            Source::Image {
                path: r"C:\x\cross.gif".into()
            }
        );
        assert_eq!(cfg.crosshairs[0].id, 1, "a missing id is assigned");
        assert_eq!(cfg.crosshairs[0].placement.opacity, 1.0);
        assert_eq!(cfg.hotkeys, Hotkeys::default());
    }

    #[test]
    fn old_preset_lists_migrate_to_presets_and_custom_crosshairs() {
        let mut cfg: Config = toml::from_str(
            r#"
            active_preset = 3
            [[presets]]
            name = "CS2 classic static (green)"
            offset_x = 4
            source = { kind = "cs_code", code = "CSGO-hLbCn-69VT6-Bok83-9MOqW-SWzwQ" }
            [[presets]]
            name = "CS2 red dot cross"
            source = { kind = "cs_code", code = "CSvbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRe" }
            [[presets]]
            name = "CS:GO outlined green"
            source = { kind = "cs_code", code = "CSGO-WsnnD-eHaMw-QNDf9-oxuDh-ydOUD" }
            [[presets]]
            name = "DAYZ"
            source = { kind = "cs_code", code = "CStFO3mPvidjzeSbYQXXXtFv8Shx6pd4Oi6saXsfxtqpzA" }
            "#,
        )
        .unwrap();
        cfg.sanitize();
        assert_eq!(cfg.crosshairs.len(), 1);
        assert_eq!(cfg.crosshairs[0].name, "DAYZ");
        assert_eq!(
            cfg.active,
            Selected::Custom {
                id: cfg.crosshairs[0].id
            }
        );
        assert_eq!(cfg.preset_placements["classic-green"].offset_x, 4);
        let mut again: Config = toml::from_str(&toml::to_string_pretty(&cfg).unwrap()).unwrap();
        again.sanitize();
        assert_eq!(again, cfg);
    }

    #[test]
    fn full_hand_edited_config_parses_and_renders() {
        let example = r##"
            visible = true
            follow_active_monitor = true
            start_minimized = true

            [active]
            kind = "custom"
            id = 1

            [preset_placements.dot]
            offset_y = 2

            [[crosshairs]]
            id = 1
            name = "My design"
            shadow = { enabled = true, offset_x = 1, offset_y = 1, blur = 1, opacity = 0.6, color = [0, 0, 0] }

            [crosshairs.source]
            kind = "design"

            [[crosshairs.source.layers]]
            kind = "lines"
            length = 6
            vertical_length = 6
            thickness = 2
            gap = 3
            arms = { top = false }
            color = "#00FF00"
            outline = { width = 2, color = "#000000", alpha = 255 }

            [[crosshairs.source.layers]]
            kind = "dot"
            size = 2
            round = true
            color = "#FFFFFF"
        "##;
        let mut cfg: Config = toml::from_str(example).expect("config parses");
        cfg.sanitize();
        assert_eq!(cfg.active, Selected::Custom { id: 1 });
        let Source::Design(design) = &cfg.crosshairs[0].source else {
            panic!("the first crosshair is a design");
        };
        assert_eq!(design.layers.len(), 2);
        assert!(crate::render::load_content(&cfg.crosshairs[0], 1080).is_ok());
        assert_eq!(cfg.preset_placements["dot"].offset_y, 2);
    }

    #[test]
    fn cycling_prefers_own_crosshairs_and_wraps() {
        let mut cfg = Config::default();
        let preset_count = presets::all().len() as isize;
        assert_eq!(
            cfg.cycle(preset_count),
            Some(cfg.active.clone()),
            "with no own crosshairs, it cycles through the presets"
        );
        let a = cfg.add_custom(
            "A".into(),
            Placement::default(),
            Source::Design(Design::default()),
        );
        let b = cfg.add_custom(
            "B".into(),
            Placement::default(),
            Source::Design(Design::default()),
        );
        cfg.active = a.clone();
        assert_eq!(cfg.cycle(1), Some(b.clone()));
        assert_eq!(cfg.cycle(2), Some(a));
        assert_eq!(cfg.cycle(-1), Some(b));
    }

    #[test]
    fn ui_state_persists_and_sanitizes_invalid_values() {
        let mut cfg = Config::default();
        cfg.ui.sidebar_presets_open = false;
        cfg.ui.section_shadow_open = false;
        cfg.ui.preview_zoom = 8;
        cfg.ui.preview_backdrop = "grid".into();
        cfg.ui.link_line_lengths = false;
        let text = toml::to_string_pretty(&cfg).unwrap();
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.ui, cfg.ui);

        let mut bad = cfg;
        bad.ui.preview_zoom = 99;
        bad.ui.preview_backdrop = "neon".into();
        bad.sanitize();
        assert_eq!(bad.ui.preview_zoom, 2);
        assert_eq!(bad.ui.preview_backdrop, "dark");
    }

    #[test]
    fn same_settings_ignores_ui_state() {
        let base = Config::default();
        let mut ui_only = base.clone();
        ui_only.ui.sidebar_presets_open = !ui_only.ui.sidebar_presets_open;
        ui_only.ui.preview_zoom = 4;
        assert!(base.same_settings(&ui_only));

        let mut real_change = base.clone();
        real_change.visible = !real_change.visible;
        assert!(!base.same_settings(&real_change));
    }
}
