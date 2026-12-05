// SPDX-License-Identifier: GPL-3.0-or-later
// Regenerate assets/icon.ico: `cargo run --example render_icons --no-default-features`

use std::path::Path;

use resvg::{tiny_skia, usvg};

const TIERS: [(&str, &[u32]); 4] = [
    ("icon-16.svg", &[16]),
    ("icon-small.svg", &[20, 24, 32]),
    ("icon-medium.svg", &[40, 48, 64]),
    ("icon.svg", &[96, 128, 256]),
];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let preview_dir = root.join("target/icon-preview");
    std::fs::create_dir_all(&preview_dir).expect("preview dir");

    let mut entries: Vec<(u32, Vec<u8>)> = Vec::new();
    for (file, sizes) in TIERS {
        let svg = std::fs::read(root.join("assets/brand").join(file)).expect("brand svg");
        for &size in sizes {
            let png = render_png(&svg, size);
            std::fs::write(preview_dir.join(format!("icon-{size}.png")), &png)
                .expect("write preview");
            entries.push((size, png));
        }
    }
    for (name, size) in [("glyph", 512), ("glyph-16", 16)] {
        let svg = std::fs::read(root.join(format!("assets/brand/{name}.svg"))).expect("glyph svg");
        std::fs::write(
            preview_dir.join(format!("{name}-{size}.png")),
            render_png(&svg, size),
        )
        .expect("write");
    }
    std::fs::write(root.join("assets/icon.ico"), ico(&entries)).expect("write icon.ico");
    println!(
        "wrote assets/icon.ico ({} sizes) and previews in {}",
        entries.len(),
        preview_dir.display()
    );
}

fn render_png(svg: &[u8], size: u32) -> Vec<u8> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).expect("valid svg");
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let scale = size as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut rgba = pixmap.take();
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u16::from(px[3]);
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    let mut png = Vec::new();
    image::RgbaImage::from_raw(size, size, rgba)
        .expect("buffer size")
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("encode png");
    png
}

fn ico(entries: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * entries.len() as u32;
    for (size, png) in entries {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in entries {
        out.extend_from_slice(png);
    }
    out
}
