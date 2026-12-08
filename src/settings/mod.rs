// SPDX-License-Identifier: GPL-3.0-or-later

mod designer;
mod editor;
mod import;
mod layout;
mod pages;
mod preview;
mod sidebar;
mod theme;
mod view;

use std::borrow::Cow;

use anyhow::Result;
use gpui_kit::component::TitleBar;
use gpui_kit::{
    AppContext as _, AssetSource, Bounds, SharedString, WindowBounds, WindowOptions, px, size,
};

use crate::win;

const SETTINGS_MUTEX: &str = "Local\\NexoryCrosshair.Settings";
pub const WINDOW_TITLE: &str = "Nexory Crosshair Settings";

gpui_kit::assets::icon_assets!(
    SettingsIcons,
    [
        ChevronUp, Circle, Crosshair, Diamond, Dot, Grid2x2, Image, Keyboard, Link2, RotateCw,
        Scan, Trash, Unlink2,
    ]
);

struct Assets;

pub const BRAND_GLYPH: &str = "brand/glyph-16.svg";

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == BRAND_GLYPH {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../assets/brand/glyph-16.svg"
            ))));
        }
        match SettingsIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths: Vec<SharedString> = [BRAND_GLYPH]
            .into_iter()
            .filter(|p| p.starts_with(path))
            .map(Into::into)
            .collect();
        paths.extend(SettingsIcons.list(path)?);
        paths.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(paths)
    }
}

pub fn run() {
    if !win::single_instance(SETTINGS_MUTEX) {
        win::focus_window_by_title(WINDOW_TITLE);
        return;
    }
    gpui_kit::application().with_assets(Assets).run(|cx| {
        gpui_kit::init(cx);
        theme::apply_graphite_theme(cx);
        let (max_w, max_h) = cx
            .primary_display()
            .map(|d| d.visible_bounds().size)
            .map_or((px(1200.), px(800.)), |s| {
                (
                    (s.width - px(48.)).max(px(640.)),
                    (s.height - px(48.)).max(px(480.)),
                )
            });
        let initial = size(px(1160.).min(max_w), px(760.).min(max_h));
        let min_size = size(px(880.).min(initial.width), px(500.).min(initial.height));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, initial, cx))),
            window_min_size: Some(min_size),
            ..TitleBar::window_options()
        };
        let opened = gpui_kit::open_window(options, cx, |window, cx| {
            window.set_window_title(WINDOW_TITLE);
            cx.new(|cx| view::SettingsView::new(window, cx))
        });
        if let Err(e) = opened {
            win::message_box(
                WINDOW_TITLE,
                &format!("Couldn't open the settings window: {e:#}"),
            );
            cx.quit();
        }
    });
}
