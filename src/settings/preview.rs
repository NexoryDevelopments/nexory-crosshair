// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::{
    App, Bounds, Hsla, IntoElement, ObjectFit, ParentElement as _, RenderImage, RenderOnce,
    SharedString, Styled as _, StyledImage as _, Window, canvas, div, fill, img, point, px, rems,
    size,
};
use image::{Delay, RgbaImage};

use crate::config::Crosshair;
use crate::render::{self, Frame};

use super::theme::PreviewTokens;

pub const ZOOMS: [u32; 4] = [1, 2, 4, 8];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    Dark,
    Mid,
    Light,
    Grid,
}

impl Backdrop {
    pub const ALL: [Self; 4] = [Self::Dark, Self::Mid, Self::Light, Self::Grid];

    pub fn from_config(name: &str) -> Self {
        match name {
            "mid" => Self::Mid,
            "light" => Self::Light,
            "grid" => Self::Grid,
            _ => Self::Dark,
        }
    }

    pub fn as_config(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Mid => "mid",
            Self::Light => "light",
            Self::Grid => "grid",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Mid => "Mid",
            Self::Light => "Light",
            Self::Grid => "Grid",
        }
    }
}

#[derive(Clone)]
pub struct PreviewImage {
    image: Arc<RenderImage>,
    width: u32,
    height: u32,
    source_width: u32,
    source_height: u32,
}

impl PreviewImage {
    pub fn render(crosshair: &Crosshair, screen_height: u32, zoom: u32) -> Result<Self, String> {
        let content =
            render::load_content(crosshair, screen_height).map_err(|e| format!("{e:#}"))?;
        let frames = content.frames();
        let (first, _) = frames.first().ok_or("nothing to show")?;
        let (source_width, source_height) = (first.width, first.height);
        let (width, height) = (first.width * zoom, first.height * zoom);
        let frames: Vec<image::Frame> = frames
            .iter()
            .filter_map(|(frame, delay_ms)| {
                let pixels = RgbaImage::from_raw(width, height, magnified(frame, zoom))?;
                Some(image::Frame::from_parts(
                    pixels,
                    0,
                    0,
                    Delay::from_numer_denom_ms(*delay_ms, 1),
                ))
            })
            .collect();
        Ok(Self {
            image: Arc::new(RenderImage::new(frames)),
            width,
            height,
            source_width,
            source_height,
        })
    }

    pub fn source_dimensions(&self) -> (u32, u32) {
        (self.source_width, self.source_height)
    }
}

fn magnified(frame: &Frame, zoom: u32) -> Vec<u8> {
    let (w, h, zoom) = (frame.width as usize, frame.height as usize, zoom as usize);
    let mut out = Vec::with_capacity(w * h * zoom * zoom * 4);
    let mut row = Vec::with_capacity(w * zoom * 4);
    for y in 0..h {
        row.clear();
        for px in frame.bgra[y * w * 4..(y + 1) * w * 4].as_chunks::<4>().0 {
            let mut px = *px;
            render::unpremultiply_pixel(&mut px);
            for _ in 0..zoom {
                row.extend_from_slice(&px);
            }
        }
        for _ in 0..zoom {
            out.extend_from_slice(&row);
        }
    }
    out
}

#[derive(IntoElement)]
pub struct Preview {
    image: Result<PreviewImage, SharedString>,
    backdrop: Backdrop,
    zoom: u32,
}

impl Preview {
    pub fn new(image: Result<PreviewImage, SharedString>, backdrop: Backdrop, zoom: u32) -> Self {
        Self {
            image,
            backdrop,
            zoom,
        }
    }
}

impl RenderOnce for Preview {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = *cx.global::<PreviewTokens>();
        let theme = cx.theme();
        let backdrop_color: Hsla = match self.backdrop {
            Backdrop::Dark => tokens.dark,
            Backdrop::Mid => tokens.mid,
            Backdrop::Light => tokens.light,
            Backdrop::Grid => tokens.grid_bg,
        };
        let scale = window.scale_factor();
        let zoom = self.zoom;
        let show_grid = self.backdrop == Backdrop::Grid;

        let content = match &self.image {
            Ok(preview) => img(preview.image.clone())
                .w(px(preview.width as f32 / scale))
                .h(px(preview.height as f32 / scale))
                .object_fit(ObjectFit::Fill)
                .into_any_element(),
            Err(error) => div()
                .p_4()
                .text_xs()
                .text_center()
                .text_color(theme.danger)
                .child(error.clone())
                .into_any_element(),
        };

        let grid_layer = show_grid.then(|| {
            let line_color = tokens.grid_line;
            let axis_color = tokens.grid_axis;
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let step = (f32::from(zoom as u16) * 4.0).clamp(12.0, 32.0);
                    let cx_pos = bounds.center().x;
                    let cy_pos = bounds.center().y;
                    let line_w = px(1.0);

                    let mut offset = step;
                    while cx_pos - px(offset) >= bounds.left()
                        || cx_pos + px(offset) <= bounds.right()
                    {
                        for x in [cx_pos - px(offset), cx_pos + px(offset)] {
                            if x >= bounds.left() && x <= bounds.right() {
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(x, bounds.top()),
                                        size(line_w, bounds.size.height),
                                    ),
                                    line_color,
                                ));
                            }
                        }
                        offset += step;
                    }
                    let mut offset = step;
                    while cy_pos - px(offset) >= bounds.top()
                        || cy_pos + px(offset) <= bounds.bottom()
                    {
                        for y in [cy_pos - px(offset), cy_pos + px(offset)] {
                            if y >= bounds.top() && y <= bounds.bottom() {
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(bounds.left(), y),
                                        size(bounds.size.width, line_w),
                                    ),
                                    line_color,
                                ));
                            }
                        }
                        offset += step;
                    }
                    window.paint_quad(fill(
                        Bounds::new(
                            point(cx_pos, bounds.top()),
                            size(line_w, bounds.size.height),
                        ),
                        axis_color,
                    ));
                    window.paint_quad(fill(
                        Bounds::new(
                            point(bounds.left(), cy_pos),
                            size(bounds.size.width, line_w),
                        ),
                        axis_color,
                    ));
                },
            )
            .absolute()
            .inset_0()
            .size_full()
        });

        h_flex()
            .relative()
            .w_full()
            .h(rems(13.0))
            .flex_none()
            .justify_center()
            .items_center()
            .overflow_hidden()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(backdrop_color)
            .children(grid_layer)
            .child(content)
    }
}
