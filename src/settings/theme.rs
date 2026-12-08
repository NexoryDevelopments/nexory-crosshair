// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeConfig, ThemeMode};
use gpui_kit::{App, Global, Hsla, rgb};

pub const GRAPHITE_50: u32 = 0xF7_F6_F3;
pub const GRAPHITE_100: u32 = 0xEC_EB_E8;
pub const GRAPHITE_200: u32 = 0xDB_D9_D5;
pub const GRAPHITE_300: u32 = 0xBF_BD_B9;
pub const GRAPHITE_400: u32 = 0x9C_9A_96;
pub const GRAPHITE_600: u32 = 0x5A_59_56;
pub const GRAPHITE_700: u32 = 0x3D_3D_39;
pub const GRAPHITE_800: u32 = 0x2B_2B_28;
pub const GRAPHITE_850: u32 = 0x1D_1D_1B;
pub const GRAPHITE_BORDER: u32 = 0x26_26_24;
pub const GRAPHITE_900: u32 = 0x14_14_13;
pub const GRAPHITE_950: u32 = 0x0B_0B_0A;

pub const CRIMSON: u32 = 0xC9_4A_52;
pub const CRIMSON_HOVER: u32 = 0xE0_6C_75;
pub const AMBER: u32 = 0xD8_A1_5D;
pub const EMERALD: u32 = 0x74_B5_7E;
pub const SLATE: u32 = 0x8D_A2_B8;

pub const GRAPHITE_MID: u32 = 0x3A_3D_40;
pub const GRAPHITE_GRID_BG: u32 = 0x11_11_10;
pub const GRAPHITE_GRID_LINE: u32 = 0x1E_1E_1C;
pub const GRAPHITE_GRID_AXIS: u32 = 0x2F_2F_2B;

#[derive(Clone, Copy)]
pub struct PreviewTokens {
    pub dark: Hsla,
    pub mid: Hsla,
    pub light: Hsla,
    pub grid_bg: Hsla,
    pub grid_line: Hsla,
    pub grid_axis: Hsla,
}

impl Global for PreviewTokens {}

pub fn graphite_config() -> ThemeConfig {
    let hex = |value: u32| Some(format!("#{value:06X}").into());
    let mut config = ThemeConfig::default();
    config.name = "Graphite".into();
    config.mode = ThemeMode::Dark;
    config.radius = Some(6);
    config.radius_lg = Some(8);
    config.shadow = Some(false);
    let colors = &mut config.colors;
    colors.background = hex(GRAPHITE_900);
    colors.foreground = hex(GRAPHITE_50);
    colors.border = hex(GRAPHITE_BORDER);
    colors.input = hex(GRAPHITE_800);
    colors.ring = hex(GRAPHITE_600);
    colors.caret = hex(GRAPHITE_50);
    colors.selection = hex(GRAPHITE_600);
    colors.muted = hex(GRAPHITE_850);
    colors.muted_foreground = hex(GRAPHITE_400);
    colors.accent = hex(GRAPHITE_850);
    colors.accent_foreground = hex(GRAPHITE_50);
    colors.primary = hex(GRAPHITE_50);
    colors.primary_hover = hex(GRAPHITE_100);
    colors.primary_active = hex(GRAPHITE_200);
    colors.primary_foreground = hex(GRAPHITE_900);
    colors.secondary = hex(GRAPHITE_850);
    colors.secondary_hover = hex(GRAPHITE_800);
    colors.secondary_active = hex(GRAPHITE_700);
    colors.secondary_foreground = hex(GRAPHITE_50);
    colors.popover = hex(GRAPHITE_850);
    colors.popover_foreground = hex(GRAPHITE_50);
    colors.sidebar = hex(GRAPHITE_900);
    colors.sidebar_foreground = hex(GRAPHITE_300);
    colors.sidebar_border = hex(GRAPHITE_BORDER);
    colors.sidebar_accent = hex(GRAPHITE_850);
    colors.sidebar_accent_foreground = hex(GRAPHITE_50);
    colors.sidebar_primary = hex(GRAPHITE_50);
    colors.sidebar_primary_foreground = hex(GRAPHITE_900);
    colors.title_bar = hex(GRAPHITE_900);
    colors.title_bar_border = hex(GRAPHITE_BORDER);
    colors.status_bar = hex(GRAPHITE_900);
    colors.status_bar_border = hex(GRAPHITE_BORDER);
    colors.list = hex(GRAPHITE_900);
    colors.list_hover = hex(GRAPHITE_850);
    colors.list_active = hex(GRAPHITE_800);
    colors.list_active_border = hex(GRAPHITE_600);
    colors.list_head = hex(GRAPHITE_900);
    colors.table = hex(GRAPHITE_900);
    colors.table_head = hex(GRAPHITE_900);
    colors.table_hover = hex(GRAPHITE_850);
    colors.table_row_border = hex(GRAPHITE_BORDER);
    colors.tab_bar = hex(GRAPHITE_900);
    colors.tab = hex(GRAPHITE_900);
    colors.tab_active = hex(GRAPHITE_850);
    colors.tab_foreground = hex(GRAPHITE_400);
    colors.tab_active_foreground = hex(GRAPHITE_50);
    colors.group_box = hex(GRAPHITE_900);
    colors.skeleton = hex(GRAPHITE_850);
    colors.switch = hex(GRAPHITE_700);
    colors.slider_bar = hex(GRAPHITE_50);
    colors.progress_bar = hex(GRAPHITE_50);
    colors.scrollbar_thumb = hex(GRAPHITE_800);
    colors.scrollbar_thumb_hover = hex(GRAPHITE_700);
    colors.link = hex(GRAPHITE_200);
    colors.link_hover = hex(GRAPHITE_50);
    colors.window_border = hex(GRAPHITE_BORDER);
    colors.danger = hex(CRIMSON);
    colors.danger_hover = hex(CRIMSON_HOVER);
    colors.danger_foreground = hex(GRAPHITE_50);
    colors.warning = hex(AMBER);
    colors.warning_foreground = hex(GRAPHITE_900);
    colors.success = hex(EMERALD);
    colors.success_foreground = hex(GRAPHITE_900);
    colors.info = hex(SLATE);
    colors.info_foreground = hex(GRAPHITE_900);
    config
}

pub fn apply_graphite_theme(cx: &mut App) {
    let config = Rc::new(graphite_config());
    Theme::update(cx, |theme| {
        theme.apply_config(&config);
        theme.light_theme = config.clone();
    });
    cx.set_global(PreviewTokens {
        dark: rgb(GRAPHITE_950).into(),
        mid: rgb(GRAPHITE_MID).into(),
        light: rgb(GRAPHITE_200).into(),
        grid_bg: rgb(GRAPHITE_GRID_BG).into(),
        grid_line: rgb(GRAPHITE_GRID_LINE).into(),
        grid_axis: rgb(GRAPHITE_GRID_AXIS).into(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphite_theme_tokens() {
        let config = graphite_config();
        assert!(config.mode.is_dark());
        assert_eq!(config.colors.background.as_deref(), Some("#141413"));
        assert_eq!(config.colors.foreground.as_deref(), Some("#F7F6F3"));
        assert_eq!(config.colors.muted.as_deref(), Some("#1D1D1B"));
        assert_eq!(config.colors.border.as_deref(), Some("#262624"));
        assert_eq!(config.colors.danger.as_deref(), Some("#C94A52"));
    }
}
