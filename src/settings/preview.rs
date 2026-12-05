// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::{
    App, Hsla, IntoElement, ObjectFit, ParentElement as _, RenderImage, RenderOnce, SharedString,
    Styled as _, StyledImage as _, Window, div, img, px, rems,
};
use image::{Delay, RgbaImage};

use crate::config::Crosshair;
use crate::render::{self, Frame};

use super::theme::PreviewTokens;

pub const ZOOMS: [u32; 3] = [1, 2, 4];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    Dark,
    Light,
}

#[derive(Clone)]
pub struct PreviewImage {
    image: Arc<RenderImage>,
    width: u32,
    height: u32,
}

impl PreviewImage {
    pub fn render(crosshair: &Crosshair, screen_height: u32, zoom: u32) -> Result<Self, String> {
        let content =
            render::load_content(crosshair, screen_height).map_err(|e| format!("{e:#}"))?;
        let frames = content.frames();
        let (first, _) = frames.first().ok_or("nothing to show")?;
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
        })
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
}

impl Preview {
    pub fn new(image: Result<PreviewImage, SharedString>, backdrop: Backdrop) -> Self {
        Self { image, backdrop }
    }
}

impl RenderOnce for Preview {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = *cx.global::<PreviewTokens>();
        let theme = cx.theme();
        let backdrop: Hsla = match self.backdrop {
            Backdrop::Dark => tokens.dark,
            Backdrop::Light => tokens.light,
        };
        let scale = window.scale_factor();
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
        h_flex()
            .w_full()
            .h(rems(13.))
            .flex_none()
            .justify_center()
            .overflow_hidden()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(backdrop)
            .child(content)
    }
}
