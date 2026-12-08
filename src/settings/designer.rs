// SPDX-License-Identifier: GPL-3.0-or-later

use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, ElementId, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, rems,
};

use crate::config::Crosshair;
use crate::design::{
    Layer, MAX_CHEVRON_ANGLE, MAX_LAYER_OFFSET, MAX_LAYERS, MAX_OUTLINE, MAX_SIZE,
    MIN_CHEVRON_ANGLE, Rgb, Shape, ShapeKind,
};

use super::layout::{Note, collapsible_card, compact_slider, label, muted, row, slider_row};
use super::view::{SettingsView, to_hsla, to_rgb};

const SWATCHES: [(&str, Rgb); 6] = [
    ("Neon green", Rgb([0, 255, 0])),
    ("Cyan", Rgb([0, 255, 255])),
    ("Red", Rgb([255, 59, 78])),
    ("Yellow", Rgb([255, 255, 0])),
    ("Magenta", Rgb([255, 0, 255])),
    ("White", Rgb([255, 255, 255])),
];

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum DesignerTab {
    #[default]
    Shape,
    Style,
    Placement,
}

impl DesignerTab {
    fn index(self) -> usize {
        match self {
            Self::Shape => 0,
            Self::Style => 1,
            Self::Placement => 2,
        }
    }

    fn from_index(ix: usize) -> Self {
        match ix {
            1 => Self::Style,
            2 => Self::Placement,
            _ => Self::Shape,
        }
    }
}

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
    ChevronLength,
    ChevronThickness,
    ChevronAngle,
    ChevronGap,
    DiamondGap,
    DiamondThickness,
    LayerRotation,
    LayerOffsetX,
    LayerOffsetY,
    Opacity,
    OutlineWidth,
    OutlineOpacity,
}

impl DesignField {
    const ALL: [Self; 23] = [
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
        Self::ChevronLength,
        Self::ChevronThickness,
        Self::ChevronAngle,
        Self::ChevronGap,
        Self::DiamondGap,
        Self::DiamondThickness,
        Self::LayerRotation,
        Self::LayerOffsetX,
        Self::LayerOffsetY,
        Self::Opacity,
        Self::OutlineWidth,
        Self::OutlineOpacity,
    ];

    fn range(self) -> (f32, f32, f32) {
        let size = f32::from(MAX_SIZE).min(60.0);
        match self {
            Self::LineGap | Self::ChevronGap => (-20.0, 40.0, 1.0),
            Self::LineThickness
            | Self::RingThickness
            | Self::BracketThickness
            | Self::ChevronThickness
            | Self::DiamondThickness
            | Self::DotSize => (1.0, 20.0, 1.0),
            Self::ChevronLength => (1.0, size, 1.0),
            Self::ChevronAngle => (
                f32::from(MIN_CHEVRON_ANGLE),
                f32::from(MAX_CHEVRON_ANGLE),
                5.0,
            ),
            Self::DiamondGap => (1.0, size, 1.0),
            Self::RingSplit => (0.0, 20.0, 1.0),
            Self::LayerRotation => (0.0, 355.0, 5.0),
            Self::LayerOffsetX | Self::LayerOffsetY => (-40.0, 40.0, 1.0),
            Self::Opacity | Self::OutlineOpacity => (0.0, 100.0, 1.0),
            Self::OutlineWidth => (0.0, f32::from(MAX_OUTLINE) / 2.0, 0.5),
            _ => (0.0, size, 1.0),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Length => "Horizontal length",
            Self::VerticalLength => "Vertical length",
            Self::LineThickness
            | Self::RingThickness
            | Self::BracketThickness
            | Self::ChevronThickness
            | Self::DiamondThickness => "Thickness",
            Self::LineGap
            | Self::RingGap
            | Self::BracketGap
            | Self::ChevronGap
            | Self::DiamondGap => "Gap",
            Self::DotSize => "Size",
            Self::RingSplit => "Openings",
            Self::BracketLength | Self::ChevronLength => "Length",
            Self::ChevronAngle => "Angle",
            Self::LayerRotation => "Rotation",
            Self::LayerOffsetX => "Offset X",
            Self::LayerOffsetY => "Offset Y",
            Self::Opacity | Self::OutlineOpacity => "Opacity",
            Self::OutlineWidth => "Width",
        }
    }

    fn get(self, layer: &Layer) -> Option<f32> {
        let v = |n: u8| Some(f32::from(n));
        match (self, layer.shape) {
            (Self::Opacity, _) => Some((f32::from(layer.alpha) / 2.55).round()),
            (Self::OutlineWidth, _) => Some(f32::from(layer.outline.width) / 2.0),
            (Self::OutlineOpacity, _) => Some((f32::from(layer.outline.alpha) / 2.55).round()),
            (Self::LayerRotation, _) => Some(f32::from(effective_rotation(layer))),
            (Self::LayerOffsetX, _) => Some(f32::from(layer.offset_x)),
            (Self::LayerOffsetY, _) => Some(f32::from(layer.offset_y)),
            (Self::Length, Shape::Lines { length, .. })
            | (Self::BracketLength, Shape::Brackets { length, .. })
            | (Self::ChevronLength, Shape::Chevron { length, .. }) => v(length),
            (
                Self::VerticalLength,
                Shape::Lines {
                    vertical_length, ..
                },
            ) => v(vertical_length),
            (Self::LineThickness, Shape::Lines { thickness, .. })
            | (Self::RingThickness, Shape::Ring { thickness, .. })
            | (Self::BracketThickness, Shape::Brackets { thickness, .. })
            | (Self::ChevronThickness, Shape::Chevron { thickness, .. })
            | (Self::DiamondThickness, Shape::Diamond { thickness, .. }) => v(thickness),
            (Self::LineGap, Shape::Lines { gap, .. })
            | (Self::ChevronGap, Shape::Chevron { gap, .. }) => Some(f32::from(gap)),
            (Self::ChevronAngle, Shape::Chevron { angle, .. }) => v(angle),
            (Self::DotSize, Shape::Dot { size, .. }) => v(size),
            (Self::RingGap, Shape::Ring { gap, .. })
            | (Self::BracketGap, Shape::Brackets { gap, .. })
            | (Self::DiamondGap, Shape::Diamond { gap, .. }) => v(gap),
            (Self::RingSplit, Shape::Ring { split, .. }) => v(split),
            _ => None,
        }
    }

    fn set(self, layer: &mut Layer, value: f32, link_lengths: bool) {
        let byte = value.round().clamp(0.0, f32::from(MAX_SIZE)) as u8;
        let percent = (value.clamp(0.0, 100.0) * 2.55).round() as u8;
        let offset = value
            .round()
            .clamp(-f32::from(MAX_LAYER_OFFSET), f32::from(MAX_LAYER_OFFSET))
            as i8;
        match (self, &mut layer.shape) {
            (Self::Opacity, _) => layer.alpha = percent,
            (Self::OutlineWidth, _) => {
                layer.outline.width =
                    (value * 2.0).round().clamp(0.0, f32::from(MAX_OUTLINE)) as u8;
            }
            (Self::OutlineOpacity, _) => layer.outline.alpha = percent,
            (Self::LayerRotation, _) => set_rotation(layer, value.round().rem_euclid(360.0) as u16),
            (Self::LayerOffsetX, _) => layer.offset_x = offset,
            (Self::LayerOffsetY, _) => layer.offset_y = offset,
            (
                Self::Length,
                Shape::Lines {
                    length,
                    vertical_length,
                    ..
                },
            ) => {
                *length = byte;
                if link_lengths {
                    *vertical_length = byte;
                }
            }
            (Self::BracketLength, Shape::Brackets { length, .. }) => *length = byte,
            (Self::ChevronLength, Shape::Chevron { length, .. }) => *length = byte.max(1),
            (
                Self::VerticalLength,
                Shape::Lines {
                    vertical_length, ..
                },
            ) => *vertical_length = byte,
            (Self::LineThickness, Shape::Lines { thickness, .. })
            | (Self::RingThickness, Shape::Ring { thickness, .. })
            | (Self::BracketThickness, Shape::Brackets { thickness, .. })
            | (Self::ChevronThickness, Shape::Chevron { thickness, .. })
            | (Self::DiamondThickness, Shape::Diamond { thickness, .. }) => {
                *thickness = byte.max(1);
            }
            (Self::LineGap, Shape::Lines { gap, .. })
            | (Self::ChevronGap, Shape::Chevron { gap, .. }) => {
                *gap = value.round().clamp(-64.0, 127.0) as i8;
            }
            (Self::ChevronAngle, Shape::Chevron { angle, .. }) => {
                *angle = value
                    .round()
                    .clamp(f32::from(MIN_CHEVRON_ANGLE), f32::from(MAX_CHEVRON_ANGLE))
                    as u8;
            }
            (Self::DotSize, Shape::Dot { size, .. }) => *size = byte.max(1),
            (Self::RingGap, Shape::Ring { gap, .. })
            | (Self::BracketGap, Shape::Brackets { gap, .. }) => *gap = byte,
            (Self::DiamondGap, Shape::Diamond { gap, .. }) => *gap = byte.max(1),
            (Self::RingSplit, Shape::Ring { split, .. }) => *split = byte,
            _ => {}
        }
    }

    fn display(self, value: f32) -> String {
        match self {
            Self::Opacity | Self::OutlineOpacity => format!("{value:.0}%"),
            Self::OutlineWidth if value == 0.0 => "Off".into(),
            Self::OutlineWidth => format!("{value} px"),
            Self::ChevronAngle | Self::LayerRotation => format!("{value:.0}°"),
            _ => format!("{value:.0} px"),
        }
    }
}

fn effective_rotation(layer: &Layer) -> u16 {
    let extra = match layer.shape {
        Shape::Lines { diagonal: true, .. } => 45,
        _ => 0,
    };
    (layer.rotation + extra) % 360
}

fn set_rotation(layer: &mut Layer, angle: u16) {
    layer.rotation = angle % 360;
    if let Shape::Lines { diagonal, .. } = &mut layer.shape {
        *diagonal = false;
    }
}

fn shape_icon(kind: ShapeKind) -> Icon {
    match kind {
        ShapeKind::Lines => Icon::new(gpui_kit::assets::IconName::Crosshair),
        ShapeKind::Dot => Icon::new(gpui_kit::assets::IconName::Dot),
        ShapeKind::Ring => Icon::new(gpui_kit::assets::IconName::Circle),
        ShapeKind::Brackets => Icon::new(gpui_kit::assets::IconName::Scan),
        ShapeKind::Chevron => Icon::new(gpui_kit::assets::IconName::ChevronUp),
        ShapeKind::Diamond => Icon::new(gpui_kit::assets::IconName::Diamond),
    }
}

pub(super) struct DesignControls {
    pub selected: usize,
    pub tab: DesignerTab,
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
            tab: DesignerTab::Shape,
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
                cx.subscribe_in(
                    state,
                    window,
                    move |this, _, event: &SliderEvent, window, cx| {
                        if let SliderEvent::Change(v) = event
                            && !this.syncing
                        {
                            let value = v.end();
                            let linked = this.draft.ui.link_line_lengths;
                            this.edit_layer(cx, |layer| field.set(layer, value, linked));
                            if field == DesignField::Length && linked {
                                this.syncing = true;
                                this.design
                                    .slider(DesignField::VerticalLength)
                                    .update(cx, |s, cx| s.set_value(value, window, cx));
                                this.syncing = false;
                            }
                        }
                    },
                )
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

    fn duplicate_layer(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(len) = self.current_design().map(|d| d.layers.len()) else {
            return;
        };
        if len >= MAX_LAYERS || ix >= len {
            return;
        }
        self.design.key(0, len);
        let new_key = self.design.next_key;
        self.design.next_key += 1;
        self.design.keys.insert(ix + 1, new_key);
        self.edit_design(cx, |design| {
            let copy = design.layers[ix].clone();
            design.layers.insert(ix + 1, copy);
        });
        self.design.selected = ix + 1;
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

    pub(super) fn render_design_workbench(
        &mut self,
        crosshair: &Crosshair,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let layers_rail = self.render_layers_rail(cx);
        let inspector = self.render_inspector(crosshair, cx);
        h_flex()
            .items_stretch()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(layers_rail)
            .child(inspector)
            .into_any_element()
    }

    fn render_layers_rail(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(design) = self.current_design().cloned() else {
            return div();
        };
        let len = design.layers.len();
        let selected_ix = self.design.selected.min(len.saturating_sub(1));
        let theme = cx.theme();

        let add_buttons: Vec<_> = ShapeKind::ALL
            .into_iter()
            .map(|kind| {
                let id = SharedString::from(format!("add-shape-{}", kind.label()));
                Button::new(id)
                    .outline()
                    .xsmall()
                    .flex_1()
                    .icon(shape_icon(kind))
                    .tooltip(format!("Add {}", kind.label()))
                    .disabled(len >= MAX_LAYERS)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.add_layer(kind, window, cx);
                    }))
            })
            .collect();

        let rows: Vec<_> = design
            .layers
            .iter()
            .enumerate()
            .map(|(ix, layer)| {
                let key = self.design.key(ix, len);
                let id = |part: &'static str| ElementId::NamedInteger(part.into(), key);
                let selected = ix == selected_ix;
                let theme = cx.theme();
                h_flex()
                    .w_full()
                    .px_1p5()
                    .py_1()
                    .gap_1p5()
                    .items_center()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(if selected {
                        theme.list_active_border
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .when(selected, |row| row.bg(theme.list_active))
                    .when(!layer.visible, |row| row.opacity(0.5))
                    .child(
                        div()
                            .size_2p5()
                            .flex_none()
                            .rounded_full()
                            .border_1()
                            .border_color(theme.border)
                            .bg(to_hsla(layer.color)),
                    )
                    .child(
                        Button::new(id("layer"))
                            .ghost()
                            .xsmall()
                            .flex_1()
                            .min_w_0()
                            .selected(selected)
                            .label(format!("{}. {}", ix + 1, layer.shape.kind().label()))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_layer(ix, window, cx);
                            })),
                    )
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
            })
            .collect();

        let actions = h_flex()
            .w_full()
            .gap_1()
            .pt_2()
            .border_t_1()
            .border_color(theme.border)
            .child(
                Button::new("layer-duplicate")
                    .outline()
                    .xsmall()
                    .flex_1()
                    .icon(IconName::Copy)
                    .tooltip("Duplicate selected layer")
                    .disabled(len >= MAX_LAYERS)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.duplicate_layer(selected_ix, window, cx);
                    })),
            )
            .child(
                Button::new("layer-move-up")
                    .outline()
                    .xsmall()
                    .flex_1()
                    .icon(IconName::ArrowUp)
                    .tooltip("Move layer up (drawn earlier)")
                    .disabled(selected_ix == 0)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.move_layer(selected_ix, true, window, cx);
                    })),
            )
            .child(
                Button::new("layer-move-down")
                    .outline()
                    .xsmall()
                    .flex_1()
                    .icon(IconName::ArrowDown)
                    .tooltip("Move layer down (drawn on top)")
                    .disabled(selected_ix + 1 >= len)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.move_layer(selected_ix, false, window, cx);
                    })),
            )
            .child(
                Button::new("layer-delete-selected")
                    .outline()
                    .xsmall()
                    .flex_1()
                    .icon(gpui_kit::assets::IconName::Trash)
                    .tooltip("Delete selected layer")
                    .disabled(len <= 1)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.delete_layer(selected_ix, window, cx);
                    })),
            );

        v_flex()
            .w(rems(15.0))
            .flex_none()
            .h_full()
            .min_h_0()
            .p_3()
            .gap_2p5()
            .border_r_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().text_xs().font_semibold().child("Layers"))
                    .child(muted(format!("{len} / {MAX_LAYERS}"), cx)),
            )
            .child(h_flex().w_full().gap_1().children(add_buttons))
            .child(
                div()
                    .id("layers-list-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(v_flex().gap_1().children(rows)),
            )
            .child(actions)
    }

    fn render_inspector(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let tab_bar = TabBar::new("designer-tabs")
            .underline()
            .small()
            .px_3()
            .border_b_1()
            .border_color(theme.border)
            .selected_index(self.design.tab.index())
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.design.tab = DesignerTab::from_index(*ix);
                cx.notify();
            }))
            .child(Tab::new().label("Shape"))
            .child(Tab::new().label("Style & Outline"))
            .child(Tab::new().label("Placement & Shadow"));

        let body = match self.design.tab {
            DesignerTab::Shape => self.render_shape_tab(cx),
            DesignerTab::Style => self.render_style_tab(cx),
            DesignerTab::Placement => self.render_placement_tab(crosshair, cx),
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .child(tab_bar)
            .child(
                div()
                    .id("inspector-scroll")
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(v_flex().w_full().p_4().gap_3().children(body)),
            )
    }

    fn compact_field(
        &self,
        layer: &Layer,
        field: DesignField,
        label_override: Option<&'static str>,
        cx: &Context<Self>,
    ) -> Div {
        let value = field.get(layer).unwrap_or_default();
        let title = label_override.unwrap_or_else(|| field.label());
        compact_slider(
            title,
            self.design.slider(field),
            title,
            field.display(value),
            cx,
        )
    }

    fn render_shape_tab(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(layer) = self
            .current_design()
            .and_then(|d| d.layers.get(self.design.selected))
            .cloned()
        else {
            return Vec::new();
        };
        let kind = layer.shape.kind();
        let linked = self.draft.ui.link_line_lengths;
        let ui = &self.draft.ui;

        let geometry_summary: Option<SharedString> = match layer.shape {
            Shape::Lines {
                length,
                vertical_length,
                thickness,
                gap,
                ..
            } => Some(if linked && length == vertical_length {
                format!("{length}×{thickness} px · gap {gap}").into()
            } else {
                format!("{length}/{vertical_length}×{thickness} px · gap {gap}").into()
            }),
            Shape::Dot { size, round } => {
                Some(format!("{} px · {}", size, if round { "Round" } else { "Square" }).into())
            }
            Shape::Ring {
                gap,
                thickness,
                split,
            } => Some(format!("gap {gap} · {thickness} px · split {split}").into()),
            Shape::Brackets {
                gap,
                length,
                thickness,
                ..
            } => Some(format!("gap {gap} · len {length} · {thickness} px").into()),
            Shape::Chevron {
                length,
                thickness,
                angle,
                ..
            } => Some(format!("{length}×{thickness} px · {angle}°").into()),
            Shape::Diamond {
                gap,
                thickness,
                filled,
            } => Some(if filled {
                format!("{gap} px · Filled").into()
            } else {
                format!("gap {gap} · {thickness} px").into()
            }),
        };

        let geometry_card = collapsible_card(
            "sec-geometry",
            format!("{} geometry", kind.label()),
            geometry_summary,
            ui.section_geometry_open,
            cx.listener(|this, _, _, cx| {
                this.edit_ui(cx, |ui| {
                    ui.section_geometry_open = !ui.section_geometry_open;
                });
            }),
            |card| {
                let grid = v_flex()
                    .w_full()
                    .px_3p5()
                    .py_3()
                    .gap_3()
                    .border_t_1()
                    .border_color(cx.theme().border);
                let grid = match layer.shape {
                    Shape::Lines { .. } => {
                        let link_btn = Button::new("link-hv-lengths")
                            .outline()
                            .xsmall()
                            .icon(if linked {
                                gpui_kit::assets::IconName::Link2
                            } else {
                                gpui_kit::assets::IconName::Unlink2
                            })
                            .label(if linked { "Linked H/V" } else { "Split H/V" })
                            .tooltip("Keep horizontal and vertical arm lengths equal")
                            .on_click(cx.listener(|this, _, window, cx| {
                                let now_linked = !this.draft.ui.link_line_lengths;
                                this.edit_ui(cx, |ui| ui.link_line_lengths = now_linked);
                                if now_linked {
                                    this.edit_layer(cx, |l| {
                                        if let Shape::Lines {
                                            length,
                                            vertical_length,
                                            ..
                                        } = &mut l.shape
                                        {
                                            *vertical_length = *length;
                                        }
                                    });
                                    this.sync_fields(window, cx);
                                }
                            }));
                        if linked {
                            let top_row = h_flex()
                                .w_full()
                                .gap_4()
                                .items_end()
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::Length,
                                    Some("Arm length"),
                                    cx,
                                ))
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::LineThickness,
                                    None,
                                    cx,
                                ));
                            let bottom_row = h_flex()
                                .w_full()
                                .gap_4()
                                .items_center()
                                .child(self.compact_field(&layer, DesignField::LineGap, None, cx))
                                .child(h_flex().flex_1().justify_end().child(link_btn));
                            grid.child(top_row).child(bottom_row)
                        } else {
                            let top_row = h_flex()
                                .w_full()
                                .gap_4()
                                .child(self.compact_field(&layer, DesignField::Length, None, cx))
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::VerticalLength,
                                    None,
                                    cx,
                                ));
                            let bottom_row = h_flex()
                                .w_full()
                                .gap_4()
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::LineThickness,
                                    None,
                                    cx,
                                ))
                                .child(self.compact_field(&layer, DesignField::LineGap, None, cx));
                            grid.child(top_row)
                                .child(bottom_row)
                                .child(h_flex().w_full().justify_end().child(link_btn))
                        }
                    }
                    Shape::Dot { .. } => {
                        grid.child(self.compact_field(&layer, DesignField::DotSize, None, cx))
                    }
                    Shape::Ring { .. } => grid
                        .child(
                            h_flex()
                                .w_full()
                                .gap_4()
                                .child(self.compact_field(&layer, DesignField::RingGap, None, cx))
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::RingThickness,
                                    None,
                                    cx,
                                )),
                        )
                        .child(self.compact_field(&layer, DesignField::RingSplit, None, cx)),
                    Shape::Brackets { .. } => grid
                        .child(
                            h_flex()
                                .w_full()
                                .gap_4()
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::BracketGap,
                                    None,
                                    cx,
                                ))
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::BracketLength,
                                    None,
                                    cx,
                                )),
                        )
                        .child(self.compact_field(&layer, DesignField::BracketThickness, None, cx)),
                    Shape::Chevron { .. } => grid
                        .child(
                            h_flex()
                                .w_full()
                                .gap_4()
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::ChevronLength,
                                    None,
                                    cx,
                                ))
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::ChevronThickness,
                                    None,
                                    cx,
                                )),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .gap_4()
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::ChevronAngle,
                                    None,
                                    cx,
                                ))
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::ChevronGap,
                                    None,
                                    cx,
                                )),
                        ),
                    Shape::Diamond { filled, .. } => grid.child(
                        h_flex()
                            .w_full()
                            .gap_4()
                            .child(self.compact_field(
                                &layer,
                                DesignField::DiamondGap,
                                Some(if filled { "Radius" } else { "Gap" }),
                                cx,
                            ))
                            .when(!filled, |row| {
                                row.child(self.compact_field(
                                    &layer,
                                    DesignField::DiamondThickness,
                                    None,
                                    cx,
                                ))
                            }),
                    ),
                };
                card.child(grid)
            },
            cx,
        );

        let mut cards = vec![geometry_card];

        // Shape-specific options card (for shapes that have toggles/choices)
        if !matches!(layer.shape, Shape::Ring { .. } | Shape::Chevron { .. }) {
            let options_summary: Option<SharedString> = match layer.shape {
                Shape::Lines { arms, pointed, .. } => {
                    let count = [arms.top, arms.right, arms.bottom, arms.left]
                        .into_iter()
                        .filter(|&b| b)
                        .count();
                    Some(
                        format!(
                            "{count} arms · {}",
                            if pointed { "Pointed" } else { "Square" }
                        )
                        .into(),
                    )
                }
                Shape::Dot { round, .. } => Some(if round { "Round" } else { "Square" }.into()),
                Shape::Brackets { closed, .. } => {
                    Some(if closed { "Full square" } else { "Corners" }.into())
                }
                Shape::Diamond { filled, .. } => {
                    Some(if filled { "Filled" } else { "Hollow" }.into())
                }
                _ => None,
            };
            let options_card = collapsible_card(
                "sec-options",
                "Shape options",
                options_summary,
                ui.section_options_open,
                cx.listener(|this, _, _, cx| {
                    this.edit_ui(cx, |ui| ui.section_options_open = !ui.section_options_open);
                }),
                |card| match layer.shape {
                    Shape::Lines { arms, pointed, .. } => card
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
                        )),
                    Shape::Dot { round, .. } => card.child(row(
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
                    Shape::Brackets { closed, .. } => card.child(row(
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
                    Shape::Diamond { filled, .. } => card.child(row(
                        label(
                            "Filled",
                            Note::Hint("Solid diamond instead of an open frame".into()),
                            cx,
                        ),
                        Switch::new("diamond-filled")
                            .checked(filled)
                            .accessibility_label("Filled diamond")
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.edit_layer(cx, |layer| {
                                    if let Shape::Diamond { filled, .. } = &mut layer.shape {
                                        *filled = on;
                                    }
                                });
                            })),
                        cx,
                    )),
                    _ => card,
                },
                cx,
            );
            cards.push(options_card);
        }

        // Rotation & per-layer offset card
        let rot = effective_rotation(&layer);
        let transform_summary: SharedString =
            if rot == 0 && layer.offset_x == 0 && layer.offset_y == 0 {
                "0° · centered".into()
            } else {
                format!("{rot}° · ({}, {})", layer.offset_x, layer.offset_y).into()
            };
        let quick_angles = [0u16, 45, 90, 180];
        let angle_buttons = ButtonGroup::new("quick-rot")
            .outline()
            .xsmall()
            .children(quick_angles.map(|deg| {
                Button::new(SharedString::from(format!("rot-{deg}")))
                    .label(format!("{deg}°"))
                    .selected(rot == deg)
            }))
            .on_click(cx.listener(move |this, selected: &Vec<usize>, window, cx| {
                if let Some(&deg) = selected.first().and_then(|&ix| quick_angles.get(ix)) {
                    this.edit_layer(cx, |l| set_rotation(l, deg));
                    this.sync_fields(window, cx);
                }
            }));

        let transform_card = collapsible_card(
            "sec-transform",
            "Rotation & Offset",
            Some(transform_summary),
            ui.section_transform_open,
            cx.listener(|this, _, _, cx| {
                this.edit_ui(cx, |ui| {
                    ui.section_transform_open = !ui.section_transform_open;
                });
            }),
            |card| {
                card.child(
                    v_flex()
                        .w_full()
                        .px_3p5()
                        .py_3()
                        .gap_3()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .child(
                            h_flex()
                                .w_full()
                                .gap_4()
                                .items_end()
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::LayerRotation,
                                    None,
                                    cx,
                                ))
                                .child(angle_buttons),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .gap_4()
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::LayerOffsetX,
                                    None,
                                    cx,
                                ))
                                .child(self.compact_field(
                                    &layer,
                                    DesignField::LayerOffsetY,
                                    None,
                                    cx,
                                )),
                        )
                        .child(
                            h_flex().w_full().justify_end().child(
                                Button::new("reset-layer-transform")
                                    .outline()
                                    .xsmall()
                                    .icon(gpui_kit::assets::IconName::RotateCw)
                                    .label("Reset transform")
                                    .disabled(
                                        rot == 0 && layer.offset_x == 0 && layer.offset_y == 0,
                                    )
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.edit_layer(cx, |l| {
                                            set_rotation(l, 0);
                                            l.offset_x = 0;
                                            l.offset_y = 0;
                                        });
                                        this.sync_fields(window, cx);
                                    })),
                            ),
                        ),
                )
            },
            cx,
        );
        cards.push(transform_card);
        cards
    }

    fn render_style_tab(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(layer) = self
            .current_design()
            .and_then(|d| d.layers.get(self.design.selected))
            .cloned()
        else {
            return Vec::new();
        };
        let ui = &self.draft.ui;
        let alpha_pct = (f32::from(layer.alpha) / 2.55).round();

        let swatches = h_flex()
            .gap_1p5()
            .items_center()
            .children(SWATCHES.into_iter().map(|(name, rgb)| {
                let active = layer.color == rgb;
                let border = if active {
                    cx.theme().foreground
                } else {
                    cx.theme().border
                };
                Button::new(SharedString::from(format!("swatch-{name}")))
                    .ghost()
                    .xsmall()
                    .w_5()
                    .h_5()
                    .p_0()
                    .tooltip(name)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_layer(cx, |l| l.color = rgb);
                        this.sync_fields(window, cx);
                    }))
                    .child(
                        div()
                            .size_4()
                            .rounded_full()
                            .border_1()
                            .border_color(border)
                            .bg(to_hsla(rgb)),
                    )
            }));

        let fill_card = collapsible_card(
            "sec-fill",
            "Fill & Opacity",
            Some(format!("{} · {alpha_pct:.0}%", layer.color.hex()).into()),
            ui.section_fill_open,
            cx.listener(|this, _, _, cx| {
                this.edit_ui(cx, |ui| ui.section_fill_open = !ui.section_fill_open);
            }),
            |card| {
                card.child(row(
                    label("Color", Note::None, cx),
                    h_flex().gap_3().items_center().child(swatches).child(
                        ColorPicker::new(&self.design.fill)
                            .small()
                            .accessibility_label("Layer color"),
                    ),
                    cx,
                ))
                .child(self.design_slider_row(&layer, DesignField::Opacity, None, cx))
                .child(row(
                    label(
                        "Crisp pixels",
                        Note::Hint("Turns off anti-aliasing for solid, hard-edged pixels".into()),
                        cx,
                    ),
                    Switch::new("layer-crisp")
                        .checked(layer.crisp)
                        .accessibility_label("Crisp pixels")
                        .on_click(cx.listener(|this, on: &bool, _, cx| {
                            let on = *on;
                            this.edit_layer(cx, |layer| layer.crisp = on);
                        })),
                    cx,
                ))
            },
            cx,
        );

        let outline_on = layer.outline.width > 0;
        let outline_px = f32::from(layer.outline.width) / 2.0;
        let rot = effective_rotation(&layer);
        let half_applies = rot == 0
            && match layer.shape {
                Shape::Lines { pointed, .. } => !pointed,
                Shape::Dot { round, .. } => !round,
                Shape::Brackets { .. } => true,
                Shape::Ring { .. } | Shape::Chevron { .. } | Shape::Diamond { .. } => false,
            };

        let outline_summary: SharedString = if outline_on {
            format!("{outline_px} px").into()
        } else {
            "Off".into()
        };

        let outline_card = collapsible_card(
            "sec-outline",
            "Outline",
            Some(outline_summary),
            ui.section_outline_open,
            cx.listener(|this, _, _, cx| {
                this.edit_ui(cx, |ui| ui.section_outline_open = !ui.section_outline_open);
            }),
            |mut card| {
                card = card.child(self.design_slider_row(
                    &layer,
                    DesignField::OutlineWidth,
                    Some("Outline"),
                    cx,
                ));
                if outline_on {
                    card = card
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
                        card = card.child(row(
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
                card
            },
            cx,
        );

        vec![fill_card, outline_card]
    }

    fn render_placement_tab(&self, crosshair: &Crosshair, cx: &mut Context<Self>) -> Vec<Div> {
        vec![
            self.render_placement_card(crosshair, cx),
            self.render_shadow_card(crosshair, cx),
        ]
    }

    fn design_slider_row(
        &self,
        layer: &Layer,
        field: DesignField,
        a11y_prefix: Option<&str>,
        cx: &Context<Self>,
    ) -> Div {
        let value = field.get(layer).unwrap_or_default();
        let note = match field {
            DesignField::OutlineWidth => Note::Hint("0 turns the outline off".into()),
            _ => Note::None,
        };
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
}

pub(super) fn summary(layers: usize) -> SharedString {
    match layers {
        1 => "Designed · 1 layer".into(),
        n => format!("Designed · {n} layers").into(),
    }
}
