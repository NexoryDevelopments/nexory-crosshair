// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use crate::base57;
use crate::design::{
    Arms, Design, Layer, MAX_CHEVRON_ANGLE, MAX_LAYER_OFFSET, MAX_LAYERS, MAX_OUTLINE, MAX_SIZE,
    MIN_CHEVRON_ANGLE, Outline, Rgb, Shape,
};

pub const PREFIX: &str = "NEXORY-";
const VERSION_1: u8 = 1;
const VERSION_2: u8 = 2;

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
    let version = if layers.iter().any(needs_v2) {
        VERSION_2
    } else {
        VERSION_1
    };
    let mut bytes = vec![version, layers.len() as u8];
    for layer in &layers {
        encode_layer(layer, version, &mut bytes);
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
    if version != VERSION_1 && version != VERSION_2 {
        return Err(ShareCodeError::UnsupportedVersion(version));
    }
    let count = usize::from(reader.u8()?);
    if count == 0 || count > MAX_LAYERS {
        return Err(ShareCodeError::Invalid);
    }
    let layers = (0..count)
        .map(|_| decode_layer(&mut reader, version))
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

fn needs_v2(layer: &Layer) -> bool {
    layer.offset_x != 0
        || layer.offset_y != 0
        || layer.rotation != 0
        || layer.crisp
        || matches!(layer.shape, Shape::Chevron { .. } | Shape::Diamond { .. })
}

fn canonical_layers(design: &Design) -> Vec<Layer> {
    design
        .layers
        .iter()
        .filter(|l| l.visible)
        .map(|layer| {
            let mut layer = layer.clone();
            layer.rotation %= 360;
            layer.offset_x = layer.offset_x.clamp(-MAX_LAYER_OFFSET, MAX_LAYER_OFFSET);
            layer.offset_y = layer.offset_y.clamp(-MAX_LAYER_OFFSET, MAX_LAYER_OFFSET);
            if layer.rotation != 0
                && let Shape::Lines { diagonal, .. } = &mut layer.shape
                && *diagonal
            {
                layer.rotation = (layer.rotation + 45) % 360;
                *diagonal = false;
            }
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
const CHEVRON: u8 = 4;
const DIAMOND: u8 = 5;

const OUTLINE_HALF: u8 = 1 << 0;
const ARM_TOP: u8 = 1 << 1;
const ARM_RIGHT: u8 = 1 << 2;
const ARM_BOTTOM: u8 = 1 << 3;
const ARM_LEFT: u8 = 1 << 4;
const POINTED: u8 = 1 << 5;
const DIAGONAL: u8 = 1 << 6;
const ROUND: u8 = 1 << 1;
const CLOSED: u8 = 1 << 1;
const FILLED: u8 = 1 << 1;
const CRISP: u8 = 1 << 7;

fn encode_layer(layer: &Layer, version: u8, out: &mut Vec<u8>) {
    let half = if layer.outline.half { OUTLINE_HALF } else { 0 };
    let crisp = if layer.crisp { CRISP } else { 0 };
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
        Shape::Chevron {
            length,
            thickness,
            angle,
            gap,
        } => (CHEVRON, 0, vec![length, thickness, angle, gap as u8]),
        Shape::Diamond {
            gap,
            thickness,
            filled,
        } => (
            DIAMOND,
            if filled { FILLED } else { 0 },
            vec![gap, thickness],
        ),
    };
    out.extend_from_slice(&[kind, flags | half | crisp]);
    out.extend_from_slice(&layer.color.0);
    out.push(layer.alpha);
    out.push(layer.outline.width);
    out.extend_from_slice(&layer.outline.color.0);
    out.push(layer.outline.alpha);
    if version >= VERSION_2 {
        out.push(layer.offset_x as u8);
        out.push(layer.offset_y as u8);
        out.extend_from_slice(&(layer.rotation % 360).to_be_bytes());
    }
    out.extend_from_slice(&sizes);
}

fn decode_layer(r: &mut Reader<'_>, version: u8) -> Result<Layer, ShareCodeError> {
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
    let (offset_x, offset_y, rotation) = if version >= VERSION_2 {
        let ox = r.u8()? as i8;
        let oy = r.u8()? as i8;
        let rot = u16::from_be_bytes([r.u8()?, r.u8()?]);
        if ox.unsigned_abs() > MAX_LAYER_OFFSET as u8
            || oy.unsigned_abs() > MAX_LAYER_OFFSET as u8
            || rot >= 360
        {
            return Err(ShareCodeError::Invalid);
        }
        (ox, oy, rot)
    } else {
        (0, 0, 0)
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
        CHEVRON if version >= VERSION_2 => {
            let length = size(r.u8()?)?;
            let thickness = size(r.u8()?)?;
            let angle = r.u8()?;
            let gap = r.u8()? as i8;
            if !(MIN_CHEVRON_ANGLE..=MAX_CHEVRON_ANGLE).contains(&angle) || gap < -64 {
                return Err(ShareCodeError::Invalid);
            }
            (
                Shape::Chevron {
                    length,
                    thickness,
                    angle,
                    gap,
                },
                0,
            )
        }
        DIAMOND if version >= VERSION_2 => (
            Shape::Diamond {
                gap: size(r.u8()?)?,
                thickness: size(r.u8()?)?,
                filled: flags & FILLED != 0,
            },
            FILLED,
        ),
        _ => return Err(ShareCodeError::Invalid),
    };
    let extra = if version >= VERSION_2 {
        OUTLINE_HALF | CRISP
    } else {
        OUTLINE_HALF
    };
    if flags & !(allowed | extra) != 0 || outline.width > MAX_OUTLINE {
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
        offset_x,
        offset_y,
        rotation,
        crisp: version >= VERSION_2 && flags & CRISP != 0,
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
                    let mut layer = Layer::new(ShapeKind::ALL[usize::from(next(6))]);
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
                        Shape::Chevron { .. } => Shape::Chevron {
                            length: next(201),
                            thickness: next(201),
                            angle: MIN_CHEVRON_ANGLE
                                + next(u32::from(MAX_CHEVRON_ANGLE - MIN_CHEVRON_ANGLE + 1)),
                            gap: (i16::from(next(192)) - 64) as i8,
                        },
                        Shape::Diamond { .. } => Shape::Diamond {
                            gap: next(201),
                            thickness: next(201),
                            filled: next(2) == 1,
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
                    if next(3) == 0 {
                        layer.offset_x = (i16::from(next(129)) - 64) as i8;
                        layer.offset_y = (i16::from(next(129)) - 64) as i8;
                        layer.rotation = (u16::from(next(72)) * 5) % 360;
                        layer.crisp = next(2) == 1;
                        if layer.rotation != 0
                            && let Shape::Lines { diagonal, .. } = &mut layer.shape
                        {
                            *diagonal = false;
                        }
                    }
                    layer
                })
                .collect();
            let design = Design { layers };
            let code = encode(&design).unwrap();
            assert_eq!(decode(&code).unwrap(), design, "{code}");
        }
    }

    #[test]
    fn v1_compatible_designs_stay_v1_and_v2_round_trips() {
        let v1_design = sample();
        let v1_code = encode(&v1_design).unwrap();
        let v1_bytes = base57::decode(&v1_code.as_bytes()[PREFIX.len()..]).unwrap();
        assert_eq!(v1_bytes[0], VERSION_1);

        let mut v2_design = sample();
        let mut chev = Layer::new(ShapeKind::Chevron);
        chev.offset_y = 4;
        chev.rotation = 15;
        chev.crisp = true;
        let mut dia = Layer::new(ShapeKind::Diamond);
        dia.shape = Shape::Diamond {
            gap: 9,
            thickness: 2,
            filled: true,
        };
        v2_design.layers.push(chev);
        v2_design.layers.push(dia);
        let v2_code = encode(&v2_design).unwrap();
        let v2_bytes = base57::decode(&v2_code.as_bytes()[PREFIX.len()..]).unwrap();
        assert_eq!(v2_bytes[0], VERSION_2);
        assert_eq!(decode(&v2_code).unwrap(), v2_design);
    }
}
