// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use crate::base57;
use crate::design::{Arms, Design, Layer, MAX_LAYERS, MAX_OUTLINE, MAX_SIZE, Outline, Rgb, Shape};

pub const PREFIX: &str = "NEXORY-";
const VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareCodeError {
    Malformed,
    Corrupted,
    UnsupportedVersion(u8),
    Invalid,
    Empty,
}

impl fmt::Display for ShareCodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Malformed => "not a Nexory code (expected NEXORY- followed by the code)",
            Self::Corrupted => "the code is damaged or incomplete; copy it again",
            Self::UnsupportedVersion(_) => {
                "the code was made by a newer Nexory Crosshair; update to use it"
            }
            Self::Invalid => "the code doesn't describe a valid crosshair",
            Self::Empty => "the crosshair has no visible layers to share",
        })
    }
}

impl std::error::Error for ShareCodeError {}

pub fn is_share_code(text: &str) -> bool {
    text.trim()
        .get(..PREFIX.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(PREFIX))
}

pub fn encode(design: &Design) -> Result<String, ShareCodeError> {
    let layers: Vec<Layer> = canonical_layers(design);
    if layers.is_empty() {
        return Err(ShareCodeError::Empty);
    }
    let mut bytes = vec![VERSION, layers.len() as u8];
    for layer in &layers {
        encode_layer(layer, &mut bytes);
    }
    bytes.extend_from_slice(&crc16(&bytes).to_be_bytes());
    Ok(format!("{PREFIX}{}", base57::encode(&bytes)))
}

pub fn decode(text: &str) -> Result<Design, ShareCodeError> {
    let text = text.trim().trim_matches(|c| c == '"' || c == '\'');
    if !is_share_code(text) {
        return Err(ShareCodeError::Malformed);
    }
    let body = &text.as_bytes()[PREFIX.len()..];
    let bytes = base57::decode(body).map_err(|_| ShareCodeError::Malformed)?;
    let (payload, checksum) = bytes
        .split_last_chunk::<2>()
        .ok_or(ShareCodeError::Corrupted)?;
    if crc16(payload) != u16::from_be_bytes(*checksum) {
        return Err(ShareCodeError::Corrupted);
    }
    let mut reader = Reader(payload);
    let version = reader.u8()?;
    if version != VERSION {
        return Err(ShareCodeError::UnsupportedVersion(version));
    }
    let count = usize::from(reader.u8()?);
    if count == 0 || count > MAX_LAYERS {
        return Err(ShareCodeError::Invalid);
    }
    let layers = (0..count)
        .map(|_| decode_layer(&mut reader))
        .collect::<Result<Vec<_>, _>>()?;
    if !reader.0.is_empty() {
        return Err(ShareCodeError::Invalid);
    }
    let design = Design { layers };
    if canonical_layers(&design) != design.layers {
        return Err(ShareCodeError::Invalid);
    }
    Ok(design)
}

fn canonical_layers(design: &Design) -> Vec<Layer> {
    design
        .layers
        .iter()
        .filter(|l| l.visible)
        .map(|layer| {
            let mut layer = layer.clone();
            if layer.outline.width == 0 || layer.outline.alpha == 0 {
                layer.outline = Outline {
                    width: 0,
                    color: Rgb([0, 0, 0]),
                    alpha: 0,
                    half: false,
                };
            }
            if layer.alpha == 0 {
                layer.color = Rgb([0, 0, 0]);
            }
            layer
        })
        .filter(|l| l.alpha != 0 || l.outline.width != 0)
        .take(MAX_LAYERS)
        .collect()
}

// Wire IDs and flag bits; never renumber.
const LINES: u8 = 0;
const DOT: u8 = 1;
const RING: u8 = 2;
const BRACKETS: u8 = 3;

const OUTLINE_HALF: u8 = 1 << 0;
const ARM_TOP: u8 = 1 << 1;
const ARM_RIGHT: u8 = 1 << 2;
const ARM_BOTTOM: u8 = 1 << 3;
const ARM_LEFT: u8 = 1 << 4;
const POINTED: u8 = 1 << 5;
const DIAGONAL: u8 = 1 << 6;
const ROUND: u8 = 1 << 1;
const CLOSED: u8 = 1 << 1;

fn encode_layer(layer: &Layer, out: &mut Vec<u8>) {
    let half = if layer.outline.half { OUTLINE_HALF } else { 0 };
    let (kind, flags, sizes): (u8, u8, Vec<u8>) = match layer.shape {
        Shape::Lines {
            length,
            vertical_length,
            thickness,
            gap,
            arms,
            pointed,
            diagonal,
        } => {
            let bit = |on: bool, flag: u8| if on { flag } else { 0 };
            let flags = bit(arms.top, ARM_TOP)
                | bit(arms.right, ARM_RIGHT)
                | bit(arms.bottom, ARM_BOTTOM)
                | bit(arms.left, ARM_LEFT)
                | bit(pointed, POINTED)
                | bit(diagonal, DIAGONAL);
            (
                LINES,
                flags,
                vec![length, vertical_length, thickness, gap as u8],
            )
        }
        Shape::Dot { size, round } => (DOT, if round { ROUND } else { 0 }, vec![size]),
        Shape::Ring {
            gap,
            thickness,
            split,
        } => (RING, 0, vec![gap, thickness, split]),
        Shape::Brackets {
            gap,
            length,
            thickness,
            closed,
        } => (
            BRACKETS,
            if closed { CLOSED } else { 0 },
            vec![gap, length, thickness],
        ),
    };
    out.extend_from_slice(&[kind, flags | half]);
    out.extend_from_slice(&layer.color.0);
    out.push(layer.alpha);
    out.push(layer.outline.width);
    out.extend_from_slice(&layer.outline.color.0);
    out.push(layer.outline.alpha);
    out.extend_from_slice(&sizes);
}

fn decode_layer(r: &mut Reader<'_>) -> Result<Layer, ShareCodeError> {
    let kind = r.u8()?;
    let flags = r.u8()?;
    let color = Rgb(r.rgb()?);
    let alpha = r.u8()?;
    let outline = Outline {
        width: r.u8()?,
        color: Rgb(r.rgb()?),
        alpha: r.u8()?,
        half: flags & OUTLINE_HALF != 0,
    };
    let size = |v: u8| {
        if v <= MAX_SIZE {
            Ok(v)
        } else {
            Err(ShareCodeError::Invalid)
        }
    };
    let (shape, allowed) = match kind {
        LINES => {
            let shape = Shape::Lines {
                length: size(r.u8()?)?,
                vertical_length: size(r.u8()?)?,
                thickness: size(r.u8()?)?,
                gap: r.u8()? as i8,
                arms: Arms {
                    top: flags & ARM_TOP != 0,
                    right: flags & ARM_RIGHT != 0,
                    bottom: flags & ARM_BOTTOM != 0,
                    left: flags & ARM_LEFT != 0,
                },
                pointed: flags & POINTED != 0,
                diagonal: flags & DIAGONAL != 0,
            };
            (
                shape,
                ARM_TOP | ARM_RIGHT | ARM_BOTTOM | ARM_LEFT | POINTED | DIAGONAL,
            )
        }
        DOT => (
            Shape::Dot {
                size: size(r.u8()?)?,
                round: flags & ROUND != 0,
            },
            ROUND,
        ),
        RING => (
            Shape::Ring {
                gap: size(r.u8()?)?,
                thickness: size(r.u8()?)?,
                split: size(r.u8()?)?,
            },
            0,
        ),
        BRACKETS => (
            Shape::Brackets {
                gap: size(r.u8()?)?,
                length: size(r.u8()?)?,
                thickness: size(r.u8()?)?,
                closed: flags & CLOSED != 0,
            },
            CLOSED,
        ),
        _ => return Err(ShareCodeError::Invalid),
    };
    if flags & !(allowed | OUTLINE_HALF) != 0 || outline.width > MAX_OUTLINE {
        return Err(ShareCodeError::Invalid);
    }
    if let Shape::Lines { gap, .. } = shape
        && gap < -64
    {
        return Err(ShareCodeError::Invalid);
    }
    Ok(Layer {
        shape,
        color,
        alpha,
        outline,
        visible: true,
    })
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn u8(&mut self) -> Result<u8, ShareCodeError> {
        let (&first, rest) = self.0.split_first().ok_or(ShareCodeError::Invalid)?;
        self.0 = rest;
        Ok(first)
    }

    fn rgb(&mut self) -> Result<[u8; 3], ShareCodeError> {
        Ok([self.u8()?, self.u8()?, self.u8()?])
    }
}

// CRC-16/CCITT-FALSE
fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::ShapeKind;

    fn sample() -> Design {
        let mut ring = Layer::new(ShapeKind::Ring);
        ring.shape = Shape::Ring {
            gap: 9,
            thickness: 2,
            split: 4,
        };
        ring.color = Rgb([0, 200, 255]);
        let mut lines = Layer::new(ShapeKind::Lines);
        lines.shape = Shape::Lines {
            length: 7,
            vertical_length: 5,
            thickness: 3,
            gap: -2,
            arms: Arms {
                top: false,
                ..Arms::default()
            },
            pointed: true,
            diagonal: false,
        };
        lines.outline.half = true;
        let mut dot = Layer::new(ShapeKind::Dot);
        dot.shape = Shape::Dot {
            size: 3,
            round: true,
        };
        dot.alpha = 128;
        Design {
            layers: vec![ring, lines, dot],
        }
    }

    #[test]
    fn crc_matches_the_reference_check_value() {
        assert_eq!(crc16(b"123456789"), 0x29B1);
    }

    #[test]
    fn codes_round_trip_and_are_stable() {
        let design = sample();
        let code = encode(&design).unwrap();
        assert!(code.starts_with(PREFIX));
        assert_eq!(decode(&code).unwrap(), design);
        assert_eq!(
            encode(&decode(&code).unwrap()).unwrap(),
            code,
            "same design, same code"
        );
        assert_eq!(
            decode(&code.replacen(PREFIX, "nexory-", 1)).unwrap(),
            design,
            "prefix is case-insensitive"
        );
    }

    #[test]
    fn different_designs_give_different_codes() {
        let a = sample();
        let mut b = sample();
        if let Shape::Ring { split, .. } = &mut b.layers[0].shape {
            *split += 1;
        }
        let mut c = sample();
        c.layers.swap(0, 2);
        let codes = [a, b, c].map(|d| encode(&d).unwrap());
        assert_ne!(codes[0], codes[1]);
        assert_ne!(codes[0], codes[2]);
        assert_ne!(codes[1], codes[2]);
    }

    #[test]
    fn invisible_differences_share_one_code() {
        let mut a = sample();
        a.layers[1].outline.width = 0;
        let mut b = a.clone();
        b.layers[1].outline.color = Rgb([255, 0, 255]);
        b.layers.push(Layer {
            visible: false,
            ..Layer::new(ShapeKind::Brackets)
        });
        assert_eq!(encode(&a).unwrap(), encode(&b).unwrap());
    }

    #[test]
    fn every_typo_in_a_code_is_caught() {
        let code = encode(&sample()).unwrap();
        let body = &code[PREFIX.len()..];
        let alphabet = "ABCDEFGHJKLMNOPQRSTUVWXYZabcdefhijkmnopqrstuvwxyz23456789";
        for (i, original) in body.char_indices() {
            for replacement in alphabet.chars().filter(|&c| c != original) {
                let mut typo = body.to_owned();
                typo.replace_range(i..=i, &replacement.to_string());
                let decoded = decode(&format!("{PREFIX}{typo}"));
                assert!(
                    decoded.is_err(),
                    "typo at {i} ({original}->{replacement}) decoded"
                );
            }
        }
        assert_eq!(
            decode(&code[..code.len() - 3]).unwrap_err(),
            ShareCodeError::Corrupted
        );
    }

    #[test]
    fn rejects_foreign_and_empty_input() {
        assert_eq!(
            decode("CSGO-hLbCn-69VT6-Bok83-9MOqW-SWzwQ"),
            Err(ShareCodeError::Malformed)
        );
        assert_eq!(decode("NEXORY-0O1l"), Err(ShareCodeError::Malformed));
        assert!(decode("NEXORY-").is_err());
        let hidden = Design {
            layers: vec![Layer {
                visible: false,
                ..Layer::default()
            }],
        };
        assert_eq!(encode(&hidden), Err(ShareCodeError::Empty));
    }

    #[test]
    fn random_designs_round_trip() {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % u64::from(n)) as u8
        };
        for _ in 0..500 {
            let count = 1 + next(MAX_LAYERS as u32) as usize;
            let layers = (0..count)
                .map(|_| {
                    let mut layer = Layer::new(ShapeKind::ALL[usize::from(next(4))]);
                    layer.shape = match layer.shape {
                        Shape::Lines { .. } => Shape::Lines {
                            length: next(201),
                            vertical_length: next(201),
                            thickness: next(201),
                            gap: (i16::from(next(192)) - 64) as i8,
                            arms: Arms {
                                top: next(2) == 1,
                                right: next(2) == 1,
                                bottom: next(2) == 1,
                                left: next(2) == 1,
                            },
                            pointed: next(2) == 1,
                            diagonal: next(2) == 1,
                        },
                        Shape::Dot { .. } => Shape::Dot {
                            size: next(201),
                            round: next(2) == 1,
                        },
                        Shape::Ring { .. } => Shape::Ring {
                            gap: next(201),
                            thickness: next(201),
                            split: next(201),
                        },
                        Shape::Brackets { .. } => Shape::Brackets {
                            gap: next(201),
                            length: next(201),
                            thickness: next(201),
                            closed: next(2) == 1,
                        },
                    };
                    layer.color = Rgb([next(255), next(255), next(255)]);
                    layer.alpha = 1 + next(255);
                    layer.outline = Outline {
                        width: 1 + next(u32::from(MAX_OUTLINE)),
                        color: Rgb([next(255), next(255), next(255)]),
                        alpha: 1 + next(255),
                        half: next(2) == 1,
                    };
                    layer
                })
                .collect();
            let design = Design { layers };
            let code = encode(&design).unwrap();
            assert_eq!(decode(&code).unwrap(), design, "{code}");
        }
    }
}
