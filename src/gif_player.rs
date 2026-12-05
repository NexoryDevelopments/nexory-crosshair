// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result, bail};
use image::AnimationDecoder;
use image::codecs::gif::GifDecoder;

use crate::config::Shadow;
use crate::render::{self, Canvas, Frame};

const MAX_DECODED_BYTES: usize = 96 * 1024 * 1024;
const MAX_FRAMES: usize = 1000;
const DEFAULT_DELAY_MS: u32 = 100;
const MIN_DELAY_MS: u32 = 20;

pub struct GifPlayer {
    frames: Vec<Frame>,
    delays_ms: Vec<u32>,
    index: usize,
}

impl GifPlayer {
    pub fn load(path: &Path, scale: f32, smooth: bool, shadow: &Shadow) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
        let decoder = GifDecoder::new(BufReader::new(file))
            .with_context(|| format!("reading {}", path.display()))?;

        let mut canvases: Vec<Canvas> = Vec::new();
        let mut delays_ms = Vec::new();
        let mut decoded_bytes = 0usize;
        for frame in decoder.into_frames() {
            let frame = frame.with_context(|| format!("decoding {}", path.display()))?;
            let (num, den) = frame.delay().numer_denom_ms();
            delays_ms.push(normalize_delay(num.checked_div(den).unwrap_or(0)));

            let pixmap =
                render::scale_pixmap(render::rgba_to_pixmap(frame.into_buffer())?, scale, smooth)?;
            let canvas = render::apply_shadow(Canvas::centered(pixmap), shadow)?;
            decoded_bytes += canvas.pixmap.data().len();
            if decoded_bytes > MAX_DECODED_BYTES || canvases.len() >= MAX_FRAMES {
                bail!(
                    "GIF is too large to animate (more than {MAX_FRAMES} frames or {} MB decoded)",
                    MAX_DECODED_BYTES >> 20
                );
            }
            canvases.push(canvas);
        }
        if canvases.is_empty() {
            bail!("{} contains no frames", path.display());
        }

        let mut frames: Vec<Frame> = Vec::with_capacity(canvases.len());
        let mut merged_delays: Vec<u32> = Vec::with_capacity(canvases.len());
        for (frame, delay) in render::crop_union(canvases).into_iter().zip(delays_ms) {
            match frames.last() {
                Some(prev) if prev.bgra == frame.bgra => {
                    *merged_delays.last_mut().expect("parallel vecs") += delay;
                }
                _ => {
                    frames.push(frame);
                    merged_delays.push(delay);
                }
            }
        }
        frames.shrink_to_fit();
        Ok(Self {
            frames,
            delays_ms: merged_delays,
            index: 0,
        })
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn frame(&self) -> &Frame {
        &self.frames[self.index]
    }

    pub fn delay_ms(&self) -> u32 {
        self.delays_ms[self.index]
    }

    pub fn advance(&mut self) -> &Frame {
        self.index = (self.index + 1) % self.frames.len();
        &self.frames[self.index]
    }

    #[cfg(feature = "settings-ui")]
    pub fn frames(&self) -> impl Iterator<Item = (&Frame, u32)> {
        self.frames.iter().zip(self.delays_ms.iter().copied())
    }

    pub fn into_first(mut self) -> Frame {
        self.frames.swap_remove(0)
    }
}

fn normalize_delay(ms: u32) -> u32 {
    if ms <= 10 {
        DEFAULT_DELAY_MS
    } else {
        ms.max(MIN_DELAY_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Rgba, RgbaImage};

    fn write_gif(path: &Path, frames: &[(u8, u32)]) {
        let mut enc = GifEncoder::new(File::create(path).unwrap());
        enc.set_repeat(Repeat::Infinite).unwrap();
        for &(shade, ms) in frames {
            let mut img = RgbaImage::new(8, 8);
            img.put_pixel(4, 4, Rgba([shade, 0, 0, 255]));
            enc.encode_frame(image::Frame::from_parts(
                img,
                0,
                0,
                Delay::from_numer_denom_ms(ms, 1),
            ))
            .unwrap();
        }
    }

    #[test]
    fn decodes_merges_and_cycles() {
        let path = std::env::temp_dir().join(format!("nexory-gif-test-{}.gif", std::process::id()));
        write_gif(&path, &[(255, 50), (255, 50), (100, 0), (20, 70)]);
        let mut gif = GifPlayer::load(&path, 1.0, true, &Shadow::default()).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(gif.len(), 3);
        assert_eq!(gif.delay_ms(), 100);
        assert_eq!((gif.frame().width, gif.frame().height), (1, 1));
        assert_eq!((gif.frame().anchor_x, gif.frame().anchor_y), (0, 0));
        gif.advance();
        assert_eq!(gif.delay_ms(), DEFAULT_DELAY_MS);
        gif.advance();
        assert_eq!(gif.delay_ms(), 70);
        gif.advance();
        assert_eq!(gif.delay_ms(), 100);
    }
}
