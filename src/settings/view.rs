// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::{ActiveTheme as _, Icon, TitleBar, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, PathPromptOptions, Point, Render, Rgba, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, div,
};

use crate::config::{self, Config, Crosshair, MAX_OFFSET, Placement, Selected, Source, UiState};
use crate::design::{Design, Rgb};
use crate::hotkeys;
use crate::overlay::{WM_APP_RELOAD, WM_APP_UPDATE};
use crate::updates;
use crate::win;

use super::designer::DesignControls;
use super::preview::{Backdrop, PreviewImage};

const APPLY_DELAY: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Crosshair,
    General,
    Shortcuts,
}

#[derive(Clone)]
pub(super) enum Status {
    Idle,
    Applied,
    SavedWithoutOverlay,
    Held(SharedString),
    Failed(SharedString),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Number {
    RenderHeight,
    OffsetX,
    OffsetY,
    ShadowX,
    ShadowY,
    ShadowBlur,
}

impl Number {
    const ALL: [Self; 6] = [
        Self::RenderHeight,
        Self::OffsetX,
        Self::OffsetY,
        Self::ShadowX,
        Self::ShadowY,
        Self::ShadowBlur,
    ];

    fn get(self, c: &Crosshair) -> i64 {
        let p = &c.placement;
        match self {
            Self::RenderHeight => match c.source {
                Source::CsCode { render_height, .. } => i64::from(render_height),
                _ => 0,
            },
            Self::OffsetX => i64::from(p.offset_x),
            Self::OffsetY => i64::from(p.offset_y),
            Self::ShadowX => i64::from(p.shadow.offset_x),
            Self::ShadowY => i64::from(p.shadow.offset_y),
            Self::ShadowBlur => i64::from(p.shadow.blur),
        }
    }

    fn range(self) -> (i64, i64) {
        match self {
            Self::RenderHeight => (0, 8640),
            Self::OffsetX | Self::OffsetY => (-i64::from(MAX_OFFSET), i64::from(MAX_OFFSET)),
            Self::ShadowX | Self::ShadowY => (-16, 16),
            Self::ShadowBlur => (0, 16),
        }
    }
}

pub(super) struct Fields {
    pub name: Entity<InputState>,
    pub code: Entity<InputState>,
    pub image_path: Entity<InputState>,
    pub numbers: Vec<(Number, Entity<InputState>)>,
    pub scale: Entity<SliderState>,
    pub opacity: Entity<SliderState>,
    pub shadow_opacity: Entity<SliderState>,
    pub shadow_color: Entity<ColorPickerState>,
}

impl Fields {
    pub fn number(&self, number: Number) -> &Entity<InputState> {
        &self
            .numbers
            .iter()
            .find(|(n, _)| *n == number)
            .expect("every Number has a field")
            .1
    }
}

pub struct SettingsView {
    pub(super) path: PathBuf,
    pub(super) original: Config,
    pub(super) saved: Config,
    pub(super) draft: Config,
    disk_mtime: Option<SystemTime>,
    pub(super) load_error: Option<SharedString>,
    pub(super) start_with_windows: bool,
    pub(super) startup_error: Option<SharedString>,
    pub(super) update: Option<updates::Status>,
    update_task: Option<Task<()>>,
    pub(super) page: Page,
    pub(super) fields: Fields,
    pub(super) design: DesignControls,
    pub(super) hotkey_inputs: Vec<Entity<InputState>>,
    pub(super) import_input: Entity<InputState>,
    pub(super) import_error: Option<SharedString>,
    pub(super) preview: Result<PreviewImage, SharedString>,
    preview_key: String,
    pub(super) preview_height: u32,
    pub(super) show_convars: bool,
    pub(super) status: Status,
    pub(super) syncing: bool,
    pub(super) apply_task: Option<Task<()>>,
    ui_save_task: Option<Task<()>>,
    pub(super) scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path = config::config_path();
        let (draft, load_error) = match Config::load(&path) {
            Ok(cfg) => (cfg, None),
            Err(e) => (
                Config::default(),
                Some(SharedString::from(format!("{e:#}"))),
            ),
        };

        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let slider = |min: f32, max: f32, step: f32, cx: &mut Context<Self>| {
            cx.new(|_| {
                SliderState::new()
                    .min(min)
                    .max(max)
                    .step(step)
                    .default_value(min)
            })
        };
        let fields = Fields {
            name: input("Crosshair name", window, cx),
            code: input("CSGO-xxxxx-xxxxx-xxxxx-xxxxx-xxxxx or CS…", window, cx),
            image_path: input("C:\\Crosshairs\\cross.png", window, cx),
            numbers: Number::ALL
                .into_iter()
                .map(|n| (n, input("0", window, cx)))
                .collect(),
            scale: slider(0.1, 4.0, 0.05, cx),
            opacity: slider(0.0, 100.0, 1.0, cx),
            shadow_opacity: slider(0.0, 100.0, 1.0, cx),
            shadow_color: cx.new(|cx| ColorPickerState::new(window, cx)),
        };
        let design = DesignControls::new(window, cx);
        let hotkey_inputs: Vec<_> = (0..hotkeys::bindings(&draft.hotkeys).len())
            .map(|_| input("Not set", window, cx))
            .collect();
        let import_input = input("NEXORY-…, CS… or CSGO-…", window, cx);

        let mut subscriptions = subscribe_fields(&fields, &hotkey_inputs, window, cx);
        subscriptions.extend(design.subscribe(window, cx));
        subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.sync_preview_height(cx);
                let startup = win::startup_enabled();
                if startup != this.start_with_windows {
                    this.start_with_windows = startup;
                    cx.notify();
                }
                this.reload_if_changed_on_disk(window, cx);
            }
        }));
        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            let _ = weak.update(cx, |this, cx| {
                if this.apply_task.is_some() {
                    this.apply(cx);
                }
                if this.ui_save_task.is_some() {
                    this.save_ui();
                }
            });
            true
        });

        let mut view = Self {
            disk_mtime: mtime(&path),
            path,
            original: draft.clone(),
            saved: draft.clone(),
            draft,
            load_error,
            start_with_windows: win::startup_enabled(),
            startup_error: None,
            update: None,
            update_task: None,
            page: Page::Crosshair,
            fields,
            design,
            hotkey_inputs,
            import_input,
            import_error: None,
            preview: Err(SharedString::default()),
            preview_key: String::new(),
            preview_height: active_monitor_height(),
            show_convars: false,
            status: Status::Idle,
            syncing: false,
            apply_task: None,
            ui_save_task: None,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        view.sync_fields(window, cx);
        view.refresh_preview();
        view.sync_update_check(cx);
        view
    }

    pub(super) fn current(&self) -> Option<Crosshair> {
        self.draft.active()
    }

    pub(super) fn current_design(&self) -> Option<&Design> {
        let Selected::Custom { id } = self.draft.active else {
            return None;
        };
        match &self.draft.custom(id)?.source {
            Source::Design(design) => Some(design),
            _ => None,
        }
    }

    pub(super) fn is_preset(&self) -> bool {
        matches!(self.draft.active, Selected::Preset { .. })
    }

    pub(super) fn edit(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Config)) {
        change(&mut self.draft);
        self.refresh_preview();
        self.schedule_apply(cx);
        cx.notify();
    }

    pub(super) fn edit_ui(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut UiState)) {
        change(&mut self.draft.ui);
        self.schedule_ui_save(cx);
        cx.notify();
    }

    pub(super) fn edit_custom(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Crosshair),
    ) {
        let Selected::Custom { id } = self.draft.active else {
            return;
        };
        self.edit(cx, |cfg| {
            if let Some(c) = cfg.custom_mut(id) {
                change(c);
            }
        });
    }

    pub(super) fn edit_placement(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Placement),
    ) {
        let active = self.draft.active.clone();
        self.edit(cx, |cfg| {
            if let Some(p) = cfg.placement_mut(&active) {
                change(p);
            }
        });
    }

    pub(super) fn edit_design(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Design)) {
        self.edit_custom(cx, |c| {
            if let Source::Design(design) = &mut c.source {
                change(design);
            }
        });
    }

    fn set_number(&mut self, number: Number, v: i64, cx: &mut Context<Self>) {
        match number {
            Number::RenderHeight => self.edit_custom(cx, |c| {
                if let Source::CsCode { render_height, .. } = &mut c.source {
                    *render_height = v as u32;
                }
            }),
            Number::OffsetX => self.edit_placement(cx, |p| p.offset_x = v as i32),
            Number::OffsetY => self.edit_placement(cx, |p| p.offset_y = v as i32),
            Number::ShadowX => self.edit_placement(cx, |p| p.shadow.offset_x = v as i32),
            Number::ShadowY => self.edit_placement(cx, |p| p.shadow.offset_y = v as i32),
            Number::ShadowBlur => self.edit_placement(cx, |p| p.shadow.blur = v as u32),
        }
    }

    pub(super) fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.syncing = true;
        let crosshair = self.current().unwrap_or_default();
        let (code, image_path) = match &crosshair.source {
            Source::CsCode { code, .. } => (code.clone(), String::new()),
            Source::Image { path } => (String::new(), path.display().to_string()),
            Source::Design(_) => (String::new(), String::new()),
        };
        set_text(&self.fields.name, crosshair.name.clone(), window, cx);
        set_text(&self.fields.code, code, window, cx);
        set_text(&self.fields.image_path, image_path, window, cx);
        for (number, state) in &self.fields.numbers {
            set_text(state, number.get(&crosshair).to_string(), window, cx);
        }
        let hotkey_texts: Vec<String> = hotkeys::bindings(&self.draft.hotkeys)
            .iter()
            .map(|(_, text, _)| text.to_string())
            .collect();
        for (state, text) in self.hotkey_inputs.iter().zip(hotkey_texts) {
            set_text(state, text, window, cx);
        }
        let p = &crosshair.placement;
        self.fields
            .scale
            .update(cx, |s, cx| s.set_value(p.scale, window, cx));
        self.fields
            .opacity
            .update(cx, |s, cx| s.set_value(p.opacity * 100.0, window, cx));
        self.fields.shadow_opacity.update(cx, |s, cx| {
            s.set_value(p.shadow.opacity * 100.0, window, cx);
        });
        let color = to_hsla(Rgb(p.shadow.color));
        self.fields
            .shadow_color
            .update(cx, |s, cx| s.set_value(color, window, cx));
        let layer = self
            .current_design()
            .and_then(|d| d.layers.get(self.design.selected))
            .cloned();
        self.design.sync(layer.as_ref(), window, cx);
        self.syncing = false;
    }

    fn sync_preview_height(&mut self, cx: &mut Context<Self>) {
        let height = active_monitor_height();
        if height != self.preview_height {
            self.preview_height = height;
            self.refresh_preview();
            cx.notify();
        }
    }

    pub(super) fn refresh_preview(&mut self) {
        let Some(crosshair) = self.current() else {
            self.preview = Err("No crosshair selected".into());
            return;
        };
        let zoom = self.draft.ui.preview_zoom;
        let key = format!(
            "{}|{}",
            crate::render::content_key(&crosshair, self.preview_height),
            zoom
        );
        if key != self.preview_key {
            self.preview = PreviewImage::render(&crosshair, self.preview_height, zoom)
                .map_err(SharedString::from);
            self.preview_key = key;
        }
    }

    pub(super) fn held_reason(&self) -> Option<SharedString> {
        if self.load_error.is_some() {
            return Some("config.toml couldn't be read, so changes aren't saved".into());
        }
        let crosshair = self.current()?;
        match &crosshair.source {
            Source::CsCode { code, .. } => crate::cs_code::decode(code)
                .err()
                .map(|e| format!("Share code: {e}").into()),
            Source::Image { path } if path.as_os_str().is_empty() => {
                Some("Choose an image file".into())
            }
            Source::Image { path } if !path.is_file() => {
                Some(format!("{} doesn't exist", path.display()).into())
            }
            Source::Image { .. } | Source::Design(_) => self.preview.as_ref().err().cloned(),
        }
    }

    pub(super) fn schedule_apply(&mut self, cx: &mut Context<Self>) {
        if self.draft.same_settings(&self.saved) {
            self.apply_task = None;
            if matches!(self.status, Status::Held(_)) {
                self.status = Status::Idle;
            }
            return;
        }
        self.apply_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(APPLY_DELAY).await;
            let _ = this.update(cx, Self::apply);
        }));
    }

    fn schedule_ui_save(&mut self, cx: &mut Context<Self>) {
        if self.draft.ui == self.saved.ui {
            self.ui_save_task = None;
            return;
        }
        self.ui_save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(APPLY_DELAY).await;
            let _ = this.update(cx, |this, _| this.save_ui());
        }));
    }

    fn save_ui(&mut self) {
        self.ui_save_task = None;
        if self.load_error.is_some() || self.draft.ui == self.saved.ui {
            return;
        }
        if self.apply_task.is_some() {
            return;
        }
        let mut on_disk = self.saved.clone();
        on_disk.ui = self.draft.ui.clone();
        on_disk.sanitize();
        if on_disk.save(&self.path).is_ok() {
            self.saved.ui = self.draft.ui.clone();
            self.disk_mtime = mtime(&self.path);
            win::post_to_overlay(WM_APP_RELOAD);
        }
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        self.apply_task = None;
        if let Some(reason) = self.held_reason() {
            self.save_ui();
            self.status = Status::Held(reason);
            cx.notify();
            return;
        }
        self.write(cx);
    }

    fn write(&mut self, cx: &mut Context<Self>) {
        self.ui_save_task = None;
        let mut on_disk = self.draft.clone();
        on_disk.sanitize();
        match on_disk.save(&self.path) {
            Ok(()) => {
                self.saved = self.draft.clone();
                self.disk_mtime = mtime(&self.path);
                self.load_error = None;
                self.status = if win::post_to_overlay(WM_APP_RELOAD) {
                    Status::Applied
                } else {
                    Status::SavedWithoutOverlay
                };
            }
            Err(e) => self.status = Status::Failed(format!("Couldn't save: {e:#}").into()),
        }
        cx.notify();
    }

    pub(super) fn replace_unreadable_config(&mut self, cx: &mut Context<Self>) {
        self.load_error = None;
        self.write(cx);
    }

    fn reload_if_changed_on_disk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.draft.same_settings(&self.saved)
            || self.apply_task.is_some()
            || self.ui_save_task.is_some()
            || self.load_error.is_some()
        {
            return;
        }
        let now = mtime(&self.path);
        if now == self.disk_mtime {
            return;
        }
        if let Ok(cfg) = Config::load(&self.path) {
            self.saved = cfg.clone();
            self.draft = cfg;
            self.disk_mtime = now;
            self.design.reset();
            self.sync_fields(window, cx);
            self.refresh_preview();
            self.sync_update_check(cx);
            cx.notify();
        }
    }

    pub(super) fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ui = self.draft.ui.clone();
        self.draft = self.original.clone();
        self.draft.ui = ui;
        self.design.reset();
        self.sync_fields(window, cx);
        self.refresh_preview();
        self.sync_update_check(cx);
        self.schedule_apply(cx);
        cx.notify();
    }

    pub(super) fn select(
        &mut self,
        selected: Selected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.page = Page::Crosshair;
        if selected != self.draft.active {
            self.design.reset();
            self.edit(cx, |cfg| cfg.active = selected);
            self.sync_fields(window, cx);
        }
        self.scroll.set_offset(Point::default());
        cx.notify();
    }

    pub(super) fn add(
        &mut self,
        name: String,
        placement: Placement,
        source: Source,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = self.draft.add_custom(name, placement, source);
        self.select(selected, window, cx);
    }

    pub(super) fn add_design(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add(
            "My crosshair".into(),
            Placement::default(),
            Source::Design(Design::default()),
            window,
            cx,
        );
    }

    pub(super) fn add_image(window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(image_prompt("Add"));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                let name = path
                    .file_stem()
                    .map_or_default(|s| s.to_string_lossy().into_owned());
                this.add(
                    name,
                    Placement::default(),
                    Source::Image { path },
                    window,
                    cx,
                );
            });
        })
        .detach();
    }

    pub(super) fn choose_image(window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(image_prompt("Choose"));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.edit_custom(cx, |c| c.source = Source::Image { path });
                this.sync_fields(window, cx);
            });
        })
        .detach();
    }

    pub(super) fn duplicate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(crosshair) = self.current() else {
            return;
        };
        let name = if self.is_preset() {
            crosshair.name.clone()
        } else {
            format!("{} copy", crosshair.name)
        };
        self.add(name, crosshair.placement, crosshair.source, window, cx);
    }

    pub(super) fn move_custom(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Selected::Custom { id } = self.draft.active else {
            return;
        };
        let Some(ix) = self.draft.crosshairs.iter().position(|c| c.id == id) else {
            return;
        };
        let to = if up { ix.checked_sub(1) } else { Some(ix + 1) };
        if let Some(to) = to.filter(|&to| to < self.draft.crosshairs.len()) {
            self.edit(cx, |cfg| cfg.crosshairs.swap(ix, to));
            self.sync_fields(window, cx);
        }
    }

    pub(super) fn delete_custom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Selected::Custom { id } = self.draft.active else {
            return;
        };
        self.edit(cx, |cfg| {
            let removed = cfg.crosshairs.iter().position(|c| c.id == id);
            if let Some(ix) = removed {
                cfg.crosshairs.remove(ix);
            }
            let neighbour = removed.and_then(|ix| {
                cfg.crosshairs
                    .get(ix.min(cfg.crosshairs.len().saturating_sub(1)))
            });
            cfg.active = neighbour.map_or_else(
                || Config::default().active,
                |c| Selected::Custom { id: c.id },
            );
        });
        self.design.reset();
        self.sync_fields(window, cx);
    }

    pub(super) fn toggle_start_with_windows(&mut self, on: bool, cx: &mut Context<Self>) {
        match win::set_startup_enabled(on) {
            Ok(()) => {
                self.start_with_windows = on;
                self.startup_error = None;
            }
            Err(e) => {
                self.start_with_windows = win::startup_enabled();
                self.startup_error = Some(format!("{e:#}").into());
            }
        }
        cx.notify();
    }

    pub(super) fn set_check_for_updates(&mut self, on: bool, cx: &mut Context<Self>) {
        self.edit(cx, |cfg| cfg.check_for_updates = on);
        self.sync_update_check(cx);
    }

    fn sync_update_check(&mut self, cx: &mut Context<Self>) {
        if self.draft.check_for_updates {
            if self.update.is_none() && self.update_task.is_none() {
                self.start_update_check(cx);
            }
        } else {
            self.update_task = None;
            self.update = None;
        }
    }

    fn start_update_check(&mut self, cx: &mut Context<Self>) {
        self.update = updates::cached_status(&updates::cache_path());
        self.update_task = Some(cx.spawn(async move |this, cx| {
            let status = cx
                .background_executor()
                .spawn(async { updates::check_now() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.update_task = None;
                if this.draft.check_for_updates {
                    this.update = status;
                    if this.update.is_some() {
                        win::post_to_overlay(WM_APP_UPDATE);
                    }
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn open_update_release(&mut self, cx: &mut Context<Self>) {
        if !self.draft.check_for_updates {
            return;
        }
        if let Some(status) = &self.update
            && let Err(e) = updates::open_release(status)
        {
            self.status = Status::Failed(format!("{e:#}").into());
            cx.notify();
        }
    }

    pub(super) fn set_zoom(&mut self, zoom: u32, cx: &mut Context<Self>) {
        self.draft.ui.preview_zoom = zoom;
        self.refresh_preview();
        self.schedule_ui_save(cx);
        cx.notify();
    }

    pub(super) fn set_backdrop(&mut self, backdrop: Backdrop, cx: &mut Context<Self>) {
        self.edit_ui(cx, |ui| ui.preview_backdrop = backdrop.as_config().into());
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: gpui_kit::AnyElement = match self.page {
            Page::Crosshair => div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(self.render_crosshair_page(cx))
                .into_any_element(),
            Page::General | Page::Shortcuts => {
                let page = match self.page {
                    Page::General => self.render_general_page(cx),
                    Page::Shortcuts => self.render_shortcuts_page(cx),
                    Page::Crosshair => unreachable!(),
                };
                div()
                    .id("page-scroll")
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .py_5()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(page)
                    .into_any_element()
            }
        };
        let sidebar = self.render_sidebar(cx);
        let status_bar = self.render_status_bar(cx);
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                TitleBar::new().child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .text_sm()
                        .child(
                            Icon::empty()
                                .path(super::BRAND_GLYPH)
                                .size_5()
                                .text_color(theme.foreground),
                        )
                        .child("Nexory Crosshair"),
                ),
            )
            .child(
                h_flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .child(sidebar)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .child(content)
                            .child(status_bar),
                    ),
            )
    }
}

fn subscribe_fields(
    fields: &Fields,
    hotkey_inputs: &[Entity<InputState>],
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Vec<Subscription> {
    let mut subs = Vec::new();
    subs.push(
        cx.subscribe_in(&fields.name, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) && !this.syncing {
                let name = state.read(cx).value().to_string();
                this.edit_custom(cx, |c| c.name = name);
            }
        }),
    );
    subs.push(
        cx.subscribe_in(&fields.code, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) && !this.syncing {
                let text = state.read(cx).value().trim().to_string();
                this.edit_custom(cx, |c| {
                    if let Source::CsCode { code, .. } = &mut c.source {
                        *code = text;
                    }
                });
            }
        }),
    );
    subs.push(
        cx.subscribe_in(&fields.image_path, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) && !this.syncing {
                let text = state.read(cx).value().trim().trim_matches('"').to_string();
                this.edit_custom(cx, |c| {
                    if let Source::Image { path } = &mut c.source {
                        *path = PathBuf::from(text);
                    }
                });
            }
        }),
    );
    for (number, state) in &fields.numbers {
        let number = *number;
        subs.push(
            cx.subscribe_in(state, window, move |this, state, event, _, cx| {
                if !matches!(event, InputEvent::Change) || this.syncing {
                    return;
                }
                let Ok(v) = state.read(cx).value().trim().parse::<i64>() else {
                    return;
                };
                let (lo, hi) = number.range();
                this.set_number(number, v.clamp(lo, hi), cx);
            }),
        );
    }
    subs.push(cx.subscribe_in(
        &fields.scale,
        window,
        |this, _, event: &SliderEvent, _, cx| {
            if let SliderEvent::Change(v) = event
                && !this.syncing
            {
                let v = (v.end() * 100.0).round() / 100.0;
                this.edit_placement(cx, |p| p.scale = v);
            }
        },
    ));
    subs.push(cx.subscribe_in(
        &fields.opacity,
        window,
        |this, _, event: &SliderEvent, _, cx| {
            if let SliderEvent::Change(v) = event
                && !this.syncing
            {
                let v = v.end().round() / 100.0;
                this.edit_placement(cx, |p| p.opacity = v);
            }
        },
    ));
    subs.push(cx.subscribe_in(
        &fields.shadow_opacity,
        window,
        |this, _, event: &SliderEvent, _, cx| {
            if let SliderEvent::Change(v) = event
                && !this.syncing
            {
                let v = v.end().round() / 100.0;
                this.edit_placement(cx, |p| p.shadow.opacity = v);
            }
        },
    ));
    subs.push(cx.subscribe_in(
        &fields.shadow_color,
        window,
        |this, _, event: &ColorPickerEvent, _, cx| {
            if let ColorPickerEvent::Change(Some(color)) = event
                && !this.syncing
            {
                let rgb = to_rgb(*color);
                this.edit_placement(cx, |p| p.shadow.color = rgb.0);
            }
        },
    ));
    for (ix, state) in hotkey_inputs.iter().enumerate() {
        subs.push(
            cx.subscribe_in(state, window, move |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) && !this.syncing {
                    let text = state.read(cx).value().trim().to_string();
                    this.edit(cx, |cfg| *hotkey_slot(&mut cfg.hotkeys, ix) = text);
                }
            }),
        );
    }
    subs
}

pub(super) fn set_text(
    state: &Entity<InputState>,
    text: String,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) {
    if state.read(cx).value() != text {
        state.update(cx, |s, cx| s.set_value(text, window, cx));
    }
}

fn image_prompt(verb: &'static str) -> PathPromptOptions {
    PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(verb.into()),
    }
}

fn hotkey_slot(h: &mut config::Hotkeys, ix: usize) -> &mut String {
    [
        &mut h.toggle,
        &mut h.next_preset,
        &mut h.prev_preset,
        &mut h.nudge_up,
        &mut h.nudge_down,
        &mut h.nudge_left,
        &mut h.nudge_right,
        &mut h.reset_offset,
        &mut h.open_settings,
    ]
    .into_iter()
    .nth(ix)
    .expect("hotkey index in range")
}

pub(super) fn to_hsla(color: Rgb) -> Hsla {
    let [r, g, b] = color.0.map(|v| f32::from(v) / 255.0);
    Rgba { r, g, b, a: 1.0 }.into()
}

pub(super) fn to_rgb(color: Hsla) -> Rgb {
    let c = color.to_rgb();
    let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Rgb([to(c.r), to(c.g), to(c.b)])
}

fn active_monitor_height() -> u32 {
    crate::overlay::foreground_monitor()
        .unwrap_or_else(crate::overlay::primary_monitor)
        .height
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}
