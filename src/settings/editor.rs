// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonGroup};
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
    rems,
};

use crate::config::{Crosshair, Selected, Source};
use crate::cs_code;
use crate::design::Design;
use crate::share_code;

use super::designer::summary;
use super::layout::{
    Note, card, collapsible_card, label, muted, page_column, row, slider_row, stacked_row,
};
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
                .py_6()
                .child(muted("Choose a crosshair on the left.", cx))
                .into_any_element();
        };
        let topbar = self.render_topbar(&crosshair, cx);
        let stage = self.render_preview_stage(&crosshair, cx);

        let body: AnyElement = if !self.is_preset() && self.current_design().is_some() {
            self.render_design_workbench(&crosshair, cx)
        } else {
            let mut column = page_column().py_4();
            if self.is_preset() {
                column = column.child(muted(
                    "Presets can't be changed. Customize makes your own copy to edit; size and \
                     position below apply to this preset directly.",
                    cx,
                ));
            } else {
                column = column.child(self.render_source_card(&crosshair, cx));
            }
            column = column
                .child(self.render_placement_card(&crosshair, cx))
                .child(self.render_shadow_card(&crosshair, cx))
                .children(self.render_console_values(&crosshair, cx));
            div()
                .id("page-scroll")
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(column)
                .into_any_element()
        };

        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(topbar)
            .child(stage)
            .child(body)
            .into_any_element()
    }

    fn render_topbar(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let share_btn = self.share_code_button(crosshair, cx);

        let left: AnyElement = if self.is_preset() {
            let kind = match &crosshair.source {
                Source::Design(design) => summary(design.layers.len()),
                Source::CsCode { code, .. } => match cs_code::decode(code) {
                    Ok(c) => format!("CS share code · {}", c.format_name()).into(),
                    Err(_) => "CS share code".into(),
                },
                Source::Image { .. } => "Image file".into(),
            };
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .truncate()
                        .child(SharedString::from(crosshair.name.clone())),
                )
                .child(muted(format!("Preset · {kind}"), cx))
                .into_any_element()
        } else {
            let kind = source_kind(&crosshair.source);
            let source_switcher = ButtonGroup::new("source-kind")
                .outline()
                .xsmall()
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
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2p5()
                .child(Input::new(&self.fields.name).small().w(rems(11.0)))
                .child(source_switcher)
                .into_any_element()
        };

        let right = if self.is_preset() {
            h_flex()
                .flex_none()
                .items_center()
                .gap_2()
                .children(share_btn)
                .child(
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
                .flex_none()
                .items_center()
                .gap_2()
                .children(share_btn)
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
            .w_full()
            .flex_none()
            .px_4()
            .py_2p5()
            .gap_3()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(theme.border)
            .child(left)
            .child(right)
    }

    fn share_code_button(&self, crosshair: &Crosshair, cx: &Context<Self>) -> Option<Button> {
        let code: SharedString = match &crosshair.source {
            Source::Design(design) => share_code::encode(design).ok()?.into(),
            Source::CsCode { code, .. } => {
                cs_code::decode(code).ok()?;
                code.trim().to_owned().into()
            }
            Source::Image { .. } => return None,
        };
        let short = if code.len() > 16 {
            format!("{}…", &code[..15])
        } else {
            code.to_string()
        };
        let full_for_copy = code.clone();
        Some(
            Button::new("copy-share-code")
                .outline()
                .small()
                .icon(IconName::Copy)
                .label(short)
                .tooltip(format!("Copy share code: {code}"))
                .font_family(cx.theme().mono_font_family.clone())
                .on_click(move |_, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(full_for_copy.to_string()));
                    window.push_notification("Share code copied", cx);
                }),
        )
    }

    fn render_preview_stage(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let current_zoom = self.draft.ui.preview_zoom;
        let current_backdrop = Backdrop::from_config(&self.draft.ui.preview_backdrop);

        let zoom = ButtonGroup::new("zoom")
            .outline()
            .xsmall()
            .children(ZOOMS.map(|z| {
                Button::new(SharedString::from(format!("zoom-{z}")))
                    .label(format!("{z}×"))
                    .selected(current_zoom == z)
            }))
            .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                if let Some(&zoom) = selected.first().and_then(|&ix| ZOOMS.get(ix)) {
                    this.set_zoom(zoom, cx);
                }
            }));

        let backdrop = ButtonGroup::new("backdrop")
            .outline()
            .xsmall()
            .children(Backdrop::ALL.map(|b| {
                Button::new(SharedString::from(format!("backdrop-{}", b.as_config())))
                    .label(b.label())
                    .selected(current_backdrop == b)
            }))
            .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                if let Some(&b) = selected.first().and_then(|&ix| Backdrop::ALL.get(ix)) {
                    this.set_backdrop(b, cx);
                }
            }));

        let dims = self
            .preview
            .as_ref()
            .ok()
            .map(|p| {
                let (w, h) = p.source_dimensions();
                format!("{w}×{h} px")
            })
            .unwrap_or_default();

        let zoom_label = if current_zoom == 1 {
            "Actual size".to_string()
        } else {
            format!("{current_zoom}× zoom")
        };

        let mut parts = vec![zoom_label];
        if !dims.is_empty() {
            parts.push(dims);
        }
        if let Source::Design(design) = &crosshair.source {
            let visible = design.layers.iter().filter(|l| l.visible).count();
            parts.push(match visible {
                1 => "1 visible layer".into(),
                n => format!("{n} visible layers"),
            });
        }
        parts.push(format!("{}p", self.preview_height));
        let caption = parts.join(" · ");

        v_flex()
            .w_full()
            .flex_none()
            .px_4()
            .py_3()
            .gap_2()
            .border_b_1()
            .border_color(theme.border)
            .child(Preview::new(
                self.preview.clone(),
                current_backdrop,
                current_zoom,
            ))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .flex_wrap()
                    .child(h_flex().items_center().gap_2().child(zoom).child(backdrop))
                    .child(muted(caption, cx)),
            )
    }

    fn render_source_card(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Div {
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
                card("CS share code", cx)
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
                    ))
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
                card("Image file", cx)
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
                    ))
            }
            Source::Design(_) => div(),
        }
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

    pub(super) fn render_placement_card(
        &self,
        crosshair: &Crosshair,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = &crosshair.placement;
        let summary: SharedString =
            format!("{:.2}× · ({}, {})", p.scale, p.offset_x, p.offset_y).into();
        collapsible_card(
            "sec-placement",
            "Size and position",
            Some(summary),
            self.draft.ui.section_placement_open,
            cx.listener(|this, _, _, cx| {
                this.edit_ui(cx, |ui| {
                    ui.section_placement_open = !ui.section_placement_open;
                });
            }),
            |card| {
                card.child(slider_row(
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
            },
            cx,
        )
    }

    pub(super) fn render_shadow_card(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Div {
        let shadow = &crosshair.placement.shadow;
        let summary: SharedString = if shadow.enabled {
            format!("blur {} · {:.0}%", shadow.blur, shadow.opacity * 100.0).into()
        } else {
            "Off".into()
        };
        collapsible_card(
            "sec-shadow",
            "Drop shadow",
            Some(summary),
            self.draft.ui.section_shadow_open,
            cx.listener(|this, _, _, cx| {
                this.edit_ui(cx, |ui| ui.section_shadow_open = !ui.section_shadow_open);
            }),
            |card| {
                card.child(row(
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
            },
            cx,
        )
    }

    fn render_console_values(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Option<Div> {
        let Source::CsCode { code, .. } = &crosshair.source else {
            return None;
        };
        let decoded = cs_code::decode(code).ok()?;
        Some(collapsible_card(
            "sec-convars",
            "Console values",
            Some(if self.show_convars { "Shown" } else { "Hidden" }.into()),
            self.show_convars,
            cx.listener(|this, _, _, cx| {
                this.show_convars = !this.show_convars;
                cx.notify();
            }),
            |card| {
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
            },
            cx,
        ))
    }
}

fn source_kind(source: &Source) -> SourceKind {
    match source {
        Source::Design(_) => SourceKind::Design,
        Source::CsCode { .. } => SourceKind::CsCode,
        Source::Image { .. } => SourceKind::Image,
    }
}
