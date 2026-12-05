// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use resvg::tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};
use resvg::usvg;

use crate::config::{Crosshair, Placement, Shadow, Source};
use crate::cs_code::{self, Geometry};
use crate::design::{self, Design};
use crate::gif_player::GifPlayer;

pub const MAX_DIM: u32 = 2048;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub anchor_x: i32,
    pub anchor_y: i32,
    // Premultiplied BGRA, top-down, stride = width * 4.
    pub bgra: Vec<u8>,
}

impl Frame {
    fn empty() -> Self {
        Self {
            width: 1,
            height: 1,
            anchor_x: 0,
            anchor_y: 0,
            bgra: vec![0; 4],
        }
    }
}

pub struct Canvas {
    pub pixmap: Pixmap,
    pub anchor: (i32, i32),
}

impl Canvas {
    pub fn centered(pixmap: Pixmap) -> Self {
        let anchor = ((pixmap.width() / 2) as i32, (pixmap.height() / 2) as i32);
        Self { pixmap, anchor }
    }
}

pub enum Content {
    Static(Frame),
    Animated(GifPlayer),
}

impl Content {
    pub fn frame(&self) -> &Frame {
        match self {
            Self::Static(f) => f,
            Self::Animated(g) => g.frame(),
        }
    }

    #[cfg(feature = "settings-ui")]
    pub fn frames(&self) -> Vec<(&Frame, u32)> {
        match self {
            Self::Static(f) => vec![(f, 0)],
            Self::Animated(g) => g.frames().collect(),
        }
    }
}

pub fn load_content(crosshair: &Crosshair, screen_height: u32) -> Result<Content> {
    let Placement {
        scale,
        smooth,
        ref shadow,
        ..
    } = crosshair.placement;
    match &crosshair.source {
        Source::CsCode {
            code,
            render_height,
        } => {
            let decoded = cs_code::decode(code)?;
            let height = if *render_height > 0 {
                *render_height
            } else {
                screen_height
            };
            let geometry = decoded.geometry(height as f32 * scale);
            Ok(Content::Static(finish(
                render_geometry(&geometry)?,
                shadow,
            )?))
        }
        Source::Design(design) => Ok(Content::Static(finish(
            design::render(&design.scaled(scale))?,
            shadow,
        )?)),
        Source::Image { path } => {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            match ext.as_str() {
                "gif" => {
                    let player = GifPlayer::load(path, scale, smooth, shadow)?;
                    Ok(if player.len() == 1 {
                        Content::Static(player.into_first())
                    } else {
                        Content::Animated(player)
                    })
                }
                "svg" => Ok(Content::Static(finish(
                    Canvas::centered(load_svg(path, scale)?),
                    shadow,
                )?)),
                "png" | "webp" => {
                    let pixmap = scale_pixmap(load_raster(path)?, scale, smooth)?;
                    Ok(Content::Static(finish(Canvas::centered(pixmap), shadow)?))
                }
                other => bail!("unsupported image type {other:?} (use .png, .webp, .svg or .gif)"),
            }
        }
    }
}

pub fn content_key(crosshair: &Crosshair, screen_height: u32) -> String {
    let Placement {
        scale,
        smooth,
        ref shadow,
        ..
    } = crosshair.placement;
    match &crosshair.source {
        Source::CsCode {
            code,
            render_height,
        } => {
            let height = if *render_height > 0 {
                *render_height
            } else {
                screen_height
            };
            format!("cs|{}|{height}|{scale}|{shadow:?}", code.trim())
        }
        Source::Design(design) => format!("design|{design:?}|{scale}|{shadow:?}"),
        Source::Image { path } => {
            let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            format!(
                "img|{}|{mtime:?}|{scale}|{smooth}|{shadow:?}",
                path.display()
            )
        }
    }
}

pub fn render_geometry(g: &Geometry) -> Result<Canvas> {
    design::render(&Design::from_geometry(g))
}

pub fn load_raster(path: &Path) -> Result<Pixmap> {
    let img = image::ImageReader::open(path)
        .with_context(|| format!("opening {}", path.display()))?
        .with_guessed_format()?
        .decode()
        .with_context(|| format!("decoding {}", path.display()))?;
    rgba_to_pixmap(img.into_rgba8())
}

pub fn unpremultiply_pixel(px: &mut [u8; 4]) {
    let a = u16::from(px[3]);
    if a != 0 && a != 255 {
        for c in &mut px[..3] {
            *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
        }
    }
}

pub fn rgba_to_pixmap(img: image::RgbaImage) -> Result<Pixmap> {
    let (w, h) = img.dimensions();
    let mut data = img.into_raw();
    for px in data.as_chunks_mut::<4>().0 {
        let a = u16::from(px[3]);
        if a < 255 {
            for c in &mut px[..3] {
                *c = ((u16::from(*c) * a + 127) / 255) as u8;
            }
        }
    }
    let size = IntSize::from_wh(w, h).ok_or_else(|| anyhow!("image has zero size"))?;
    Pixmap::from_vec(data, size).ok_or_else(|| anyhow!("invalid image buffer"))
}

pub fn scale_pixmap(src: Pixmap, scale: f32, smooth: bool) -> Result<Pixmap> {
    if (scale - 1.0).abs() < f32::EPSILON {
        check_dims(src.width(), src.height())?;
        return Ok(src);
    }
    let w = ((src.width() as f32 * scale).round() as u32).max(1);
    let h = ((src.height() as f32 * scale).round() as u32).max(1);
    check_dims(w, h)?;
    let mut dst = Pixmap::new(w, h).ok_or_else(|| anyhow!("allocating {w}x{h}"))?;
    let paint = PixmapPaint {
        quality: if smooth {
            FilterQuality::Bicubic
        } else {
            FilterQuality::Nearest
        },
        ..PixmapPaint::default()
    };
    let sx = w as f32 / src.width() as f32;
    let sy = h as f32 / src.height() as f32;
    dst.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &paint,
        Transform::from_scale(sx, sy),
        None,
    );
    Ok(dst)
}

pub fn load_svg(path: &Path, scale: f32) -> Result<Pixmap> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default())
        .with_context(|| format!("parsing {}", path.display()))?;
    let size = tree.size();
    let w = ((size.width() * scale).ceil() as u32).max(1);
    let h = ((size.height() * scale).ceil() as u32).max(1);
    check_dims(w, h)?;
    let mut pixmap = Pixmap::new(w, h).ok_or_else(|| anyhow!("allocating {w}x{h}"))?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

fn check_dims(w: u32, h: u32) -> Result<()> {
    if w > MAX_DIM || h > MAX_DIM {
        bail!("image would be {w}x{h}px; the limit is {MAX_DIM}px per side (lower the scale)");
    }
    Ok(())
}

pub fn finish(canvas: Canvas, shadow: &Shadow) -> Result<Frame> {
    Ok(crop_union(vec![apply_shadow(canvas, shadow)?])
        .pop()
        .unwrap_or_else(Frame::empty))
}

pub fn apply_shadow(canvas: Canvas, shadow: &Shadow) -> Result<Canvas> {
    if !shadow.enabled || shadow.opacity <= 0.0 {
        return Ok(canvas);
    }
    let blur = shadow.blur as i32;
    let (dx, dy) = (shadow.offset_x, shadow.offset_y);
    let margin = blur * 2 + dx.abs().max(dy.abs());
    let (width, height) = (canvas.pixmap.width() as i32, canvas.pixmap.height() as i32);
    let (out_w, out_h) = (width + 2 * margin, height + 2 * margin);
    check_dims(out_w as u32, out_h as u32)?;

    let src = canvas.pixmap.data();
    let mut alpha = vec![0u32; (out_w * out_h) as usize];
    for y in 0..height {
        let row = ((y + margin + dy) * out_w + margin + dx) as usize;
        for x in 0..width {
            alpha[row + x as usize] = u32::from(src[((y * width + x) * 4 + 3) as usize]);
        }
    }
    for _ in 0..2 {
        box_blur(&mut alpha, out_w as usize, out_h as usize, blur as usize);
    }

    let mut out = Pixmap::new(out_w as u32, out_h as u32)
        .ok_or_else(|| anyhow!("allocating shadow canvas"))?;
    let dst = out.data_mut();
    let opacity = (shadow.opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
    for (i, &a) in alpha.iter().enumerate() {
        let shadow_alpha = a.min(255) * opacity / 255;
        if shadow_alpha > 0 {
            let px = &mut dst[i * 4..i * 4 + 4];
            for c in 0..3 {
                px[c] = (u32::from(shadow.color[c]) * shadow_alpha / 255) as u8;
            }
            px[3] = shadow_alpha as u8;
        }
    }
    for y in 0..height {
        for x in 0..width {
            let si = ((y * width + x) * 4) as usize;
            let sa = u32::from(src[si + 3]);
            if sa == 0 {
                continue;
            }
            let di = (((y + margin) * out_w + x + margin) * 4) as usize;
            for c in 0..4 {
                dst[di + c] = (u32::from(src[si + c]) + u32::from(dst[di + c]) * (255 - sa) / 255)
                    .min(255) as u8;
            }
        }
    }
    Ok(Canvas {
        pixmap: out,
        anchor: (canvas.anchor.0 + margin, canvas.anchor.1 + margin),
    })
}

fn box_blur(buf: &mut [u32], w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    let div = (2 * r + 1) as u32;
    let mut line = vec![0u32; w.max(h)];
    let mut pass =
        |len: usize, count: usize, idx: &dyn Fn(usize, usize) -> usize, buf: &mut [u32]| {
            for k in 0..count {
                for i in 0..len {
                    line[i] = buf[idx(k, i)];
                }
                let mut sum: u32 = line[..len.min(r + 1)].iter().sum();
                for i in 0..len {
                    buf[idx(k, i)] = sum / div;
                    if i + r + 1 < len {
                        sum += line[i + r + 1];
                    }
                    if i >= r {
                        sum -= line[i - r];
                    }
                }
            }
        };
    pass(w, h, &|row, i| row * w + i, buf);
    pass(h, w, &|col, i| i * w + col, buf);
}

pub fn crop_union(canvases: Vec<Canvas>) -> Vec<Frame> {
    let mut bbox: Option<(u32, u32, u32, u32)> = None;
    for c in &canvases {
        if let Some((x0, y0, x1, y1)) = alpha_bbox(&c.pixmap) {
            bbox = Some(match bbox {
                None => (x0, y0, x1, y1),
                Some(b) => (b.0.min(x0), b.1.min(y0), b.2.max(x1), b.3.max(y1)),
            });
        }
    }
    canvases
        .into_iter()
        .map(|c| {
            let Some((x0, y0, x1, y1)) = bbox else {
                return Frame::empty();
            };
            let (w, h) = (x1 - x0, y1 - y0);
            let stride = c.pixmap.width() as usize * 4;
            let src = c.pixmap.data();
            let mut bgra = Vec::with_capacity((w * h * 4) as usize);
            for y in y0..y1 {
                let start = y as usize * stride + x0 as usize * 4;
                for px in src[start..start + w as usize * 4].as_chunks::<4>().0 {
                    bgra.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                }
            }
            Frame {
                width: w,
                height: h,
                anchor_x: c.anchor.0 - x0 as i32,
                anchor_y: c.anchor.1 - y0 as i32,
                bgra,
            }
        })
        .collect()
}

fn alpha_bbox(pm: &Pixmap) -> Option<(u32, u32, u32, u32)> {
    let (w, h) = (pm.width(), pm.height());
    let data = pm.data();
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..h {
        let row = &data[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
        for (x, px) in row.as_chunks::<4>().0.iter().enumerate() {
            if px[3] != 0 {
                let x = x as u32;
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x1 > 0).then_some((x0, y0, x1, y1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cs_code::{Outline, Shape};

    fn geometry() -> Geometry {
        Geometry {
            shape: Shape::Cross,
            length: 4.0,
            thickness: 2.0,
            gap: 1.0,
            dot: false,
            t_style: false,
            rgba: [0, 255, 0, 255],
            outline: None,
        }
    }

    fn alpha_at(f: &Frame, x: i32, y: i32) -> u8 {
        let (x, y) = (x + f.anchor_x, y + f.anchor_y);
        f.bgra[((y * f.width as i32 + x) * 4 + 3) as usize]
    }

    #[test]
    fn cross_is_pixel_exact_and_cropped() {
        let f = finish(render_geometry(&geometry()).unwrap(), &Shadow::default()).unwrap();
        assert_eq!((f.width, f.height), (12, 12));
        assert_eq!((f.anchor_x, f.anchor_y), (6, 6));
        assert_eq!(alpha_at(&f, -3, 0), 255);
        assert_eq!(alpha_at(&f, 2, -1), 255);
        assert_eq!(alpha_at(&f, 0, 0), 0);
        assert_eq!(alpha_at(&f, 3, 3), 0);
        let i = ((6 * 12 + 2) * 4) as usize;
        assert_eq!(&f.bgra[i..i + 4], &[0, 255, 0, 255]);
    }

    #[test]
    fn t_style_drops_top_arm_and_dot_fills_centre() {
        let g = Geometry {
            t_style: true,
            dot: true,
            ..geometry()
        };
        let f = finish(render_geometry(&g).unwrap(), &Shadow::default()).unwrap();
        assert_eq!(alpha_at(&f, 0, 0), 255);
        assert_eq!(f.anchor_y, 1);
    }

    #[test]
    fn outline_surrounds_but_does_not_cover_body() {
        let g = Geometry {
            outline: Some(Outline {
                width: 1.0,
                rgba: [0, 0, 0, 255],
                half: false,
            }),
            ..geometry()
        };
        let f = finish(render_geometry(&g).unwrap(), &Shadow::default()).unwrap();
        assert_eq!((f.width, f.height), (14, 14));
        let at = |x: i32, y: i32| {
            let i = (((y + f.anchor_y) * f.width as i32 + x + f.anchor_x) * 4) as usize;
            [f.bgra[i], f.bgra[i + 1], f.bgra[i + 2], f.bgra[i + 3]]
        };
        assert_eq!(at(3, 0), [0, 255, 0, 255]);
        assert_eq!(at(3, 1), [0, 0, 0, 255]);
    }

    #[test]
    fn shadow_grows_canvas_and_stays_under_body() {
        let s = Shadow {
            enabled: true,
            offset_x: 2,
            offset_y: 2,
            blur: 0,
            opacity: 1.0,
            color: [0, 0, 0],
        };
        let plain = finish(render_geometry(&geometry()).unwrap(), &Shadow::default()).unwrap();
        let shadowed = finish(render_geometry(&geometry()).unwrap(), &s).unwrap();
        assert_eq!(
            (shadowed.width, shadowed.height),
            (plain.width + 2, plain.height + 2)
        );
        assert_eq!(shadowed.anchor_x, plain.anchor_x);
        let i =
            (((shadowed.anchor_y) * shadowed.width as i32 + shadowed.anchor_x + 3) * 4) as usize;
        assert_eq!(&shadowed.bgra[i..i + 4], &[0, 255, 0, 255]);
    }
}
