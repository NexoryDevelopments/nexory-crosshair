// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::OnceLock;

use crate::config::Source;
use crate::design::{Arms, Design, Layer, Outline, Rgb, Shape};

pub struct BuiltIn {
    pub id: &'static str,
    pub name: &'static str,
    pub source: Source,
}

pub fn all() -> &'static [BuiltIn] {
    static PRESETS: OnceLock<Vec<BuiltIn>> = OnceLock::new();
    PRESETS.get_or_init(build_all)
}

fn build_all() -> Vec<BuiltIn> {
    let cs = |id, name, code: &str| BuiltIn {
        id,
        name,
        source: Source::CsCode {
            code: code.into(),
            render_height: 0,
        },
    };
    let design = |id, name, layers| BuiltIn {
        id,
        name,
        source: Source::Design(Design { layers }),
    };
    vec![
        cs(
            "classic-green",
            "Classic green",
            "CSGO-hLbCn-69VT6-Bok83-9MOqW-SWzwQ",
        ),
        cs(
            "red-dot-cross",
            "Red dot cross",
            "CSvbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRe",
        ),
        cs(
            "outlined-green",
            "Outlined green",
            "CSGO-WsnnD-eHaMw-QNDf9-oxuDh-ydOUD",
        ),
        design("nexory", "Nexory", nexory()),
        design(
            "dot",
            "Dot",
            vec![layer(
                Shape::Dot {
                    size: 4,
                    round: true,
                },
                WHITE,
            )],
        ),
        design(
            "cyan-t",
            "Cyan T",
            vec![layer(
                lines(
                    6,
                    2,
                    3,
                    Arms {
                        top: false,
                        ..Arms::default()
                    },
                ),
                Rgb([0, 255, 255]),
            )],
        ),
        design(
            "circle-dot",
            "Circle and dot",
            vec![
                layer(
                    Shape::Ring {
                        gap: 10,
                        thickness: 1,
                        split: 0,
                    },
                    WHITE,
                ),
                layer(
                    Shape::Dot {
                        size: 2,
                        round: false,
                    },
                    WHITE,
                ),
            ],
        ),
        design(
            "brackets",
            "Brackets",
            vec![
                layer(
                    Shape::Brackets {
                        gap: 6,
                        length: 4,
                        thickness: 1,
                        closed: false,
                    },
                    YELLOW,
                ),
                layer(
                    Shape::Dot {
                        size: 2,
                        round: false,
                    },
                    YELLOW,
                ),
            ],
        ),
    ]
}

pub fn get(id: &str) -> Option<&'static BuiltIn> {
    all().iter().find(|p| p.id == id)
}

pub fn replacing_legacy_default(name: &str, source: &Source) -> Option<&'static str> {
    let id = match name {
        "CS2 classic static (green)" => "classic-green",
        "CS2 red dot cross" => "red-dot-cross",
        "CS:GO outlined green" => "outlined-green",
        _ => return None,
    };
    get(id)
        .filter(|preset| preset.source == *source)
        .map(|p| p.id)
}

const WHITE: Rgb = Rgb([255, 255, 255]);
const YELLOW: Rgb = Rgb([255, 255, 0]);

fn layer(shape: Shape, color: Rgb) -> Layer {
    Layer {
        shape,
        color,
        alpha: 255,
        outline: Outline {
            width: 2,
            color: Rgb([0, 0, 0]),
            alpha: 200,
            half: false,
        },
        visible: true,
        offset_x: 0,
        offset_y: 0,
        rotation: 0,
        crisp: false,
    }
}

fn lines(length: u8, thickness: u8, gap: i8, arms: Arms) -> Shape {
    Shape::Lines {
        length,
        vertical_length: length,
        thickness,
        gap,
        arms,
        pointed: false,
        diagonal: false,
    }
}

fn nexory() -> Vec<Layer> {
    let light = Rgb([247, 246, 243]);
    let mut lines = layer(lines(15, 1, 3, Arms::default()), light);
    lines.alpha = 230;
    vec![
        layer(
            Shape::Ring {
                gap: 15,
                thickness: 1,
                split: 5,
            },
            light,
        ),
        layer(
            Shape::Ring {
                gap: 8,
                thickness: 2,
                split: 0,
            },
            light,
        ),
        lines,
        layer(
            Shape::Dot {
                size: 2,
                round: true,
            },
            light,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Crosshair, Placement};
    use crate::render;

    #[test]
    fn ids_are_unique_and_every_preset_renders() {
        let all = all();
        for (i, preset) in all.iter().enumerate() {
            assert!(
                all[..i].iter().all(|p| p.id != preset.id),
                "duplicate id {}",
                preset.id
            );
            let crosshair = Crosshair {
                id: 0,
                name: preset.name.into(),
                placement: Placement::default(),
                source: preset.source.clone(),
            };
            let content = render::load_content(&crosshair, 1080).unwrap();
            let f = content.frame();
            assert!(f.width > 1, "{} draws something", preset.id);
            if preset.id != "cyan-t" {
                let (mut wx, mut wy, mut total) = (0.0f64, 0.0f64, 0.0f64);
                for y in 0..f.height {
                    for x in 0..f.width {
                        let a = f64::from(f.bgra[((y * f.width + x) * 4 + 3) as usize]);
                        if a > 0.0 {
                            wx += f64::from(x) * a;
                            wy += f64::from(y) * a;
                            total += a;
                        }
                    }
                }
                let expected_x = f64::from(f.width - 1) / 2.0;
                let expected_y = f64::from(f.height - 1) / 2.0;
                assert!(
                    (wx / total - expected_x).abs() < 0.05
                        && (wy / total - expected_y).abs() < 0.05,
                    "preset {} is off-center: ({:.3}, {:.3}) vs ({expected_x:.3}, {expected_y:.3})",
                    preset.id,
                    wx / total,
                    wy / total,
                );
            }
        }
    }

    #[test]
    fn legacy_defaults_map_to_presets() {
        let classic = get("classic-green").unwrap();
        assert_eq!(
            replacing_legacy_default("CS2 classic static (green)", &classic.source),
            Some("classic-green")
        );
        let changed = Source::CsCode {
            code: "CSvbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRe".into(),
            render_height: 0,
        };
        assert_eq!(
            replacing_legacy_default("CS2 classic static (green)", &changed),
            None
        );
    }
}
