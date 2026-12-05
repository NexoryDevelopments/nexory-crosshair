// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::color_picker::ColorPicker;
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _, StyledExt as _,
    WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Div, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};

use crate::config::{Crosshair, Selected, Source};
use crate::cs_code;
use crate::design::Design;
use crate::share_code;

use super::designer::summary;
use super::layout::{Note, card, label, muted, page_column, row, slider_row, stacked_row};
use super::preview::{Backdrop, Preview, ZOOMS};
use super::sidebar::custom_menu;
use super::view::{Number, SettingsView};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SourceKind {
    Design,
    CsCode,
    Image,
}

impl SettingsView {
    pub(super) fn render_crosshair_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(crosshair) = self.current() else {
            return page_column()
                .child(muted("Choose a crosshair on the left.", cx))
                .into_any_element();
        };
        let header = self.render_header(&crosshair, cx);
        let mut page = page_column().child(header);
        if self.is_preset() {
            page = page.child(muted(
                "Presets can't be changed. Customize makes your own copy to edit; size and \
                 position below apply to this preset directly.",
                cx,
            ));
        } else {
            page = page.child(self.render_source_card(&crosshair, cx));
            if self.current_design().is_some() {
                page = page
                    .child(self.render_layers_card(cx))
                    .child(self.render_layer_card(cx))
                    .child(self.render_outline_card(cx));
            }
        }
        page.child(self.render_placement_card(&crosshair, cx))
            .child(self.render_shadow_card(&crosshair, cx))
            .children(self.render_console_values(&crosshair, cx))
            .into_any_element()
    }

    fn render_header(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Div {
        let kind = match &crosshair.source {
            Source::Design(design) => summary(design.layers.len()),
            Source::CsCode { code, .. } => match cs_code::decode(code) {
                Ok(c) => format!("CS share code · {}", c.format_name()).into(),
                Err(_) => "CS share code".into(),
            },
            Source::Image { .. } => "Image file".into(),
        };
        let subtitle: SharedString = if self.is_preset() {
            format!("Preset · {kind}").into()
        } else {
            kind
        };
        let actions = if self.is_preset() {
            h_flex().child(
                Button::new("customize")
                    .outline()
                    .small()
                    .icon(IconName::Copy)
                    .label("Customize")
                    .tooltip("Copy this preset into My crosshairs to change it")
                    .on_click(cx.listener(|this, _, window, cx| this.duplicate(window, cx))),
            )
        } else {
            let view = cx.entity().downgrade();
            let selected = self.draft.active.clone();
            let ix = match &selected {
                Selected::Custom { id } => self.draft.crosshairs.iter().position(|c| c.id == *id),
                Selected::Preset { .. } => None,
            }
            .unwrap_or_default();
            let count = self.draft.crosshairs.len();
            h_flex()
                .gap_2()
                .child(
                    Button::new("duplicate")
                        .outline()
                        .small()
                        .icon(IconName::Copy)
                        .label("Duplicate")
                        .on_click(cx.listener(|this, _, window, cx| this.duplicate(window, cx))),
                )
                .child(
                    Button::new("crosshair-actions")
                        .outline()
                        .small()
                        .icon(IconName::Ellipsis)
                        .tooltip("More actions")
                        .dropdown_menu(move |menu, _, _| {
                            custom_menu(menu, &view, &selected, ix, count)
                        }),
                )
        };
        h_flex()
            .gap_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .truncate()
                            .child(SharedString::from(crosshair.name.clone())),
                    )
                    .child(muted(subtitle, cx)),
            )
            .child(actions)
    }

    fn render_source_card(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Div {
        let kind = source_kind(&crosshair.source);
        let source = ButtonGroup::new("source-kind")
            .outline()
            .small()
            .child(
                Button::new("source-design")
                    .label("Designer")
                    .selected(kind == SourceKind::Design),
            )
            .child(
                Button::new("source-code")
                    .label("CS code")
                    .selected(kind == SourceKind::CsCode),
            )
            .child(
                Button::new("source-image")
                    .label("Image")
                    .selected(kind == SourceKind::Image),
            )
            .on_click(cx.listener(|this, selected: &Vec<usize>, window, cx| {
                let kind = match selected.first() {
                    Some(0) => SourceKind::Design,
                    Some(1) => SourceKind::CsCode,
                    Some(2) => SourceKind::Image,
                    _ => return,
                };
                this.set_source_kind(kind, window, cx);
            }));
        let mut crosshair_card = card("Crosshair", cx)
            .child(row(
                label("Name", Note::None, cx),
                Input::new(&self.fields.name).small().w_56(),
                cx,
            ))
            .child(row(label("Made with", Note::None, cx), source, cx));
        match &crosshair.source {
            Source::CsCode {
                code,
                render_height,
            } => {
                let decoded = cs_code::decode(code);
                let note = match &decoded {
                    Ok(c) => Note::Hint(format!("Decoded as {}", c.format_name()).into()),
                    Err(e) => Note::Error(e.to_string().into()),
                };
                crosshair_card = crosshair_card
                    .child(stacked_row(
                        label("Share code", note, cx),
                        Input::new(&self.fields.code)
                            .small()
                            .w_full()
                            .font_family(cx.theme().mono_font_family.clone()),
                        cx,
                    ))
                    .child(row(
                        label(
                            "Render for screen height",
                            Note::Hint(if *render_height == 0 {
                                "0 uses the height of the monitor the crosshair is on".into()
                            } else {
                                "Match your in-game resolution if you play stretched".into()
                            }),
                            cx,
                        ),
                        h_flex()
                            .gap_2()
                            .child(
                                Input::new(self.fields.number(Number::RenderHeight))
                                    .small()
                                    .w_24(),
                            )
                            .child(muted("px", cx)),
                        cx,
                    ))
                    .child(row(
                        label(
                            "Edit in the designer",
                            Note::Hint(
                                "Turns this code into layers you can change, pixel for pixel"
                                    .into(),
                            ),
                            cx,
                        ),
                        Button::new("cs-to-design")
                            .outline()
                            .small()
                            .icon(IconName::Palette)
                            .label("Open in designer")
                            .disabled(decoded.is_err())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.set_source_kind(SourceKind::Design, window, cx);
                            })),
                        cx,
                    ));
            }
            Source::Image { path } => {
                let note = if path.as_os_str().is_empty() {
                    Note::Hint("PNG, WebP, SVG or animated GIF".into())
                } else {
                    match &self.preview {
                        Ok(_) => Note::Hint("PNG, WebP, SVG or animated GIF".into()),
                        Err(e) => Note::Error(e.clone()),
                    }
                };
                crosshair_card = crosshair_card
                    .child(stacked_row(
                        label("File", note, cx),
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .gap_2()
                            .child(
                                Input::new(&self.fields.image_path)
                                    .small()
                                    .flex_1()
                                    .min_w_0(),
                            )
                            .child(
                                Button::new("choose-image")
                                    .outline()
                                    .small()
                                    .icon(IconName::FolderOpen)
                                    .label("Choose…")
                                    .on_click(cx.listener(|_, _, window, cx| {
                                        Self::choose_image(window, cx);
                                    })),
                            ),
                        cx,
                    ))
                    .child(row(
                        label(
                            "Smooth scaling",
                            Note::Hint("Turn off for crisp pixel art".into()),
                            cx,
                        ),
                        Switch::new("smooth")
                            .checked(crosshair.placement.smooth)
                            .accessibility_label("Smooth scaling")
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.edit_placement(cx, |p| p.smooth = on);
                            })),
                        cx,
                    ));
            }
            Source::Design(_) => {}
        }
        crosshair_card
    }

    fn set_source_kind(&mut self, kind: SourceKind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current) = self.current() else {
            return;
        };
        if source_kind(&current.source) == kind {
            return;
        }
        let default_height = self.preview_height;
        let source = match kind {
            SourceKind::Design => {
                let design = match &current.source {
                    Source::CsCode {
                        code,
                        render_height,
                    } => {
                        let height = if *render_height > 0 {
                            *render_height
                        } else {
                            default_height
                        } as f32;
                        cs_code::decode(code)
                            .map_or_default(|c| Design::from_geometry(&c.geometry(height)))
                    }
                    _ => Design::default(),
                };
                Source::Design(design)
            }
            SourceKind::CsCode => Source::CsCode {
                code: "CSGO-hLbCn-69VT6-Bok83-9MOqW-SWzwQ".into(),
                render_height: 0,
            },
            SourceKind::Image => Source::Image {
                path: PathBuf::default(),
            },
        };
        self.edit_custom(cx, |c| c.source = source);
        self.design.reset();
        self.sync_fields(window, cx);
    }

    fn render_placement_card(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Div {
        let p = &crosshair.placement;
        card("Size and position", cx)
            .child(slider_row(
                "Scale",
                Note::None,
                &self.fields.scale,
                "Scale",
                format!("{:.2}×", p.scale),
                cx,
            ))
            .child(slider_row(
                "Opacity",
                Note::None,
                &self.fields.opacity,
                "Opacity",
                format!("{:.0}%", p.opacity * 100.0),
                cx,
            ))
            .child(row(
                label(
                    "Offset from center",
                    Note::Hint("Pixels; positive moves right and down".into()),
                    cx,
                ),
                h_flex()
                    .gap_2()
                    .child(muted("X", cx))
                    .child(
                        Input::new(self.fields.number(Number::OffsetX))
                            .small()
                            .w_20(),
                    )
                    .child(muted("Y", cx))
                    .child(
                        Input::new(self.fields.number(Number::OffsetY))
                            .small()
                            .w_20(),
                    )
                    .child(
                        Button::new("center")
                            .outline()
                            .small()
                            .label("Center")
                            .disabled(p.offset_x == 0 && p.offset_y == 0)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.edit_placement(cx, |p| (p.offset_x, p.offset_y) = (0, 0));
                                this.sync_fields(window, cx);
                            })),
                    ),
                cx,
            ))
    }

    fn render_shadow_card(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Div {
        let shadow = &crosshair.placement.shadow;
        card("Drop shadow", cx)
            .child(row(
                label(
                    "Shadow",
                    Note::Hint("Keeps the crosshair readable on bright scenes".into()),
                    cx,
                ),
                Switch::new("shadow")
                    .checked(shadow.enabled)
                    .accessibility_label("Drop shadow")
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.edit_placement(cx, |p| p.shadow.enabled = on);
                    })),
                cx,
            ))
            .when(shadow.enabled, |card| {
                card.child(row(
                    label("Offset", Note::None, cx),
                    h_flex()
                        .gap_2()
                        .child(muted("X", cx))
                        .child(
                            Input::new(self.fields.number(Number::ShadowX))
                                .small()
                                .w_16(),
                        )
                        .child(muted("Y", cx))
                        .child(
                            Input::new(self.fields.number(Number::ShadowY))
                                .small()
                                .w_16(),
                        ),
                    cx,
                ))
                .child(row(
                    label("Blur", Note::None, cx),
                    Input::new(self.fields.number(Number::ShadowBlur))
                        .small()
                        .w_16(),
                    cx,
                ))
                .child(slider_row(
                    "Opacity",
                    Note::None,
                    &self.fields.shadow_opacity,
                    "Shadow opacity",
                    format!("{:.0}%", shadow.opacity * 100.0),
                    cx,
                ))
                .child(row(
                    label("Color", Note::None, cx),
                    ColorPicker::new(&self.fields.shadow_color)
                        .small()
                        .accessibility_label("Shadow color"),
                    cx,
                ))
            })
    }

    fn render_console_values(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Option<Div> {
        let Source::CsCode { code, .. } = &crosshair.source else {
            return None;
        };
        let decoded = cs_code::decode(code).ok()?;
        let header = h_flex()
            .flex_1()
            .justify_between()
            .child("Console values")
            .child(
                Button::new("toggle-convars")
                    .ghost()
                    .xsmall()
                    .label(if self.show_convars { "Hide" } else { "Show" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_convars = !this.show_convars;
                        cx.notify();
                    })),
            );
        Some(card(header, cx).when(self.show_convars, |card| {
            let mono = cx.theme().mono_font_family.clone();
            card.children(decoded.convars().into_iter().map(|(name, value)| {
                h_flex()
                    .px_4()
                    .py_1()
                    .gap_4()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .font_family(mono.clone())
                    .child(div().flex_1().child(name))
                    .child(div().text_color(cx.theme().muted_foreground).child(value))
            }))
        }))
    }

    pub(super) fn render_preview_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let zoom = ButtonGroup::new("zoom")
            .outline()
            .xsmall()
            .children(ZOOMS.map(|z| {
                Button::new(SharedString::from(format!("zoom-{z}")))
                    .label(format!("{z}×"))
                    .selected(self.zoom == z)
            }))
            .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                if let Some(&zoom) = selected.first().and_then(|&ix| ZOOMS.get(ix)) {
                    this.set_zoom(zoom, cx);
                }
            }));
        let backdrop = ButtonGroup::new("backdrop")
            .outline()
            .xsmall()
            .child(
                Button::new("backdrop-dark")
                    .label("Dark")
                    .selected(self.backdrop == Backdrop::Dark),
            )
            .child(
                Button::new("backdrop-light")
                    .label("Light")
                    .selected(self.backdrop == Backdrop::Light),
            )
            .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                this.backdrop = if selected.first() == Some(&1) {
                    Backdrop::Light
                } else {
                    Backdrop::Dark
                };
                cx.notify();
            }));
        let caption = if self.zoom == 1 {
            format!("Actual size on a {} px tall screen", self.preview_height)
        } else {
            format!(
                "{}× zoom of a {} px tall screen",
                self.zoom, self.preview_height
            )
        };

        let share: Result<SharedString, SharedString> = match self.current().map(|c| c.source) {
            Some(Source::Design(design)) => share_code::encode(&design)
                .map(SharedString::from)
                .map_err(|e| SharedString::from(e.to_string())),
            Some(Source::CsCode { code, .. }) => match cs_code::decode(&code) {
                Ok(_) => Ok(code.trim().to_owned().into()),
                Err(_) => Err("Fix the share code to share it".into()),
            },
            Some(Source::Image { .. }) => Err("Image crosshairs can't be shared as a code".into()),
            None => Err(SharedString::default()),
        };
        let share_section = v_flex()
            .gap_2()
            .child(div().text_sm().font_semibold().child("Share code"))
            .child(match &share {
                Ok(code) => div()
                    .p_2()
                    .rounded(theme.radius)
                    .bg(theme.muted)
                    .text_xs()
                    .font_family(theme.mono_font_family.clone())
                    .child(code.clone())
                    .into_any_element(),
                Err(reason) => muted(reason.clone(), cx).into_any_element(),
            })
            .when_some(share.ok(), |section, code| {
                section
                    .child(
                        Button::new("copy-share-code")
                            .outline()
                            .small()
                            .w_full()
                            .icon(IconName::Copy)
                            .label("Copy code")
                            .on_click(move |_, window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
                                window.push_notification("Share code copied", cx);
                            }),
                    )
                    .child(muted(
                        "The code is the crosshair itself: the same design always gives the same \
                         code, so nothing can overwrite it.",
                        cx,
                    ))
            });

        v_flex()
            .id("preview-scroll")
            .w_64()
            .flex_none()
            .h_full()
            .min_h_0()
            .p_4()
            .gap_3()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(theme.border)
            .child(Preview::new(self.preview.clone(), self.backdrop))
            .child(h_flex().justify_between().child(zoom).child(backdrop))
            .child(muted(caption, cx))
            .child(div().h_px().flex_none().bg(theme.border))
            .child(share_section)
            .into_any_element()
    }
}

fn source_kind(source: &Source) -> SourceKind {
    match source {
        Source::Design(_) => SourceKind::Design,
        Source::CsCode { .. } => SourceKind::CsCode,
        Source::Image { .. } => SourceKind::Image,
    }
}
