// SPDX-License-Identifier: GPL-3.0-or-later

use anyhow::{Result, anyhow, bail};
use resvg::tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};
use serde::{Deserialize, Serialize};

use crate::cs_code::{Geometry, Shape as CsShape};
use crate::render::{Canvas, MAX_DIM};

pub const MAX_LAYERS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Design {
    pub layers: Vec<Layer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    #[serde(flatten)]
    pub shape: Shape,
    pub color: Rgb,
    pub alpha: u8,
    pub outline: Outline,
    pub visible: bool,
    #[serde(default)]
    pub offset_x: i8,
    #[serde(default)]
    pub offset_y: i8,
    #[serde(default)]
    pub rotation: u16,
    #[serde(default)]
    pub crisp: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shape {
    Lines {
        length: u8,
        vertical_length: u8,
        thickness: u8,
        gap: i8,
        #[serde(default)]
        arms: Arms,
        #[serde(default)]
        pointed: bool,
        #[serde(default)]
        diagonal: bool,
    },
    Dot {
        size: u8,
        #[serde(default)]
        round: bool,
    },
    Ring {
        gap: u8,
        thickness: u8,
        #[serde(default)]
        split: u8,
    },
    Brackets {
        gap: u8,
        length: u8,
        thickness: u8,
        #[serde(default)]
        closed: bool,
    },
    Chevron {
        length: u8,
        thickness: u8,
        #[serde(default = "default_chevron_angle")]
        angle: u8,
        #[serde(default)]
        gap: i8,
    },
    Diamond {
        gap: u8,
        thickness: u8,
        #[serde(default)]
        filled: bool,
    },
}

fn default_chevron_angle() -> u8 {
    90
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arms {
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
    pub left: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outline {
    // Half-pixel units (2 = 1 px, 0 = off).
    pub width: u8,
    pub color: Rgb,
    pub alpha: u8,
    pub half: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb(pub [u8; 3]);

pub const MAX_SIZE: u8 = 200;
pub const MAX_OUTLINE: u8 = 12;
pub const MAX_LAYER_OFFSET: i8 = 64;
pub const MIN_CHEVRON_ANGLE: u8 = 30;
pub const MAX_CHEVRON_ANGLE: u8 = 150;

impl Default for Arms {
    fn default() -> Self {
        Self {
            top: true,
            right: true,
            bottom: true,
            left: true,
        }
    }
}

impl Default for Outline {
    fn default() -> Self {
        Self {
            width: 2,
            color: Rgb([0, 0, 0]),
            alpha: 255,
            half: false,
        }
    }
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            shape: Shape::Lines {
                length: 6,
                vertical_length: 6,
                thickness: 2,
                gap: 3,
                arms: Arms::default(),
                pointed: false,
                diagonal: false,
            },
            color: Rgb([0, 255, 0]),
            alpha: 255,
            outline: Outline::default(),
            visible: true,
            offset_x: 0,
            offset_y: 0,
            rotation: 0,
            crisp: false,
        }
    }
}

impl Default for Design {
    fn default() -> Self {
        Self {
            layers: vec![Layer::default()],
        }
    }
}

#[cfg(any(feature = "settings-ui", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Lines,
    Dot,
    Ring,
    Brackets,
    Chevron,
    Diamond,
}

#[cfg(any(feature = "settings-ui", test))]
impl ShapeKind {
    pub const ALL: [Self; 6] = [
        Self::Lines,
        Self::Dot,
        Self::Ring,
        Self::Brackets,
        Self::Chevron,
        Self::Diamond,
    ];

    #[cfg(feature = "settings-ui")]
    pub fn label(self) -> &'static str {
        match self {
            Self::Lines => "Lines",
            Self::Dot => "Dot",
            Self::Ring => "Ring",
            Self::Brackets => "Brackets",
            Self::Chevron => "Chevron",
            Self::Diamond => "Diamond",
        }
    }
}

#[cfg(feature = "settings-ui")]
impl Shape {
    pub fn kind(&self) -> ShapeKind {
        match self {
            Self::Lines { .. } => ShapeKind::Lines,
            Self::Dot { .. } => ShapeKind::Dot,
            Self::Ring { .. } => ShapeKind::Ring,
            Self::Brackets { .. } => ShapeKind::Brackets,
            Self::Chevron { .. } => ShapeKind::Chevron,
            Self::Diamond { .. } => ShapeKind::Diamond,
        }
    }
}

#[cfg(any(feature = "settings-ui", test))]
impl Layer {
    pub fn new(kind: ShapeKind) -> Self {
        let shape = match kind {
            ShapeKind::Lines => Self::default().shape,
            ShapeKind::Dot => Shape::Dot {
                size: 2,
                round: false,
            },
            ShapeKind::Ring => Shape::Ring {
                gap: 8,
                thickness: 2,
                split: 0,
            },
            ShapeKind::Brackets => Shape::Brackets {
                gap: 8,
                length: 5,
                thickness: 2,
                closed: false,
            },
            ShapeKind::Chevron => Shape::Chevron {
                length: 8,
                thickness: 2,
                angle: 90,
                gap: 0,
            },
            ShapeKind::Diamond => Shape::Diamond {
                gap: 7,
                thickness: 2,
                filled: false,
            },
        };
        Self {
            shape,
            color: Rgb([0, 255, 0]),
            alpha: 255,
            outline: Outline::default(),
            visible: true,
            offset_x: 0,
            offset_y: 0,
            rotation: 0,
            crisp: false,
        }
    }
}

impl Design {
    pub fn scaled(&self, factor: f32) -> Self {
        if (factor - 1.0).abs() < f32::EPSILON {
            return self.clone();
        }
        let s = |v: u8| ((f32::from(v) * factor).round()).clamp(0.0, f32::from(MAX_SIZE)) as u8;
        let s_nonzero = |v: u8| if v == 0 { 0 } else { s(v).max(1) };
        let si = |v: i8| (f32::from(v) * factor).round().clamp(-64.0, 127.0) as i8;
        let layers = self
            .layers
            .iter()
            .map(|layer| {
                let shape = match layer.shape {
                    Shape::Lines {
                        length,
                        vertical_length,
                        thickness,
                        gap,
                        arms,
                        pointed,
                        diagonal,
                    } => Shape::Lines {
                        length: s(length),
                        vertical_length: s(vertical_length),
                        thickness: s_nonzero(thickness),
                        gap: si(gap),
                        arms,
                        pointed,
                        diagonal,
                    },
                    Shape::Dot { size, round } => Shape::Dot {
                        size: s_nonzero(size),
                        round,
                    },
                    Shape::Ring {
                        gap,
                        thickness,
                        split,
                    } => Shape::Ring {
                        gap: s(gap),
                        thickness: s_nonzero(thickness),
                        split: s(split),
                    },
                    Shape::Brackets {
                        gap,
                        length,
                        thickness,
                        closed,
                    } => Shape::Brackets {
                        gap: s(gap),
                        length: s(length),
                        thickness: s_nonzero(thickness),
                        closed,
                    },
                    Shape::Chevron {
                        length,
                        thickness,
                        angle,
                        gap,
                    } => Shape::Chevron {
                        length: s_nonzero(length),
                        thickness: s_nonzero(thickness),
                        angle,
                        gap: si(gap),
                    },
                    Shape::Diamond {
                        gap,
                        thickness,
                        filled,
                    } => Shape::Diamond {
                        gap: if filled { s_nonzero(gap) } else { s(gap) },
                        thickness: s_nonzero(thickness),
                        filled,
                    },
                };
                let outline = Outline {
                    width: s_nonzero(layer.outline.width).min(MAX_OUTLINE * 2),
                    ..layer.outline
                };
                let scale_offset = |v: i8| {
                    (f32::from(v) * factor)
                        .round()
                        .clamp(-f32::from(MAX_LAYER_OFFSET), f32::from(MAX_LAYER_OFFSET))
                        as i8
                };
                Layer {
                    shape,
                    outline,
                    offset_x: scale_offset(layer.offset_x),
                    offset_y: scale_offset(layer.offset_y),
                    ..layer.clone()
                }
            })
            .collect();
        Self { layers }
    }

    pub fn from_geometry(g: &Geometry) -> Self {
        let size = |v: f32| v.round().clamp(0.0, f32::from(MAX_SIZE)) as u8;
        let t = size(g.thickness);
        let gap = g.gap.round().clamp(-64.0, 127.0) as i8;
        let outline = match g.outline {
            Some(o) if o.width > 0.0 && o.rgba[3] > 0 => Outline {
                width: (o.width * 2.0).round().clamp(1.0, f32::from(MAX_OUTLINE)) as u8,
                color: Rgb([o.rgba[0], o.rgba[1], o.rgba[2]]),
                alpha: o.rgba[3],
                half: o.half,
            },
            _ => Outline {
                width: 0,
                ..Outline::default()
            },
        };
        let layer = |shape| Layer {
            shape,
            color: Rgb([g.rgba[0], g.rgba[1], g.rgba[2]]),
            alpha: g.rgba[3],
            outline,
            visible: true,
            offset_x: 0,
            offset_y: 0,
            rotation: 0,
            crisp: false,
        };
        let mut layers = Vec::new();
        if t > 0 {
            match g.shape {
                CsShape::Cross if g.length > 0.0 => layers.push(layer(Shape::Lines {
                    length: size(g.length),
                    vertical_length: size(g.length),
                    thickness: t,
                    gap,
                    arms: Arms {
                        top: !g.t_style,
                        ..Arms::default()
                    },
                    pointed: false,
                    diagonal: false,
                })),
                CsShape::Circle => layers.push(layer(Shape::Ring {
                    gap: gap.max(0) as u8,
                    thickness: t,
                    split: 0,
                })),
                CsShape::Square | CsShape::Quad => layers.push(layer(Shape::Brackets {
                    gap: gap.max(0) as u8,
                    length: size(g.length),
                    thickness: t,
                    closed: g.shape == CsShape::Square,
                })),
                CsShape::Cross | CsShape::DotOnly => {}
            }
        }
        if g.dot {
            layers.push(layer(Shape::Dot {
                size: t.max(1),
                round: false,
            }));
        }
        Self { layers }
    }

    pub fn sanitize(&mut self) {
        self.layers.truncate(MAX_LAYERS);
        for layer in &mut self.layers {
            layer.outline.width = layer.outline.width.min(MAX_OUTLINE);
            layer.offset_x = layer.offset_x.clamp(-MAX_LAYER_OFFSET, MAX_LAYER_OFFSET);
            layer.offset_y = layer.offset_y.clamp(-MAX_LAYER_OFFSET, MAX_LAYER_OFFSET);
            layer.rotation %= 360;
            let cap = |v: &mut u8| *v = (*v).min(MAX_SIZE);
            match &mut layer.shape {
                Shape::Lines {
                    length,
                    vertical_length,
                    thickness,
                    gap,
                    ..
                } => {
                    cap(length);
                    cap(vertical_length);
                    cap(thickness);
                    *gap = (*gap).max(-64);
                }
                Shape::Dot { size, .. } => cap(size),
                Shape::Ring {
                    gap,
                    thickness,
                    split,
                } => {
                    cap(gap);
                    cap(thickness);
                    cap(split);
                }
                Shape::Brackets {
                    gap,
                    length,
                    thickness,
                    ..
                } => {
                    cap(gap);
                    cap(length);
                    cap(thickness);
                }
                Shape::Chevron {
                    length,
                    thickness,
                    angle,
                    gap,
                } => {
                    cap(length);
                    cap(thickness);
                    *angle = (*angle).clamp(MIN_CHEVRON_ANGLE, MAX_CHEVRON_ANGLE);
                    *gap = (*gap).max(-64);
                }
                Shape::Diamond { gap, thickness, .. } => {
                    cap(gap);
                    cap(thickness);
                }
            }
        }
    }
}

enum Piece {
    Rect([f32; 4]),
    Path(Path),
}

impl Piece {
    fn path(&self) -> Option<Path> {
        match self {
            Self::Rect(r) => Some(PathBuilder::from_rect(rect(*r, 0.0, 0.0)?)),
            Self::Path(p) => Some(p.clone()),
        }
    }

    fn outline(&self, w: f32, half: bool) -> Option<Path> {
        match self {
            Self::Rect(r) if half => Some(PathBuilder::from_rect(rect(*r, 0.0, w)?)),
            Self::Rect(r) => Some(PathBuilder::from_rect(rect(*r, w, w)?)),
            Self::Path(p) => p.stroke(
                &Stroke {
                    width: w * 2.0,
                    line_join: LineJoin::Miter,
                    ..Stroke::default()
                },
                1.0,
            ),
        }
    }
}

fn rect(r: [f32; 4], grow_neg: f32, grow_pos: f32) -> Option<Rect> {
    Rect::from_ltrb(
        r[0] - grow_neg,
        r[1] - grow_neg,
        r[2] + grow_pos,
        r[3] + grow_pos,
    )
}

// Shared centre (0.0 or 0.5) so mixed-parity layers never drift 0.5 px apart.
fn design_origin(layers: &[&Layer]) -> f32 {
    for layer in layers {
        match layer.shape {
            Shape::Lines {
                thickness,
                diagonal: false,
                ..
            } if thickness > 0 => return f32::from(thickness % 2) / 2.0,
            Shape::Dot { size, round: false } if size > 0 => return f32::from(size % 2) / 2.0,
            _ => {}
        }
    }
    for layer in layers {
        let parity = match layer.shape {
            Shape::Lines { thickness, .. }
            | Shape::Ring { thickness, .. }
            | Shape::Brackets { thickness, .. }
            | Shape::Chevron { thickness, .. }
            | Shape::Diamond { thickness, .. }
                if thickness > 0 =>
            {
                Some(thickness % 2)
            }
            Shape::Dot { size, .. } if size > 0 => Some(size % 2),
            _ => None,
        };
        if let Some(p) = parity {
            return f32::from(p) / 2.0;
        }
    }
    0.0
}

fn pieces(shape: &Shape, origin: f32) -> Vec<Piece> {
    match *shape {
        Shape::Lines {
            length,
            vertical_length,
            thickness,
            gap,
            arms,
            pointed,
            diagonal,
        } => {
            if thickness == 0 {
                return Vec::new();
            }
            let (h, v, t, gap) = (
                f32::from(length),
                f32::from(vertical_length),
                f32::from(thickness),
                f32::from(gap),
            );
            let half = t / 2.0;
            let across_neg = origin - half;
            let across_pos = origin + half;
            let inner = gap + half;
            let neg = origin - inner;
            let pos = origin + inner;
            let mut arms_list: Vec<([f32; 4], (i32, i32))> = Vec::new();
            if arms.left && h > 0.0 {
                arms_list.push(([neg - h, across_neg, neg, across_pos], (-1, 0)));
            }
            if arms.right && h > 0.0 {
                arms_list.push(([pos, across_neg, pos + h, across_pos], (1, 0)));
            }
            if arms.top && v > 0.0 {
                arms_list.push(([across_neg, neg - v, across_pos, neg], (0, -1)));
            }
            if arms.bottom && v > 0.0 {
                arms_list.push(([across_neg, pos, across_pos, pos + v], (0, 1)));
            }
            arms_list
                .into_iter()
                .filter_map(|(r, dir)| {
                    if !pointed && !diagonal {
                        return Some(Piece::Rect(r));
                    }
                    let mut path = if pointed {
                        pointed_arm(r, dir)?
                    } else {
                        PathBuilder::from_rect(rect(r, 0.0, 0.0)?)
                    };
                    if diagonal {
                        path = path.transform(Transform::from_rotate_at(45.0, origin, origin))?;
                    }
                    Some(Piece::Path(path))
                })
                .collect()
        }
        Shape::Dot { size, round } => {
            if size == 0 {
                return Vec::new();
            }
            let half = f32::from(size) / 2.0;
            if round {
                PathBuilder::from_circle(origin, origin, half)
                    .map(Piece::Path)
                    .into_iter()
                    .collect()
            } else {
                vec![Piece::Rect([
                    origin - half,
                    origin - half,
                    origin + half,
                    origin + half,
                ])]
            }
        }
        Shape::Ring {
            gap,
            thickness,
            split,
        } => {
            let t = i32::from(thickness);
            if t == 0 {
                return Vec::new();
            }
            let half = t / 2;
            let r = (f32::from(gap) + half as f32 + t as f32 / 2.0).max(t as f32 / 2.0 + 0.5);
            ring(origin, r, t as f32, f32::from(split))
                .map(Piece::Path)
                .into_iter()
                .collect()
        }
        Shape::Brackets {
            gap,
            length,
            thickness,
            closed,
        } => {
            let t = i32::from(thickness);
            if t == 0 {
                return Vec::new();
            }
            let (ni, pi) = if origin > 0.25 {
                let inner = i32::from(gap) + t / 2;
                (inner, inner + 1)
            } else {
                let inner = i32::from(gap) + (t / 2).max(1);
                (inner, inner)
            };
            let (no, po) = (ni + t, pi + t);
            let rects = if closed {
                vec![
                    [-no, -no, po, -ni],
                    [-no, pi, po, po],
                    [-no, -ni, -ni, pi],
                    [pi, -ni, po, pi],
                ]
            } else {
                let a = i32::from(length).max(t);
                vec![
                    [-no, -no, -no + a, -ni],
                    [-no, -no, -ni, -no + a],
                    [po - a, -no, po, -ni],
                    [pi, -no, po, -no + a],
                    [-no, pi, -no + a, po],
                    [-no, po - a, -ni, po],
                    [po - a, pi, po, po],
                    [pi, po - a, po, po],
                ]
            };
            rects
                .into_iter()
                .map(|r| Piece::Rect(r.map(|v| v as f32)))
                .collect()
        }
        Shape::Chevron {
            length,
            thickness,
            angle,
            gap,
        } => {
            if length == 0 || thickness == 0 {
                return Vec::new();
            }
            chevron(
                origin,
                f32::from(length),
                f32::from(thickness),
                f32::from(angle.clamp(MIN_CHEVRON_ANGLE, MAX_CHEVRON_ANGLE)),
                f32::from(gap),
            )
            .map(Piece::Path)
            .into_iter()
            .collect()
        }
        Shape::Diamond {
            gap,
            thickness,
            filled,
        } => diamond(origin, f32::from(gap), f32::from(thickness), filled)
            .map(Piece::Path)
            .into_iter()
            .collect(),
    }
}

fn transform_pieces(pieces: Vec<Piece>, layer: &Layer, origin: f32) -> Vec<Piece> {
    let angle = layer.rotation % 360;
    let (dx, dy) = (f32::from(layer.offset_x), f32::from(layer.offset_y));
    if angle == 0 && layer.offset_x == 0 && layer.offset_y == 0 {
        return pieces;
    }
    let rot = (angle != 0).then(|| Transform::from_rotate_at(f32::from(angle), origin, origin));
    let shift =
        (layer.offset_x != 0 || layer.offset_y != 0).then(|| Transform::from_translate(dx, dy));
    pieces
        .into_iter()
        .filter_map(|piece| {
            if let Some(rot) = rot {
                let mut path = piece.path()?.transform(rot)?;
                if let Some(shift) = shift {
                    path = path.transform(shift)?;
                }
                return Some(Piece::Path(path));
            }
            match piece {
                Piece::Rect([l, t, r, b]) => Some(Piece::Rect([l + dx, t + dy, r + dx, b + dy])),
                Piece::Path(p) => Some(Piece::Path(match shift {
                    Some(shift) => p.transform(shift)?,
                    None => p,
                })),
            }
        })
        .collect()
}

fn chevron(c: f32, length: f32, thickness: f32, angle_deg: f32, gap: f32) -> Option<Path> {
    let half_angle = angle_deg.to_radians() / 2.0;
    let (s, cs) = half_angle.sin_cos();
    let apex_y = c + gap;
    let dx = length * s;
    let dy = length * cs;
    let mut pb = PathBuilder::new();
    pb.move_to(c - dx, apex_y + dy);
    pb.line_to(c, apex_y);
    pb.line_to(c + dx, apex_y + dy);
    pb.finish()?.stroke(
        &Stroke {
            width: thickness,
            line_join: LineJoin::Miter,
            line_cap: LineCap::Butt,
            miter_limit: 6.0,
            ..Stroke::default()
        },
        1.0,
    )
}

fn diamond(c: f32, gap: f32, thickness: f32, filled: bool) -> Option<Path> {
    if filled {
        let r = gap.max(1.0);
        let mut pb = PathBuilder::new();
        pb.move_to(c, c - r);
        pb.line_to(c + r, c);
        pb.line_to(c, c + r);
        pb.line_to(c - r, c);
        pb.close();
        return pb.finish();
    }
    if thickness <= 0.0 {
        return None;
    }
    let r = (gap + thickness / 2.0).max(thickness / 2.0 + 0.5);
    let mut pb = PathBuilder::new();
    pb.move_to(c, c - r);
    pb.line_to(c + r, c);
    pb.line_to(c, c + r);
    pb.line_to(c - r, c);
    pb.close();
    pb.finish()?.stroke(
        &Stroke {
            width: thickness,
            line_join: LineJoin::Miter,
            miter_limit: 4.0,
            ..Stroke::default()
        },
        1.0,
    )
}

fn pointed_arm([l, t, rr, b]: [f32; 4], (dx, dy): (i32, i32)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    if dx != 0 {
        let tip = (b - t).min(rr - l);
        let mid = f32::midpoint(t, b);
        if dx > 0 {
            pb.move_to(l, t);
            pb.line_to(rr - tip, t);
            pb.line_to(rr, mid);
            pb.line_to(rr - tip, b);
            pb.line_to(l, b);
        } else {
            pb.move_to(rr, t);
            pb.line_to(l + tip, t);
            pb.line_to(l, mid);
            pb.line_to(l + tip, b);
            pb.line_to(rr, b);
        }
    } else {
        let tip = (rr - l).min(b - t);
        let mid = f32::midpoint(l, rr);
        if dy > 0 {
            pb.move_to(l, t);
            pb.line_to(l, b - tip);
            pb.line_to(mid, b);
            pb.line_to(rr, b - tip);
            pb.line_to(rr, t);
        } else {
            pb.move_to(l, b);
            pb.line_to(l, t + tip);
            pb.line_to(mid, t);
            pb.line_to(rr, t + tip);
            pb.line_to(rr, b);
        }
    }
    pb.close();
    pb.finish()
}

fn ring(c: f32, radius: f32, width: f32, split: f32) -> Option<Path> {
    let stroke = Stroke {
        width,
        ..Stroke::default()
    };
    if split <= 0.0 {
        return PathBuilder::from_circle(c, c, radius)?.stroke(&stroke, 1.0);
    }
    let half_gap = (split / 2.0 / radius).min(1.0).asin();
    if half_gap >= std::f32::consts::FRAC_PI_4 {
        return None;
    }
    let mut pb = PathBuilder::new();
    for quarter in 0..4 {
        let start = quarter as f32 * std::f32::consts::FRAC_PI_2 + half_gap;
        let end = (quarter + 1) as f32 * std::f32::consts::FRAC_PI_2 - half_gap;
        arc(&mut pb, c, radius, start, end);
    }
    pb.finish()?.stroke(&stroke, 1.0)
}

fn arc(pb: &mut PathBuilder, c: f32, r: f32, a0: f32, a1: f32) {
    let k = 4.0 / 3.0 * ((a1 - a0) / 4.0).tan();
    let (s0, c0) = a0.sin_cos();
    let (s1, c1) = a1.sin_cos();
    pb.move_to(c + r * c0, c + r * s0);
    pb.cubic_to(
        c + r * (c0 - k * s0),
        c + r * (s0 + k * c0),
        c + r * (c1 + k * s1),
        c + r * (s1 - k * c1),
        c + r * c1,
        c + r * s1,
    );
}

fn paint(rgb: Rgb, alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    let [r, g, b] = rgb.0;
    paint.set_color_rgba8(r, g, b, alpha);
    paint.anti_alias = true;
    paint
}

fn coverage(paths: &[Path], size: u32, tf: Transform, anti_alias: bool) -> Result<Mask> {
    let mut mask = Mask::new(size, size).ok_or_else(|| anyhow!("allocating a mask"))?;
    for path in paths {
        mask.fill_path(path, FillRule::Winding, anti_alias, tf);
    }
    Ok(mask)
}

pub fn render(design: &Design) -> Result<Canvas> {
    let visible: Vec<&Layer> = design.layers.iter().filter(|l| l.visible).collect();
    let origin = design_origin(&visible);
    let layers: Vec<(&Layer, Vec<Piece>)> = visible
        .into_iter()
        .map(|l| (l, transform_pieces(pieces(&l.shape, origin), l, origin)))
        .collect();

    let mut extent = 1.0f32;
    for (layer, pieces) in &layers {
        let grow = f32::from(layer.outline.width) / 2.0;
        for piece in pieces {
            if let Some(b) = piece.path().map(|p| p.bounds()) {
                let far = b
                    .left()
                    .abs()
                    .max(b.right().abs())
                    .max(b.top().abs())
                    .max(b.bottom().abs());
                extent = extent.max(far + grow);
            }
        }
    }
    let extent = extent.ceil() as i32 + 2;
    let size = (extent * 2) as u32;
    if size > MAX_DIM {
        bail!("crosshair is {size}px wide; make it smaller or lower the scale");
    }
    let mut pixmap =
        Pixmap::new(size, size).ok_or_else(|| anyhow!("allocating a {size}x{size} canvas"))?;
    let tf = Transform::from_translate(extent as f32, extent as f32);
    let full = Rect::from_xywh(0.0, 0.0, size as f32, size as f32).expect("non-empty canvas");

    let mut outside_bodies = Mask::new(size, size).ok_or_else(|| anyhow!("allocating a mask"))?;
    for (layer, pieces) in &layers {
        let anti_alias = !layer.crisp;
        for path in pieces.iter().filter_map(Piece::path) {
            outside_bodies.fill_path(&path, FillRule::Winding, anti_alias, tf);
        }
    }
    outside_bodies.invert();

    let mut groups: Vec<((Rgb, u8, bool), Vec<Path>)> = Vec::new();
    for (layer, pieces) in &layers {
        let o = layer.outline;
        if o.width == 0 || o.alpha == 0 {
            continue;
        }
        let w = f32::from(o.width) / 2.0;
        let paths = pieces.iter().filter_map(|p| p.outline(w, o.half));
        match groups
            .iter_mut()
            .find(|(key, _)| *key == (o.color, o.alpha, layer.crisp))
        {
            Some((_, group)) => group.extend(paths),
            None => groups.push(((o.color, o.alpha, layer.crisp), paths.collect())),
        }
    }
    for ((color, alpha, crisp), paths) in groups {
        let mut mask = coverage(&paths, size, tf, !crisp)?;
        for (m, keep) in mask.data_mut().iter_mut().zip(outside_bodies.data()) {
            *m = ((u16::from(*m) * u16::from(*keep) + 127) / 255) as u8;
        }
        pixmap.fill_rect(
            full,
            &paint(color, alpha),
            Transform::identity(),
            Some(&mask),
        );
    }

    for (layer, pieces) in &layers {
        if layer.alpha == 0 || pieces.is_empty() {
            continue;
        }
        let paths: Vec<Path> = pieces.iter().filter_map(Piece::path).collect();
        let mask = coverage(&paths, size, tf, !layer.crisp)?;
        pixmap.fill_rect(
            full,
            &paint(layer.color, layer.alpha),
            Transform::identity(),
            Some(&mask),
        );
    }

    Ok(Canvas {
        pixmap,
        anchor: (extent, extent),
    })
}

impl Rgb {
    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        Some(Self([byte(0)?, byte(2)?, byte(4)?]))
    }
}

impl Default for Rgb {
    fn default() -> Self {
        Self([255, 255, 255])
    }
}

impl Serialize for Rgb {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("{text:?} is not a #RRGGBB colour")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Shadow;
    use crate::render::{Frame, finish};

    fn draw(design: &Design) -> Frame {
        finish(render(design).unwrap(), &Shadow::default()).unwrap()
    }

    fn alpha_at(f: &Frame, x: i32, y: i32) -> u8 {
        let (x, y) = (x + f.anchor_x, y + f.anchor_y);
        if x < 0 || y < 0 || x >= f.width as i32 || y >= f.height as i32 {
            return 0;
        }
        f.bgra[((y * f.width as i32 + x) * 4 + 3) as usize]
    }

    fn lines(arms: Arms) -> Layer {
        Layer {
            shape: Shape::Lines {
                length: 4,
                vertical_length: 4,
                thickness: 2,
                gap: 1,
                arms,
                pointed: false,
                diagonal: false,
            },
            outline: Outline {
                width: 0,
                ..Outline::default()
            },
            ..Layer::default()
        }
    }

    #[test]
    fn arms_can_be_switched_off_individually() {
        let f = draw(&Design {
            layers: vec![lines(Arms {
                top: false,
                left: false,
                ..Arms::default()
            })],
        });
        assert_eq!(alpha_at(&f, 3, 0), 255, "right arm");
        assert_eq!(alpha_at(&f, 0, 3), 255, "bottom arm");
        assert_eq!(alpha_at(&f, -3, 0), 0, "left arm is off");
        assert_eq!(alpha_at(&f, 0, -3), 0, "top arm is off");
    }

    #[test]
    fn hidden_and_transparent_layers_draw_nothing() {
        let mut layer = lines(Arms::default());
        layer.visible = false;
        let f = draw(&Design {
            layers: vec![layer],
        });
        assert!(f.bgra.iter().all(|&b| b == 0));
    }

    #[test]
    fn outlines_sit_under_every_body() {
        let mut cross = lines(Arms::default());
        cross.shape = Shape::Lines {
            length: 4,
            vertical_length: 4,
            thickness: 2,
            gap: 0,
            arms: Arms::default(),
            pointed: false,
            diagonal: false,
        };
        let dot = Layer {
            shape: Shape::Dot {
                size: 2,
                round: false,
            },
            color: Rgb([255, 0, 0]),
            ..Layer::default()
        };
        let f = draw(&Design {
            layers: vec![cross, dot],
        });
        let px = |x: i32, y: i32| {
            let i = (((y + f.anchor_y) * f.width as i32 + x + f.anchor_x) * 4) as usize;
            [f.bgra[i], f.bgra[i + 1], f.bgra[i + 2], f.bgra[i + 3]]
        };
        assert_eq!(
            px(2, 0),
            [0, 255, 0, 255],
            "the line next to the dot stays green"
        );
        assert_eq!(px(0, 0), [0, 0, 255, 255], "the dot is red (BGRA)");
    }

    #[test]
    fn every_shape_renders_and_scales() {
        for kind in ShapeKind::ALL {
            let design = Design {
                layers: vec![Layer::new(kind)],
            };
            let small = draw(&design);
            let large = draw(&design.scaled(3.0));
            assert!(small.bgra.iter().any(|&b| b != 0), "{kind:?} draws");
            assert!(large.width > small.width * 2, "{kind:?} scales");
        }
        let mut pointed = Layer::new(ShapeKind::Lines);
        pointed.shape = Shape::Lines {
            length: 8,
            vertical_length: 8,
            thickness: 3,
            gap: 2,
            arms: Arms::default(),
            pointed: true,
            diagonal: true,
        };
        let mut split_ring = Layer::new(ShapeKind::Ring);
        split_ring.shape = Shape::Ring {
            gap: 10,
            thickness: 2,
            split: 6,
        };
        let f = draw(&Design {
            layers: vec![pointed, split_ring],
        });
        assert!(f.bgra.iter().any(|&b| b != 0));
    }

    fn centroid(design: &Design) -> (f64, f64) {
        let f = draw(design);
        let (mut wx, mut wy, mut total) = (0.0f64, 0.0f64, 0.0f64);
        for y in 0..f.height {
            for x in 0..f.width {
                let i = ((y * f.width + x) * 4) as usize;
                let a = f64::from(f.bgra[i + 3]);
                if a > 0.0 {
                    wx += (f64::from(x as i32 - f.anchor_x) + 0.5) * a;
                    wy += (f64::from(y as i32 - f.anchor_y) + 0.5) * a;
                    total += a;
                }
            }
        }
        assert!(total > 0.0, "design drew nothing");
        (wx / total, wy / total)
    }

    #[test]
    fn mixed_parity_layers_share_one_exact_center() {
        let cases: Vec<(&str, Design)> = vec![
            (
                "odd ring + even dot",
                Design {
                    layers: vec![
                        Layer {
                            shape: Shape::Ring {
                                gap: 10,
                                thickness: 1,
                                split: 0,
                            },
                            ..Layer::default()
                        },
                        Layer {
                            shape: Shape::Dot {
                                size: 2,
                                round: false,
                            },
                            ..Layer::default()
                        },
                    ],
                },
            ),
            (
                "odd brackets + even dot",
                Design {
                    layers: vec![
                        Layer {
                            shape: Shape::Brackets {
                                gap: 6,
                                length: 4,
                                thickness: 1,
                                closed: false,
                            },
                            ..Layer::default()
                        },
                        Layer {
                            shape: Shape::Dot {
                                size: 2,
                                round: false,
                            },
                            ..Layer::default()
                        },
                    ],
                },
            ),
            (
                "even lines + odd square dot",
                Design {
                    layers: vec![
                        Layer {
                            shape: Shape::Lines {
                                length: 6,
                                vertical_length: 6,
                                thickness: 2,
                                gap: 3,
                                arms: Arms::default(),
                                pointed: false,
                                diagonal: false,
                            },
                            ..Layer::default()
                        },
                        Layer {
                            shape: Shape::Dot {
                                size: 1,
                                round: false,
                            },
                            ..Layer::default()
                        },
                    ],
                },
            ),
            (
                "odd lines + even square dot",
                Design {
                    layers: vec![
                        Layer {
                            shape: Shape::Lines {
                                length: 6,
                                vertical_length: 6,
                                thickness: 1,
                                gap: 3,
                                arms: Arms::default(),
                                pointed: false,
                                diagonal: false,
                            },
                            ..Layer::default()
                        },
                        Layer {
                            shape: Shape::Dot {
                                size: 2,
                                round: false,
                            },
                            ..Layer::default()
                        },
                    ],
                },
            ),
        ];

        for (name, design) in cases {
            let visible: Vec<&Layer> = design.layers.iter().collect();
            let expected = f64::from(design_origin(&visible));
            let (cx, cy) = centroid(&design);
            assert!(
                (cx - expected).abs() < 0.05 && (cy - expected).abs() < 0.05,
                "{name}: whole design centroid ({cx:.3}, {cy:.3}) != ({expected:.3}, {expected:.3})"
            );
            for (ix, layer) in design.layers.iter().enumerate() {
                let solo = Design {
                    layers: design
                        .layers
                        .iter()
                        .enumerate()
                        .map(|(j, l)| Layer {
                            alpha: if j == ix { l.alpha } else { 0 },
                            outline: if j == ix {
                                l.outline
                            } else {
                                Outline {
                                    width: 0,
                                    ..l.outline
                                }
                            },
                            ..l.clone()
                        })
                        .collect(),
                };
                let (lx, ly) = centroid(&solo);
                assert!(
                    (lx - expected).abs() < 0.05 && (ly - expected).abs() < 0.05,
                    "{name} layer {ix} ({:?}) off-center: ({lx:.3}, {ly:.3}) vs ({expected:.3}, {expected:.3})",
                    layer.shape
                );
            }
        }
    }

    #[test]
    fn colours_round_trip_as_hex() {
        assert_eq!(Rgb::parse("#00ff7F"), Some(Rgb([0, 255, 127])));
        assert_eq!(Rgb([0, 255, 127]).hex(), "#00FF7F");
        assert_eq!(Rgb::parse("#12345"), None);
        let design = Design::default();
        let text = toml::to_string(&design).unwrap();
        assert_eq!(toml::from_str::<Design>(&text).unwrap(), design);
    }

    #[test]
    fn layer_offset_and_rotation_shift_rendered_pixels() {
        let mut dot = Layer::new(ShapeKind::Dot);
        dot.shape = Shape::Dot {
            size: 2,
            round: false,
        };
        dot.outline.width = 0;
        dot.offset_x = 5;
        dot.offset_y = -4;
        let (cx, cy) = centroid(&Design { layers: vec![dot] });
        assert!((cx - 5.0).abs() < 0.2 && (cy - (-4.0)).abs() < 0.2);

        let mut chev = Layer::new(ShapeKind::Chevron);
        chev.rotation = 180;
        let f = draw(&Design { layers: vec![chev] });
        assert!(f.bgra.iter().any(|&b| b != 0));
    }

    #[test]
    fn crisp_mode_disables_partial_alpha_on_diagonals() {
        let mut x = Layer::new(ShapeKind::Lines);
        x.rotation = 45;
        x.outline.width = 0;
        x.crisp = true;
        let f = draw(&Design { layers: vec![x] });
        assert!(f.bgra.iter().any(|&b| b != 0));
        for px in f.bgra.as_chunks::<4>().0 {
            assert!(
                px[3] == 0 || px[3] == 255,
                "expected hard pixel alpha, got {}",
                px[3]
            );
        }
    }
}
