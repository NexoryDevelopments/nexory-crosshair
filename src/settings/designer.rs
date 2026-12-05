// SPDX-License-Identifier: GPL-3.0-or-later

use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _, h_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Div, ElementId, Entity, ParentElement as _, SharedString,
    Styled as _, Subscription, Window, div,
};

use crate::design::{Layer, MAX_LAYERS, MAX_OUTLINE, MAX_SIZE, Shape, ShapeKind};

use super::layout::{Note, card, label, row, slider_row};
use super::view::{SettingsView, to_hsla, to_rgb};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum DesignField {
    Length,
    VerticalLength,
    LineThickness,
    LineGap,
    DotSize,
    RingGap,
    RingThickness,
    RingSplit,
    BracketGap,
    BracketLength,
    BracketThickness,
    Opacity,
    OutlineWidth,
    OutlineOpacity,
}

impl DesignField {
    const ALL: [Self; 14] = [
        Self::Length,
        Self::VerticalLength,
        Self::LineThickness,
        Self::LineGap,
        Self::DotSize,
        Self::RingGap,
        Self::RingThickness,
        Self::RingSplit,
        Self::BracketGap,
        Self::BracketLength,
        Self::BracketThickness,
        Self::Opacity,
        Self::OutlineWidth,
        Self::OutlineOpacity,
    ];

    fn range(self) -> (f32, f32, f32) {
        let size = f32::from(MAX_SIZE).min(60.0);
        match self {
            Self::LineGap => (-10.0, 40.0, 1.0),
            Self::LineThickness | Self::RingThickness | Self::BracketThickness | Self::DotSize => {
                (1.0, 20.0, 1.0)
            }
            Self::RingSplit => (0.0, 20.0, 1.0),
            Self::Opacity | Self::OutlineOpacity => (0.0, 100.0, 1.0),
            Self::OutlineWidth => (0.0, f32::from(MAX_OUTLINE) / 2.0, 0.5),
            _ => (0.0, size, 1.0),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Length => "Horizontal length",
            Self::VerticalLength => "Vertical length",
            Self::LineThickness | Self::RingThickness | Self::BracketThickness => "Thickness",
            Self::LineGap | Self::RingGap | Self::BracketGap => "Gap",
            Self::DotSize => "Size",
            Self::RingSplit => "Openings",
            Self::BracketLength => "Length",
            Self::Opacity | Self::OutlineOpacity => "Opacity",
            Self::OutlineWidth => "Width",
        }
    }

    fn hint(self) -> Option<&'static str> {
        match self {
            Self::LineGap => Some("Empty pixels between the center and each arm"),
            Self::RingGap => Some("Distance from the center to the ring"),
            Self::RingSplit => Some("Gaps where the ring crosses the axes; 0 closes it"),
            Self::OutlineWidth => Some("0 turns the outline off"),
            _ => None,
        }
    }

    fn get(self, layer: &Layer) -> Option<f32> {
        let v = |n: u8| Some(f32::from(n));
        match (self, layer.shape) {
            (Self::Opacity, _) => Some((f32::from(layer.alpha) / 2.55).round()),
            (Self::OutlineWidth, _) => Some(f32::from(layer.outline.width) / 2.0),
            (Self::OutlineOpacity, _) => Some((f32::from(layer.outline.alpha) / 2.55).round()),
            (Self::Length, Shape::Lines { length, .. })
            | (Self::BracketLength, Shape::Brackets { length, .. }) => v(length),
            (
                Self::VerticalLength,
                Shape::Lines {
                    vertical_length, ..
                },
            ) => v(vertical_length),
            (Self::LineThickness, Shape::Lines { thickness, .. })
            | (Self::RingThickness, Shape::Ring { thickness, .. })
            | (Self::BracketThickness, Shape::Brackets { thickness, .. }) => v(thickness),
            (Self::LineGap, Shape::Lines { gap, .. }) => Some(f32::from(gap)),
            (Self::DotSize, Shape::Dot { size, .. }) => v(size),
            (Self::RingGap, Shape::Ring { gap, .. })
            | (Self::BracketGap, Shape::Brackets { gap, .. }) => v(gap),
            (Self::RingSplit, Shape::Ring { split, .. }) => v(split),
            _ => None,
        }
    }

    fn set(self, layer: &mut Layer, value: f32) {
        let byte = value.round().clamp(0.0, f32::from(MAX_SIZE)) as u8;
        let percent = (value.clamp(0.0, 100.0) * 2.55).round() as u8;
        match (self, &mut layer.shape) {
            (Self::Opacity, _) => layer.alpha = percent,
            (Self::OutlineWidth, _) => {
                layer.outline.width =
                    (value * 2.0).round().clamp(0.0, f32::from(MAX_OUTLINE)) as u8;
            }
            (Self::OutlineOpacity, _) => layer.outline.alpha = percent,
            (Self::Length, Shape::Lines { length, .. })
            | (Self::BracketLength, Shape::Brackets { length, .. }) => *length = byte,
            (
                Self::VerticalLength,
                Shape::Lines {
                    vertical_length, ..
                },
            ) => *vertical_length = byte,
            (Self::LineThickness, Shape::Lines { thickness, .. })
            | (Self::RingThickness, Shape::Ring { thickness, .. })
            | (Self::BracketThickness, Shape::Brackets { thickness, .. }) => {
                *thickness = byte.max(1);
            }
            (Self::LineGap, Shape::Lines { gap, .. }) => {
                *gap = value.round().clamp(-64.0, 127.0) as i8;
            }
            (Self::DotSize, Shape::Dot { size, .. }) => *size = byte.max(1),
            (Self::RingGap, Shape::Ring { gap, .. })
            | (Self::BracketGap, Shape::Brackets { gap, .. }) => *gap = byte,
            (Self::RingSplit, Shape::Ring { split, .. }) => *split = byte,
            _ => {}
        }
    }

    fn display(self, value: f32) -> String {
        match self {
            Self::Opacity | Self::OutlineOpacity => format!("{value:.0}%"),
            Self::OutlineWidth if value == 0.0 => "Off".into(),
            Self::OutlineWidth => format!("{value} px"),
            _ => format!("{value:.0} px"),
        }
    }

    fn for_shape(kind: ShapeKind) -> &'static [Self] {
        match kind {
            ShapeKind::Lines => &[
                Self::Length,
                Self::VerticalLength,
                Self::LineThickness,
                Self::LineGap,
            ],
            ShapeKind::Dot => &[Self::DotSize],
            ShapeKind::Ring => &[Self::RingGap, Self::RingThickness, Self::RingSplit],
            ShapeKind::Brackets => &[
                Self::BracketGap,
                Self::BracketLength,
                Self::BracketThickness,
            ],
        }
    }
}

pub(super) struct DesignControls {
    pub selected: usize,
    keys: Vec<u64>,
    next_key: u64,
    sliders: Vec<(DesignField, Entity<SliderState>)>,
    fill: Entity<ColorPickerState>,
    outline: Entity<ColorPickerState>,
}

impl DesignControls {
    pub fn new(window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let sliders = DesignField::ALL
            .into_iter()
            .map(|field| {
                let (min, max, step) = field.range();
                let state = cx.new(|_| {
                    SliderState::new()
                        .min(min)
                        .max(max)
                        .step(step)
                        .default_value(min)
                });
                (field, state)
            })
            .collect();
        Self {
            selected: 0,
            keys: Vec::new(),
            next_key: 0,
            sliders,
            fill: cx.new(|cx| ColorPickerState::new(window, cx)),
            outline: cx.new(|cx| ColorPickerState::new(window, cx)),
        }
    }

    pub fn subscribe(
        &self,
        window: &mut Window,
        cx: &mut Context<SettingsView>,
    ) -> Vec<Subscription> {
        let mut subscriptions: Vec<Subscription> = self
            .sliders
            .iter()
            .map(|(field, state)| {
                let field = *field;
                cx.subscribe_in(state, window, move |this, _, event: &SliderEvent, _, cx| {
                    if let SliderEvent::Change(v) = event
                        && !this.syncing
                    {
                        let value = v.end();
                        this.edit_layer(cx, |layer| field.set(layer, value));
                    }
                })
            })
            .collect();
        for (picker, outline) in [(&self.fill, false), (&self.outline, true)] {
            subscriptions.push(cx.subscribe_in(
                picker,
                window,
                move |this, _, event: &ColorPickerEvent, _, cx| {
                    if let ColorPickerEvent::Change(Some(color)) = event
                        && !this.syncing
                    {
                        let rgb = to_rgb(*color);
                        this.edit_layer(cx, |layer| {
                            if outline {
                                layer.outline.color = rgb;
                            } else {
                                layer.color = rgb;
                            }
                        });
                    }
                },
            ));
        }
        subscriptions
    }

    pub fn sync(
        &mut self,
        layer: Option<&Layer>,
        window: &mut Window,
        cx: &mut Context<SettingsView>,
    ) {
        let Some(layer) = layer else {
            return;
        };
        for (field, state) in &self.sliders {
            if let Some(value) = field.get(layer) {
                state.update(cx, |s, cx| s.set_value(value, window, cx));
            }
        }
        let (fill, outline) = (to_hsla(layer.color), to_hsla(layer.outline.color));
        self.fill.update(cx, |s, cx| s.set_value(fill, window, cx));
        self.outline
            .update(cx, |s, cx| s.set_value(outline, window, cx));
    }

    fn slider(&self, field: DesignField) -> &Entity<SliderState> {
        &self
            .sliders
            .iter()
            .find(|(f, _)| *f == field)
            .expect("every field has a slider")
            .1
    }

    pub fn reset(&mut self) {
        self.selected = 0;
        self.keys.clear();
    }

    fn key(&mut self, ix: usize, len: usize) -> u64 {
        while self.keys.len() < len {
            self.keys.push(self.next_key);
            self.next_key += 1;
        }
        self.keys.truncate(len);
        self.keys[ix]
    }
}

impl SettingsView {
    fn edit_layer(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Layer)) {
        let ix = self.design.selected;
        self.edit_design(cx, |design| {
            if let Some(layer) = design.layers.get_mut(ix) {
                change(layer);
            }
        });
    }

    fn select_layer(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.design.selected = ix;
        self.sync_fields(window, cx);
        cx.notify();
    }

    fn add_layer(&mut self, kind: ShapeKind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(len) = self.current_design().map(|d| d.layers.len()) else {
            return;
        };
        if len >= MAX_LAYERS {
            return;
        }
        let color = self
            .current_design()
            .and_then(|d| d.layers.first())
            .map(|l| l.color);
        self.edit_design(cx, |design| {
            let mut layer = Layer::new(kind);
            if let Some(color) = color {
                layer.color = color;
            }
            design.layers.push(layer);
        });
        self.design.selected = len;
        self.sync_fields(window, cx);
    }

    fn move_layer(&mut self, ix: usize, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(len) = self.current_design().map(|d| d.layers.len()) else {
            return;
        };
        let Some(to) = (if up { ix.checked_sub(1) } else { Some(ix + 1) }).filter(|&t| t < len)
        else {
            return;
        };
        self.design.key(0, len);
        self.design.keys.swap(ix, to);
        self.edit_design(cx, |design| design.layers.swap(ix, to));
        if self.design.selected == ix {
            self.design.selected = to;
        } else if self.design.selected == to {
            self.design.selected = ix;
        }
        self.sync_fields(window, cx);
    }

    fn delete_layer(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(len) = self.current_design().map(|d| d.layers.len()) else {
            return;
        };
        if len <= 1 || ix >= len {
            return;
        }
        self.design.key(0, len);
        self.design.keys.remove(ix);
        self.edit_design(cx, |design| {
            design.layers.remove(ix);
        });
        self.design.selected = self.design.selected.min(len - 2);
        self.sync_fields(window, cx);
    }

    pub(super) fn render_layers_card(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(design) = self.current_design().cloned() else {
            return div();
        };
        let len = design.layers.len();
        let view = cx.entity().downgrade();
        let rows: Vec<_> = design
            .layers
            .iter()
            .enumerate()
            .map(|(ix, layer)| {
                let key = self.design.key(ix, len);
                let id = |part: &'static str| ElementId::NamedInteger(part.into(), key);
                let selected = ix == self.design.selected;
                let theme = cx.theme();
                h_flex()
                    .px_4()
                    .py_1p5()
                    .gap_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .when(selected, |row| row.bg(theme.list_active))
                    .child(
                        div()
                            .size_3()
                            .flex_none()
                            .rounded_full()
                            .border_1()
                            .border_color(theme.border)
                            .bg(to_hsla(layer.color)),
                    )
                    .child(
                        Button::new(id("layer"))
                            .ghost()
                            .small()
                            .selected(selected)
                            .label(format!("{}. {}", ix + 1, layer.shape.kind().label()))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_layer(ix, window, cx);
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new(id("layer-visible"))
                            .ghost()
                            .xsmall()
                            .icon(if layer.visible {
                                IconName::Eye
                            } else {
                                IconName::EyeOff
                            })
                            .tooltip(if layer.visible {
                                "Hide layer"
                            } else {
                                "Show layer"
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.edit_design(cx, |d| {
                                    if let Some(l) = d.layers.get_mut(ix) {
                                        l.visible = !l.visible;
                                    }
                                });
                            })),
                    )
                    .child(
                        Button::new(id("layer-up"))
                            .ghost()
                            .xsmall()
                            .icon(IconName::ArrowUp)
                            .tooltip("Move up (drawn earlier)")
                            .disabled(ix == 0)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.move_layer(ix, true, window, cx);
                            })),
                    )
                    .child(
                        Button::new(id("layer-down"))
                            .ghost()
                            .xsmall()
                            .icon(IconName::ArrowDown)
                            .tooltip("Move down (drawn later, on top)")
                            .disabled(ix + 1 >= len)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.move_layer(ix, false, window, cx);
                            })),
                    )
                    .child(
                        Button::new(id("layer-delete"))
                            .ghost()
                            .xsmall()
                            .icon(gpui_kit::assets::IconName::Trash)
                            .tooltip("Delete layer")
                            .disabled(len <= 1)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.delete_layer(ix, window, cx);
                            })),
                    )
            })
            .collect();
        let add = Button::new("add-layer")
            .outline()
            .small()
            .icon(IconName::Plus)
            .label("Add layer")
            .disabled(len >= MAX_LAYERS)
            .dropdown_menu(move |menu, _, _| {
                ShapeKind::ALL.into_iter().fold(menu, |menu, kind| {
                    let view = view.clone();
                    menu.item(
                        PopupMenuItem::new(kind.label()).on_click(move |_, window, cx| {
                            let _ = view.update(cx, |this, cx| this.add_layer(kind, window, cx));
                        }),
                    )
                })
            });
        card(
            h_flex()
                .flex_1()
                .justify_between()
                .child("Layers")
                .child(add),
            cx,
        )
        .children(rows)
    }

    fn design_slider_row(
        &self,
        layer: &Layer,
        field: DesignField,
        a11y_prefix: Option<&str>,
        cx: &Context<Self>,
    ) -> Div {
        let value = field.get(layer).unwrap_or_default();
        let note = field.hint().map_or(Note::None, |h| Note::Hint(h.into()));
        let a11y: SharedString = match a11y_prefix {
            Some(prefix) => format!("{prefix} {}", field.label()).into(),
            None => field.label().into(),
        };
        slider_row(
            field.label(),
            note,
            self.design.slider(field),
            a11y,
            field.display(value),
            cx,
        )
    }

    pub(super) fn render_layer_card(&self, cx: &mut Context<Self>) -> Div {
        let Some(layer) = self
            .current_design()
            .and_then(|d| d.layers.get(self.design.selected))
            .cloned()
        else {
            return div();
        };
        let kind = layer.shape.kind();

        let mut shape_card = card(format!("{} layer", kind.label()), cx);
        for &field in DesignField::for_shape(kind) {
            shape_card = shape_card.child(self.design_slider_row(&layer, field, None, cx));
        }
        shape_card = match layer.shape {
            Shape::Lines {
                arms,
                pointed,
                diagonal,
                ..
            } => shape_card
                .child(row(
                    label("Arms", Note::None, cx),
                    ButtonGroup::new("arms")
                        .outline()
                        .small()
                        .multiple(true)
                        .child(
                            Button::new("arm-top")
                                .icon(IconName::ArrowUp)
                                .tooltip("Top arm")
                                .selected(arms.top),
                        )
                        .child(
                            Button::new("arm-right")
                                .icon(IconName::ArrowRight)
                                .tooltip("Right arm")
                                .selected(arms.right),
                        )
                        .child(
                            Button::new("arm-bottom")
                                .icon(IconName::ArrowDown)
                                .tooltip("Bottom arm")
                                .selected(arms.bottom),
                        )
                        .child(
                            Button::new("arm-left")
                                .icon(IconName::ArrowLeft)
                                .tooltip("Left arm")
                                .selected(arms.left),
                        )
                        .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                            let on = |ix: usize| selected.contains(&ix);
                            this.edit_layer(cx, |layer| {
                                if let Shape::Lines { arms, .. } = &mut layer.shape {
                                    (arms.top, arms.right, arms.bottom, arms.left) =
                                        (on(0), on(1), on(2), on(3));
                                }
                            });
                        })),
                    cx,
                ))
                .child(row(
                    label("Ends", Note::None, cx),
                    ButtonGroup::new("tips")
                        .outline()
                        .small()
                        .child(
                            Button::new("tips-square")
                                .label("Square")
                                .selected(!pointed),
                        )
                        .child(
                            Button::new("tips-pointed")
                                .label("Pointed")
                                .selected(pointed),
                        )
                        .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                            let pointed_now = selected.first() == Some(&1);
                            this.edit_layer(cx, |layer| {
                                if let Shape::Lines { pointed, .. } = &mut layer.shape {
                                    *pointed = pointed_now;
                                }
                            });
                        })),
                    cx,
                ))
                .child(row(
                    label(
                        "Diagonal",
                        Note::Hint("Rotates the arms 45° into an X".into()),
                        cx,
                    ),
                    Switch::new("diagonal")
                        .checked(diagonal)
                        .accessibility_label("Diagonal")
                        .on_click(cx.listener(|this, on: &bool, _, cx| {
                            let on = *on;
                            this.edit_layer(cx, |layer| {
                                if let Shape::Lines { diagonal, .. } = &mut layer.shape {
                                    *diagonal = on;
                                }
                            });
                        })),
                    cx,
                )),
            Shape::Dot { round, .. } => shape_card.child(row(
                label("Shape", Note::None, cx),
                ButtonGroup::new("dot-shape")
                    .outline()
                    .small()
                    .child(Button::new("dot-square").label("Square").selected(!round))
                    .child(Button::new("dot-round").label("Round").selected(round))
                    .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                        let round_now = selected.first() == Some(&1);
                        this.edit_layer(cx, |layer| {
                            if let Shape::Dot { round, .. } = &mut layer.shape {
                                *round = round_now;
                            }
                        });
                    })),
                cx,
            )),
            Shape::Brackets { closed, .. } => shape_card.child(row(
                label(
                    "Full square",
                    Note::Hint("Joins the corners into a frame".into()),
                    cx,
                ),
                Switch::new("brackets-closed")
                    .checked(closed)
                    .accessibility_label("Full square")
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.edit_layer(cx, |layer| {
                            if let Shape::Brackets { closed, .. } = &mut layer.shape {
                                *closed = on;
                            }
                        });
                    })),
                cx,
            )),
            Shape::Ring { .. } => shape_card,
        };
        shape_card
            .child(row(
                label("Color", Note::None, cx),
                ColorPicker::new(&self.design.fill)
                    .small()
                    .accessibility_label("Layer color"),
                cx,
            ))
            .child(self.design_slider_row(&layer, DesignField::Opacity, None, cx))
    }

    pub(super) fn render_outline_card(&self, cx: &mut Context<Self>) -> Div {
        let Some(layer) = self
            .current_design()
            .and_then(|d| d.layers.get(self.design.selected))
            .cloned()
        else {
            return div();
        };
        let outline_on = layer.outline.width > 0;
        let half_applies = match layer.shape {
            Shape::Lines {
                diagonal, pointed, ..
            } => !diagonal && !pointed,
            Shape::Dot { round, .. } => !round,
            Shape::Brackets { .. } => true,
            Shape::Ring { .. } => false,
        };
        let mut outline_card = card("Outline", cx).child(self.design_slider_row(
            &layer,
            DesignField::OutlineWidth,
            Some("Outline"),
            cx,
        ));
        if outline_on {
            outline_card = outline_card
                .child(row(
                    label("Color", Note::None, cx),
                    ColorPicker::new(&self.design.outline)
                        .small()
                        .accessibility_label("Outline color"),
                    cx,
                ))
                .child(self.design_slider_row(
                    &layer,
                    DesignField::OutlineOpacity,
                    Some("Outline"),
                    cx,
                ));
            if half_applies {
                outline_card = outline_card.child(row(
                    label(
                        "Half outline",
                        Note::Hint("Only the bottom and right edges, like CS2".into()),
                        cx,
                    ),
                    Switch::new("outline-half")
                        .checked(layer.outline.half)
                        .accessibility_label("Half outline")
                        .on_click(cx.listener(|this, on: &bool, _, cx| {
                            let on = *on;
                            this.edit_layer(cx, |layer| layer.outline.half = on);
                        })),
                    cx,
                ));
            }
        }
        outline_card
    }
}

pub(super) fn summary(layers: usize) -> SharedString {
    match layers {
        1 => "Designed · 1 layer".into(),
        n => format!("Designed · {n} layers").into(),
    }
}
