// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use crate::base57;

const LEGACY_BYTES: usize = 18;
const LEGACY_CHARS: usize = 25;
const CS2_BYTES: usize = 32;
const CS2_CHARS: usize = 44;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    Malformed,
    Overflow,
    BadChecksum,
    UnsupportedVersion(u8),
    ZeroScreenHeight,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed => f.write_str(
                "not a CS crosshair code (expected CSGO-xxxxx-xxxxx-xxxxx-xxxxx-xxxxx or CS + 44 chars)",
            ),
            Self::Overflow => f.write_str("share code value is out of range"),
            Self::BadChecksum => f.write_str("checksum mismatch (typo in the code?)"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported crosshair layout version {v}"),
            Self::ZeroScreenHeight => f.write_str("crosshair code has a screen height of 0"),
        }
    }
}

impl std::error::Error for DecodeError {}

fn chars_to_bytes<const N: usize>(chars: &[u8]) -> Result<[u8; N], DecodeError> {
    base57::decode_fixed(chars).map_err(|e| match e {
        base57::Error::InvalidCharacter => DecodeError::Malformed,
        base57::Error::Overflow => DecodeError::Overflow,
    })
}

#[cfg_attr(not(test), allow(dead_code))]
fn bytes_to_chars(bytes: &[u8], count: usize) -> String {
    base57::encode_fixed(bytes, count)
}

fn checksum(bytes: &[u8]) -> u8 {
    bytes[1..].iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
}

fn verify_checksum(bytes: &[u8]) -> Result<(), DecodeError> {
    if bytes[0] == checksum(bytes) {
        Ok(())
    } else {
        Err(DecodeError::BadChecksum)
    }
}

fn legacy_chars(code: &str) -> Option<Vec<u8>> {
    let body = code.strip_prefix("CSGO")?.as_bytes();
    let mut chars = Vec::with_capacity(LEGACY_CHARS);
    let mut i = 0;
    for _ in 0..5 {
        if body.get(i) == Some(&b'-') {
            i += 1;
        }
        let group = body.get(i..i + 5)?;
        if group.iter().any(|&c| !base57::is_digit(c)) {
            return None;
        }
        chars.extend_from_slice(group);
        i += 5;
    }
    (i == body.len()).then_some(chars)
}

fn cs2_chars(code: &str) -> Option<&[u8]> {
    let body = code.strip_prefix("CS")?.as_bytes();
    (body.len() == CS2_CHARS && body.iter().all(|&c| base57::is_digit(c))).then_some(body)
}

#[derive(Debug, Clone, PartialEq)]
pub struct LegacyV1 {
    pub gap: f32,
    pub outline_thickness: f32,
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
    pub split_distance: u8,
    pub follow_recoil: bool,
    pub fixed_crosshair_gap: f32,
    pub color: u8,
    pub outline_enabled: bool,
    pub inner_split_alpha: f32,
    pub outer_split_alpha: f32,
    pub split_size_ratio: f32,
    pub thickness: f32,
    pub center_dot: bool,
    pub deployed_weapon_gap: bool,
    pub alpha_enabled: bool,
    pub t_style: bool,
    pub style: u8,
    pub size: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PixelCrosshair {
    pub style: u8,
    pub follow_recoil: bool,
    pub center_dot: bool,
    pub t_style: bool,
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
    pub gap: u8,
    pub length: u8,
    pub dynamic_spread_limit: u8,
    pub split_distance: u8,
    pub inner_split_alpha: f32,
    pub outer_split_alpha: f32,
    pub split_size_ratio: f32,
    pub thickness: u8,
    pub screen_height: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cs2V1 {
    pub style: u8,
    pub follow_recoil: bool,
    pub center_dot: bool,
    pub t_style: bool,
    pub outline_mode: u8,
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
    pub outline_red: u8,
    pub outline_green: u8,
    pub outline_blue: u8,
    pub outline_alpha: u8,
    pub gap: i16,
    pub length: u8,
    pub thickness: u8,
    pub dynamic_spread_limit: u8,
    pub split_distance: u8,
    pub inner_split_alpha: f32,
    pub outer_split_alpha: f32,
    pub split_size_ratio: f32,
    pub screen_height: u16,
    pub scope_dot_scale: f32,
    pub scope_dot_use_crosshair_color: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Crosshair {
    LegacyV1(LegacyV1),
    LegacyV3 {
        px: PixelCrosshair,
        outline_enabled: bool,
    },
    LegacyV4 {
        px: PixelCrosshair,
        outline_mode: u8,
    },
    Cs2V1(Cs2V1),
}

impl std::str::FromStr for Crosshair {
    type Err = DecodeError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        decode(s)
    }
}

pub fn decode(code: &str) -> Result<Crosshair, DecodeError> {
    let code = code.trim().trim_matches(|c| c == '"' || c == '\'');
    if let Some(chars) = cs2_chars(code) {
        let bytes: [u8; CS2_BYTES] = chars_to_bytes(chars)?;
        verify_checksum(&bytes)?;
        return match bytes[1] {
            1 => decode_cs2_v1(&bytes).map(Crosshair::Cs2V1),
            v => Err(DecodeError::UnsupportedVersion(v)),
        };
    }
    let chars = legacy_chars(code).ok_or(DecodeError::Malformed)?;
    let bytes: [u8; LEGACY_BYTES] = chars_to_bytes(&chars)?;
    verify_checksum(&bytes)?;
    match bytes[1] {
        1 => Ok(Crosshair::LegacyV1(decode_legacy_v1(&bytes))),
        3 => Ok(Crosshair::LegacyV3 {
            px: decode_pixel(&bytes),
            outline_enabled: bytes[2] & 0x20 != 0,
        }),
        4 => Ok(Crosshair::LegacyV4 {
            px: decode_pixel(&bytes),
            outline_mode: (bytes[13] >> 4) & 3,
        }),
        v => Err(DecodeError::UnsupportedVersion(v)),
    }
}

fn tenths(v: u8) -> f32 {
    f32::from(v) / 10.0
}
fn signed_tenths(v: u8) -> f32 {
    f32::from(v as i8) / 10.0
}
const fn bit(v: u8, mask: u8) -> bool {
    v & mask == mask
}

fn decode_legacy_v1(b: &[u8; LEGACY_BYTES]) -> LegacyV1 {
    LegacyV1 {
        gap: signed_tenths(b[2]),
        outline_thickness: f32::from(b[3]) / 2.0,
        red: b[4],
        green: b[5],
        blue: b[6],
        alpha: b[7],
        split_distance: b[8] & 7,
        follow_recoil: bit(b[8], 0x80),
        fixed_crosshair_gap: signed_tenths(b[9]),
        color: b[10] & 7,
        outline_enabled: bit(b[10], 8),
        inner_split_alpha: tenths(b[10] >> 4),
        outer_split_alpha: tenths(b[11] & 0xf),
        split_size_ratio: tenths(b[11] >> 4),
        thickness: tenths(b[12]),
        center_dot: bit(b[13], 0x10),
        deployed_weapon_gap: bit(b[13], 0x20),
        alpha_enabled: bit(b[13], 0x40),
        t_style: bit(b[13], 0x80),
        style: (b[13] & 0xf) >> 1,
        size: tenths(b[14]),
    }
}

fn decode_pixel(b: &[u8; LEGACY_BYTES]) -> PixelCrosshair {
    let bits = u32::from_le_bytes([b[10], b[11], b[12], b[13]]);
    PixelCrosshair {
        style: b[2] & 0xf,
        follow_recoil: bit(b[2], 0x10),
        center_dot: bit(b[2], 0x40),
        t_style: bit(b[2], 0x80),
        red: b[3],
        green: b[4],
        blue: b[5],
        alpha: b[6],
        gap: b[7],
        length: b[8],
        dynamic_spread_limit: b[9],
        split_distance: (bits & 0x7f) as u8,
        inner_split_alpha: ((bits >> 7) & 0x1f) as f32 / 20.0,
        outer_split_alpha: (((bits >> 12) & 0xf) + 6) as f32 / 20.0,
        split_size_ratio: ((bits >> 16) & 0x7f) as f32 / 100.0,
        thickness: ((bits >> 23) & 0x1f) as u8,
        screen_height: u16::from_le_bytes([b[14], b[15]]),
    }
}

fn decode_cs2_v1(b: &[u8; CS2_BYTES]) -> Result<Cs2V1, DecodeError> {
    let screen_height = u16::from_le_bytes([b[2], b[3]]);
    if screen_height == 0 {
        return Err(DecodeError::ZeroScreenHeight);
    }
    let bits = u32::from_le_bytes([b[18], b[19], b[20], b[21]]);
    Ok(Cs2V1 {
        style: (b[4] & 0x1f).min(9),
        follow_recoil: bit(b[4], 0x20),
        center_dot: bit(b[4], 0x40),
        t_style: bit(b[4], 0x80),
        outline_mode: (b[13] >> 6).min(2),
        red: b[5],
        green: b[6],
        blue: b[7],
        alpha: b[8],
        outline_red: b[9],
        outline_green: b[10],
        outline_blue: b[11],
        outline_alpha: b[12],
        gap: i16::from_le_bytes([b[14], b[15]]).clamp(-3840, 3840),
        length: b[16],
        thickness: (b[13] & 0x3f).min(32),
        dynamic_spread_limit: b[17],
        split_distance: (bits & 0x7f) as u8,
        inner_split_alpha: ((bits >> 7) & 0x7f).min(100) as f32 / 100.0,
        outer_split_alpha: (((bits >> 14) & 0x7f).min(70) + 30) as f32 / 100.0,
        split_size_ratio: ((bits >> 21) & 0x7f).min(100) as f32 / 100.0,
        screen_height: screen_height.max(240),
        scope_dot_scale: ((f32::from(b[22]) + 10.0) / 100.0).min(2.0),
        scope_dot_use_crosshair_color: (bits >> 28) & 1 == 1,
    })
}

#[cfg_attr(not(test), allow(dead_code))]
fn steps(v: f32, lo: f32, hi: f32, per_unit: f32) -> u32 {
    (v.clamp(lo, hi) * per_unit).round() as u32
}

impl Crosshair {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn encode(&self) -> String {
        match self {
            Self::Cs2V1(c) => {
                let mut b = [0u8; CS2_BYTES];
                let bits = u32::from(c.split_distance.min(127))
                    | steps(c.inner_split_alpha, 0.0, 1.0, 100.0) << 7
                    | (steps(c.outer_split_alpha, 0.3, 1.0, 100.0) - 30) << 14
                    | steps(c.split_size_ratio, 0.0, 1.0, 100.0) << 21
                    | u32::from(c.scope_dot_use_crosshair_color) << 28;
                b[1] = 1;
                b[2..4].copy_from_slice(&c.screen_height.to_le_bytes());
                b[4] = c.style.min(9)
                    | u8::from(c.follow_recoil) << 5
                    | u8::from(c.center_dot) << 6
                    | u8::from(c.t_style) << 7;
                b[5..13].copy_from_slice(&[
                    c.red,
                    c.green,
                    c.blue,
                    c.alpha,
                    c.outline_red,
                    c.outline_green,
                    c.outline_blue,
                    c.outline_alpha,
                ]);
                b[13] = c.thickness.min(32) | c.outline_mode.min(2) << 6;
                b[14..16].copy_from_slice(&c.gap.clamp(-3840, 3840).to_le_bytes());
                b[16] = c.length;
                b[17] = c.dynamic_spread_limit;
                b[18..22].copy_from_slice(&bits.to_le_bytes());
                b[22] = (steps(c.scope_dot_scale, 0.1, 2.0, 100.0) - 10) as u8;
                b[0] = checksum(&b);
                format!("CS{}", bytes_to_chars(&b, CS2_CHARS))
            }
            Self::LegacyV1(c) => {
                let t = |v: f32| (v * 10.0).round() as i32 as u8;
                let mut b = [0u8; LEGACY_BYTES];
                b[1] = 1;
                b[2] = t(c.gap);
                b[3] = (c.outline_thickness * 2.0).round() as u8;
                b[4..8].copy_from_slice(&[c.red, c.green, c.blue, c.alpha]);
                b[8] = (c.split_distance & 7) | u8::from(c.follow_recoil) << 7;
                b[9] = t(c.fixed_crosshair_gap);
                b[10] =
                    (c.color & 7) | u8::from(c.outline_enabled) << 3 | t(c.inner_split_alpha) << 4;
                b[11] = t(c.outer_split_alpha) | t(c.split_size_ratio) << 4;
                b[12] = t(c.thickness);
                b[13] = c.style << 1
                    | u8::from(c.center_dot) << 4
                    | u8::from(c.deployed_weapon_gap) << 5
                    | u8::from(c.alpha_enabled) << 6
                    | u8::from(c.t_style) << 7;
                b[14] = t(c.size);
                b[0] = checksum(&b);
                legacy_code(&b)
            }
            Self::LegacyV3 {
                px,
                outline_enabled,
            } => {
                let mut b = encode_pixel(px, 7);
                b[1] = 3;
                b[2] |= u8::from(*outline_enabled) << 5;
                b[0] = checksum(&b);
                legacy_code(&b)
            }
            Self::LegacyV4 { px, outline_mode } => {
                let mut b = encode_pixel(px, 8);
                b[1] = 4;
                b[13] |= (*outline_mode).min(2) << 4;
                b[0] = checksum(&b);
                legacy_code(&b)
            }
        }
    }

    #[cfg(feature = "settings-ui")]
    pub const fn format_name(&self) -> &'static str {
        match self {
            Self::LegacyV1(_) => "legacy-v1 (CS:GO)",
            Self::LegacyV3 { .. } => "legacy-v3 (CS2)",
            Self::LegacyV4 { .. } => "legacy-v4 (CS2)",
            Self::Cs2V1(_) => "cs2-v1",
        }
    }

    #[cfg(feature = "settings-ui")]
    pub fn convars(&self) -> Vec<(&'static str, String)> {
        let b = |v: bool| u8::from(v).to_string();
        match self {
            Self::LegacyV1(c) => vec![
                ("cl_crosshairstyle", c.style.to_string()),
                ("cl_crosshairsize", c.size.to_string()),
                ("cl_crosshairthickness", c.thickness.to_string()),
                ("cl_crosshairgap", c.gap.to_string()),
                ("cl_crosshair_drawoutline", b(c.outline_enabled)),
                (
                    "cl_crosshair_outlinethickness",
                    c.outline_thickness.to_string(),
                ),
                ("cl_crosshaircolor", c.color.to_string()),
                ("cl_crosshaircolor_r", c.red.to_string()),
                ("cl_crosshaircolor_g", c.green.to_string()),
                ("cl_crosshaircolor_b", c.blue.to_string()),
                ("cl_crosshairusealpha", b(c.alpha_enabled)),
                ("cl_crosshairalpha", c.alpha.to_string()),
                ("cl_crosshairdot", b(c.center_dot)),
                ("cl_crosshair_t", b(c.t_style)),
                ("cl_crosshairgap_useweaponvalue", b(c.deployed_weapon_gap)),
                ("cl_fixedcrosshairgap", c.fixed_crosshair_gap.to_string()),
                (
                    "cl_crosshair_dynamic_splitdist",
                    c.split_distance.to_string(),
                ),
                (
                    "cl_crosshair_dynamic_splitalpha_innermod",
                    c.inner_split_alpha.to_string(),
                ),
                (
                    "cl_crosshair_dynamic_splitalpha_outermod",
                    c.outer_split_alpha.to_string(),
                ),
                (
                    "cl_crosshair_dynamic_maxdist_splitratio",
                    c.split_size_ratio.to_string(),
                ),
                ("cl_crosshair_recoil", b(c.follow_recoil)),
            ],
            Self::LegacyV3 {
                px,
                outline_enabled,
            } => pixel_convars(px, u8::from(*outline_enabled)),
            Self::LegacyV4 { px, outline_mode } => pixel_convars(px, *outline_mode),
            Self::Cs2V1(c) => vec![
                ("cl_crosshairstyle", c.style.to_string()),
                ("cl_crosshair_length", c.length.to_string()),
                ("cl_crosshair_thickness", c.thickness.to_string()),
                ("cl_crosshair_gap", c.gap.to_string()),
                ("cl_crosshair_drawoutline", c.outline_mode.to_string()),
                ("cl_crosshaircolor_r", c.red.to_string()),
                ("cl_crosshaircolor_g", c.green.to_string()),
                ("cl_crosshaircolor_b", c.blue.to_string()),
                ("cl_crosshaircolor_a", c.alpha.to_string()),
                ("cl_crosshairoutline_r", c.outline_red.to_string()),
                ("cl_crosshairoutline_g", c.outline_green.to_string()),
                ("cl_crosshairoutline_b", c.outline_blue.to_string()),
                ("cl_crosshairoutline_a", c.outline_alpha.to_string()),
                ("cl_crosshairdot", b(c.center_dot)),
                ("cl_crosshair_t", b(c.t_style)),
                ("cl_crosshair_screen_height", c.screen_height.to_string()),
                (
                    "cl_crosshair_dynamic_spread_limit",
                    c.dynamic_spread_limit.to_string(),
                ),
                (
                    "cl_crosshair_dynamic_splitdist",
                    c.split_distance.to_string(),
                ),
                (
                    "cl_crosshair_dynamic_splitalpha_innermod",
                    c.inner_split_alpha.to_string(),
                ),
                (
                    "cl_crosshair_dynamic_splitalpha_outermod",
                    c.outer_split_alpha.to_string(),
                ),
                (
                    "cl_crosshair_dynamic_maxdist_splitratio",
                    c.split_size_ratio.to_string(),
                ),
                ("cl_crosshair_recoil", b(c.follow_recoil)),
                ("cl_ironsight_dot_scale", c.scope_dot_scale.to_string()),
                (
                    "cl_ironsight_usecrosshaircolor",
                    b(c.scope_dot_use_crosshair_color),
                ),
            ],
        }
    }
}

#[cfg(feature = "settings-ui")]
fn pixel_convars(px: &PixelCrosshair, outline: u8) -> Vec<(&'static str, String)> {
    let b = |v: bool| u8::from(v).to_string();
    vec![
        ("cl_crosshairstyle", px.style.to_string()),
        ("cl_crosshair_length", px.length.to_string()),
        ("cl_crosshair_thickness", px.thickness.to_string()),
        ("cl_crosshair_gap", px.gap.to_string()),
        ("cl_crosshair_drawoutline", outline.to_string()),
        ("cl_crosshaircolor_r", px.red.to_string()),
        ("cl_crosshaircolor_g", px.green.to_string()),
        ("cl_crosshaircolor_b", px.blue.to_string()),
        ("cl_crosshaircolor_a", px.alpha.to_string()),
        ("cl_crosshairdot", b(px.center_dot)),
        ("cl_crosshair_t", b(px.t_style)),
        ("cl_crosshair_screen_height", px.screen_height.to_string()),
        (
            "cl_crosshair_dynamic_spread_limit",
            px.dynamic_spread_limit.to_string(),
        ),
        (
            "cl_crosshair_dynamic_splitdist",
            px.split_distance.to_string(),
        ),
        (
            "cl_crosshair_dynamic_splitalpha_innermod",
            px.inner_split_alpha.to_string(),
        ),
        (
            "cl_crosshair_dynamic_splitalpha_outermod",
            px.outer_split_alpha.to_string(),
        ),
        (
            "cl_crosshair_dynamic_maxdist_splitratio",
            px.split_size_ratio.to_string(),
        ),
        ("cl_crosshair_recoil", b(px.follow_recoil)),
    ]
}

#[cfg_attr(not(test), allow(dead_code))]
fn encode_pixel(px: &PixelCrosshair, max_style: u8) -> [u8; LEGACY_BYTES] {
    let bits = u32::from(px.split_distance.min(127))
        | steps(px.inner_split_alpha, 0.0, 1.0, 20.0) << 7
        | (steps(px.outer_split_alpha, 0.3, 1.0, 20.0) - 6) << 12
        | steps(px.split_size_ratio, 0.0, 1.0, 100.0) << 16
        | u32::from(px.thickness.min(31)) << 23;
    let mut b = [0u8; LEGACY_BYTES];
    b[2] = px.style.min(max_style)
        | u8::from(px.follow_recoil) << 4
        | u8::from(px.center_dot) << 6
        | u8::from(px.t_style) << 7;
    b[3..10].copy_from_slice(&[
        px.red,
        px.green,
        px.blue,
        px.alpha,
        px.gap,
        px.length,
        px.dynamic_spread_limit,
    ]);
    b[10..14].copy_from_slice(&bits.to_le_bytes());
    b[14..16].copy_from_slice(&px.screen_height.to_le_bytes());
    b
}

#[cfg_attr(not(test), allow(dead_code))]
fn legacy_code(bytes: &[u8; LEGACY_BYTES]) -> String {
    let c = bytes_to_chars(bytes, LEGACY_CHARS);
    format!(
        "CSGO-{}-{}-{}-{}-{}",
        &c[0..5],
        &c[5..10],
        &c[10..15],
        &c[15..20],
        &c[20..25]
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Cross,
    Circle,
    Square,
    Quad,
    DotOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    pub width: f32,
    pub rgba: [u8; 4],
    pub half: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub shape: Shape,
    pub length: f32,
    pub thickness: f32,
    pub gap: f32,
    pub dot: bool,
    pub t_style: bool,
    pub rgba: [u8; 4],
    pub outline: Option<Outline>,
}

const LEGACY_COLORS: [[u8; 3]; 5] = [
    [250, 50, 50],
    [50, 250, 50],
    [250, 250, 50],
    [50, 50, 250],
    [50, 250, 250],
];

fn pixel_shape(style: u8) -> Shape {
    match style {
        1 | 3 => Shape::Circle,
        6 => Shape::DotOnly,
        7 | 9 => Shape::Quad,
        8 => Shape::Square,
        _ => Shape::Cross,
    }
}

impl Crosshair {
    pub fn geometry(&self, target_height: f32) -> Geometry {
        match self {
            Self::LegacyV1(c) => {
                let s = target_height / 480.0;
                let rgba_rgb = if c.color < 5 {
                    LEGACY_COLORS[c.color as usize]
                } else {
                    [c.red, c.green, c.blue]
                };
                let a = if c.alpha_enabled { c.alpha } else { 255 };
                Geometry {
                    shape: Shape::Cross,
                    length: (c.size * s).round(),
                    thickness: (c.thickness * s).round().max(1.0),
                    gap: ((4.0 + c.gap) * s).round(),
                    dot: c.center_dot,
                    t_style: c.t_style,
                    rgba: [rgba_rgb[0], rgba_rgb[1], rgba_rgb[2], a],
                    outline: c.outline_enabled.then_some(Outline {
                        width: c.outline_thickness,
                        rgba: [0, 0, 0, a],
                        half: false,
                    }),
                }
            }
            Self::LegacyV3 {
                px,
                outline_enabled,
            } => pixel_geometry(
                px,
                u8::from(*outline_enabled),
                [0, 0, 0, px.alpha],
                target_height,
            ),
            Self::LegacyV4 { px, outline_mode } => {
                pixel_geometry(px, *outline_mode, [0, 0, 0, px.alpha], target_height)
            }
            Self::Cs2V1(c) => {
                let px = PixelCrosshair {
                    style: c.style,
                    follow_recoil: c.follow_recoil,
                    center_dot: c.center_dot,
                    t_style: c.t_style,
                    red: c.red,
                    green: c.green,
                    blue: c.blue,
                    alpha: c.alpha,
                    gap: 0,
                    length: c.length,
                    dynamic_spread_limit: c.dynamic_spread_limit,
                    split_distance: c.split_distance,
                    inner_split_alpha: c.inner_split_alpha,
                    outer_split_alpha: c.outer_split_alpha,
                    split_size_ratio: c.split_size_ratio,
                    thickness: c.thickness,
                    screen_height: c.screen_height,
                };
                let mut g = pixel_geometry(
                    &px,
                    c.outline_mode,
                    [
                        c.outline_red,
                        c.outline_green,
                        c.outline_blue,
                        c.outline_alpha,
                    ],
                    target_height,
                );
                g.gap = (f32::from(c.gap) * target_height / f32::from(c.screen_height)).round();
                g
            }
        }
    }
}

fn pixel_geometry(
    px: &PixelCrosshair,
    outline_mode: u8,
    outline_rgba: [u8; 4],
    target_height: f32,
) -> Geometry {
    let reference = if px.screen_height == 0 {
        target_height
    } else {
        f32::from(px.screen_height)
    };
    let s = target_height / reference;
    let shape = pixel_shape(px.style);
    let thickness = if px.thickness == 0 {
        0.0
    } else {
        (f32::from(px.thickness) * s).round().max(1.0)
    };
    Geometry {
        shape,
        length: (f32::from(px.length) * s).round(),
        thickness,
        gap: (f32::from(px.gap) * s).round(),
        dot: px.center_dot || shape == Shape::DotOnly,
        t_style: px.t_style,
        rgba: [px.red, px.green, px.blue, px.alpha],
        outline: (outline_mode != 0).then_some(Outline {
            width: s.round().max(1.0),
            rgba: outline_rgba,
            half: outline_mode >= 2,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[expect(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "compact test-vector constructor matching upstream fixture columns"
    )]
    fn v1(
        gap: f32,
        outline_thickness: f32,
        rgba: [u8; 4],
        split_distance: u8,
        fixed_crosshair_gap: f32,
        color: u8,
        inner: f32,
        outline_enabled: bool,
        outer: f32,
        ratio: f32,
        thickness: f32,
        dot: bool,
        alpha_enabled: bool,
        t_style: bool,
        style: u8,
        size: f32,
        deployed_weapon_gap: bool,
        follow_recoil: bool,
    ) -> Crosshair {
        Crosshair::LegacyV1(LegacyV1 {
            gap,
            outline_thickness,
            red: rgba[0],
            green: rgba[1],
            blue: rgba[2],
            alpha: rgba[3],
            split_distance,
            follow_recoil,
            fixed_crosshair_gap,
            color,
            outline_enabled,
            inner_split_alpha: inner,
            outer_split_alpha: outer,
            split_size_ratio: ratio,
            thickness,
            center_dot: dot,
            deployed_weapon_gap,
            alpha_enabled,
            t_style,
            style,
            size,
        })
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "compact test-vector constructor matching upstream fixture columns"
    )]
    fn px(
        style: u8,
        follow_recoil: bool,
        dot: bool,
        t_style: bool,
        rgba: [u8; 4],
        gap: u8,
        length: u8,
        thickness: u8,
        spread: u8,
        split_distance: u8,
        inner: f32,
        outer: f32,
        ratio: f32,
        screen_height: u16,
    ) -> PixelCrosshair {
        PixelCrosshair {
            style,
            follow_recoil,
            center_dot: dot,
            t_style,
            red: rgba[0],
            green: rgba[1],
            blue: rgba[2],
            alpha: rgba[3],
            gap,
            length,
            dynamic_spread_limit: spread,
            split_distance,
            inner_split_alpha: inner,
            outer_split_alpha: outer,
            split_size_ratio: ratio,
            thickness,
            screen_height,
        }
    }

    fn cs2_base() -> Cs2V1 {
        Cs2V1 {
            style: 2,
            follow_recoil: false,
            center_dot: true,
            t_style: false,
            outline_mode: 0,
            red: 255,
            green: 0,
            blue: 0,
            alpha: 255,
            outline_red: 0,
            outline_green: 0,
            outline_blue: 0,
            outline_alpha: 255,
            gap: 0,
            length: 5,
            thickness: 1,
            dynamic_spread_limit: 181,
            split_distance: 3,
            inner_split_alpha: 1.0,
            outer_split_alpha: 0.35,
            split_size_ratio: 0.0,
            screen_height: 768,
            scope_dot_scale: 1.0,
            scope_dot_use_crosshair_color: false,
        }
    }

    fn samples() -> Vec<(&'static str, Crosshair)> {
        let (t, f) = (true, false);
        vec![
            (
                "CSGO-Cn37R-YE7vo-pLCAL-aURmZ-z6zkG",
                v1(
                    -1.3,
                    2.0,
                    [175, 81, 213, 137],
                    6,
                    3.0,
                    5,
                    0.6,
                    t,
                    0.4,
                    0.5,
                    1.2,
                    t,
                    t,
                    t,
                    2,
                    4.6,
                    t,
                    f,
                ),
            ),
            (
                "CSGO-LibdP-VCVEd-ESayK-rSivi-2UBtG",
                v1(
                    1.0,
                    1.0,
                    [50, 250, 50, 200],
                    7,
                    3.0,
                    1,
                    1.0,
                    f,
                    0.5,
                    0.3,
                    0.5,
                    f,
                    f,
                    f,
                    3,
                    5.0,
                    f,
                    f,
                ),
            ),
            (
                "CSGO-9JzcN-4dZtA-DdXis-8qz5T-rCnkP",
                v1(
                    1.0,
                    1.0,
                    [50, 250, 50, 200],
                    7,
                    4.3,
                    5,
                    1.0,
                    f,
                    0.5,
                    0.3,
                    0.5,
                    t,
                    t,
                    f,
                    1,
                    5.0,
                    t,
                    f,
                ),
            ),
            (
                "CSGO-fCUBz-CBHss-a74RP-SEdO8-mvZpG",
                v1(
                    1.0,
                    1.0,
                    [50, 250, 50, 200],
                    7,
                    4.3,
                    5,
                    1.0,
                    f,
                    0.5,
                    0.3,
                    0.5,
                    t,
                    t,
                    f,
                    2,
                    5.0,
                    t,
                    t,
                ),
            ),
            (
                "CSGO-WsnnD-eHaMw-QNDf9-oxuDh-ydOUD",
                v1(
                    -2.2,
                    1.0,
                    [50, 250, 50, 200],
                    3,
                    3.0,
                    1,
                    0.0,
                    t,
                    1.0,
                    1.0,
                    0.6,
                    f,
                    t,
                    f,
                    2,
                    10.0,
                    t,
                    t,
                ),
            ),
            (
                "CSGO-ZrEjo-yASEP-OAdce-Sf44w-rhK5O",
                v1(
                    -1.2,
                    1.0,
                    [232, 88, 227, 136],
                    7,
                    3.0,
                    5,
                    0.5,
                    f,
                    0.6,
                    0.5,
                    1.5,
                    t,
                    f,
                    t,
                    2,
                    7.2,
                    f,
                    t,
                ),
            ),
            (
                "CSGO-MnUCC-89iG7-2cVar-wy7Yn-amCpF",
                Crosshair::LegacyV3 {
                    px: px(
                        6,
                        f,
                        t,
                        f,
                        [252, 15, 192, 255],
                        4,
                        8,
                        3,
                        255,
                        7,
                        1.0,
                        0.45,
                        0.3,
                        1080,
                    ),
                    outline_enabled: t,
                },
            ),
            (
                "CSGO-tsJdC-2PFX6-fw8qD-6GDaX-rYCUM",
                Crosshair::LegacyV3 {
                    px: px(
                        4,
                        f,
                        t,
                        f,
                        [0, 40, 255, 255],
                        0,
                        0,
                        3,
                        181,
                        4,
                        1.0,
                        0.3,
                        0.0,
                        768,
                    ),
                    outline_enabled: f,
                },
            ),
            (
                "CSGO-vcmKL-TWb8f-ddSDD-qM2Xx-T66VH",
                Crosshair::LegacyV3 {
                    px: px(
                        4,
                        t,
                        t,
                        f,
                        [172, 14, 61, 255],
                        0,
                        4,
                        5,
                        255,
                        3,
                        0.0,
                        1.0,
                        1.0,
                        1080,
                    ),
                    outline_enabled: t,
                },
            ),
            (
                "CSGO-cA4U9-hiJwT-Wo9NA-YmTS8-WfH4C",
                Crosshair::LegacyV3 {
                    px: px(
                        6,
                        f,
                        f,
                        f,
                        [0, 255, 14, 255],
                        2,
                        2,
                        2,
                        227,
                        6,
                        1.0,
                        0.4,
                        0.3,
                        960,
                    ),
                    outline_enabled: t,
                },
            ),
            (
                "CSGO-p4NqQ-mV2es-p2UF3-Q9HWe-fVmoE",
                Crosshair::LegacyV3 {
                    px: px(
                        3,
                        f,
                        f,
                        f,
                        [0, 255, 0, 255],
                        4,
                        8,
                        1,
                        255,
                        7,
                        1.0,
                        0.45,
                        0.3,
                        1080,
                    ),
                    outline_enabled: t,
                },
            ),
            (
                "CSGO-hLbCn-69VT6-Bok83-9MOqW-SWzwQ",
                Crosshair::LegacyV3 {
                    px: px(
                        4,
                        f,
                        f,
                        f,
                        [50, 250, 50, 255],
                        4,
                        8,
                        2,
                        255,
                        7,
                        1.0,
                        0.4,
                        0.3,
                        1080,
                    ),
                    outline_enabled: f,
                },
            ),
            (
                "CSGO-G8oAC-RyvWc-Hi3CZ-voSwn-QJbfE",
                Crosshair::LegacyV4 {
                    px: px(
                        8,
                        f,
                        t,
                        f,
                        [124, 57, 57, 255],
                        25,
                        7,
                        20,
                        181,
                        3,
                        1.0,
                        0.35,
                        0.0,
                        768,
                    ),
                    outline_mode: 1,
                },
            ),
            (
                "CSGO-sP6xU-TSyN9-sZcO5-2D48M-UppkP",
                Crosshair::LegacyV4 {
                    px: px(
                        2,
                        t,
                        t,
                        f,
                        [255, 0, 0, 255],
                        0,
                        5,
                        1,
                        255,
                        3,
                        1.0,
                        0.3,
                        0.0,
                        768,
                    ),
                    outline_mode: 0,
                },
            ),
            (
                "CSvbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRe",
                Crosshair::Cs2V1(cs2_base()),
            ),
            (
                "CSoYQNXCQtL5b44fPZKwPPZZCUpsywopyvJW3koh75uFih",
                Crosshair::Cs2V1(Cs2V1 {
                    scope_dot_use_crosshair_color: t,
                    ..cs2_base()
                }),
            ),
            (
                "CSHt3ObzKS3ikGJLRBVrKjPUrhOCikyke53na8cJFtNZKa",
                Crosshair::Cs2V1(Cs2V1 {
                    scope_dot_use_crosshair_color: t,
                    scope_dot_scale: 0.55,
                    ..cs2_base()
                }),
            ),
            (
                "CSAB6Oby2JUDOrBRy4jRcsR6JOQdhbszKF9GuKQGhKVwAc",
                Crosshair::Cs2V1(Cs2V1 {
                    style: 9,
                    follow_recoil: t,
                    center_dot: f,
                    t_style: t,
                    outline_mode: 2,
                    red: 10,
                    green: 20,
                    blue: 30,
                    alpha: 200,
                    outline_red: 40,
                    outline_green: 50,
                    outline_blue: 60,
                    outline_alpha: 128,
                    gap: -7,
                    length: 255,
                    thickness: 12,
                    dynamic_spread_limit: 64,
                    split_distance: 127,
                    inner_split_alpha: 0.29,
                    outer_split_alpha: 0.97,
                    split_size_ratio: 0.63,
                    screen_height: 1440,
                    scope_dot_scale: 2.0,
                    scope_dot_use_crosshair_color: t,
                }),
            ),
        ]
    }

    #[test]
    fn decodes_reference_vectors() {
        for (code, expected) in samples() {
            assert_eq!(
                decode(code).unwrap_or_else(|e| panic!("{code}: {e}")),
                expected,
                "{code}"
            );
        }
    }

    #[test]
    fn encodes_reference_vectors() {
        for (code, crosshair) in samples() {
            assert_eq!(crosshair.encode(), code);
        }
    }

    #[test]
    fn rejects_invalid_codes() {
        assert_eq!(
            decode("CSGO-L9spZ-ihuov-cyhtE-kxbqa-FkBAA"),
            Err(DecodeError::BadChecksum)
        );
        assert_eq!(
            decode("CSGO-eRqP8-AkrwM-3Wsqh-pKDTh-eAPtQ"),
            Err(DecodeError::UnsupportedVersion(2))
        );
        assert_eq!(
            decode("CSuZhVyU8icUwjTjopBSVi6ctEbq5GiOXJBRdC6LNLKaFL"),
            Err(DecodeError::UnsupportedVersion(2))
        );
        assert_eq!(
            decode("CSkSCHQKunGr2yPsJr2U3RTd8ycMA2pEs9jWnxK5KjMmWL"),
            Err(DecodeError::BadChecksum)
        );
        assert_eq!(
            decode("CSoQhciXBHZUKAbfexZBeMWFKxkrXL5MLumDLj3JYW4snP"),
            Err(DecodeError::ZeroScreenHeight)
        );
        for bad in [
            "",
            "CSGO",
            "CSGO-abcde",
            "CSGO-Cn37R-YE7vo-pLCAL-aURmZ-z6zk0",
            "CSGO-Cn37R-YE7vo-pLCAL-aURmZ-z6zkGG",
            "hello",
        ] {
            assert_eq!(decode(bad), Err(DecodeError::Malformed), "{bad:?}");
        }
    }

    #[test]
    fn accepts_whitespace_quotes_and_missing_dashes() {
        let expected = decode("CSGO-Cn37R-YE7vo-pLCAL-aURmZ-z6zkG").unwrap();
        assert_eq!(
            decode("  \"CSGO-Cn37R-YE7vo-pLCAL-aURmZ-z6zkG\"\n").unwrap(),
            expected
        );
        assert_eq!(decode("CSGOCn37RYE7vopLCALaURmZz6zkG").unwrap(), expected);
    }

    #[test]
    fn clamps_out_of_range_cs2_values_like_cs2() {
        let Crosshair::Cs2V1(c) = decode("CS7uw3wMkJBJ4rMDLEaYbyfTJFFPvkLAhOmBFi8zOM6H2d").unwrap()
        else {
            panic!()
        };
        assert_eq!(
            (c.style, c.outline_mode, c.thickness, c.gap),
            (9, 2, 32, -3840)
        );
        assert_eq!(
            (
                c.screen_height,
                c.split_distance,
                c.length,
                c.dynamic_spread_limit
            ),
            (240, 5, 9, 10)
        );
        assert_eq!(
            (
                c.inner_split_alpha,
                c.outer_split_alpha,
                c.split_size_ratio,
                c.scope_dot_scale
            ),
            (1.0, 1.0, 1.0, 2.0)
        );
        assert_eq!(
            [
                c.red,
                c.green,
                c.blue,
                c.alpha,
                c.outline_red,
                c.outline_green,
                c.outline_blue,
                c.outline_alpha
            ],
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
        let Crosshair::Cs2V1(c) = decode("CSDfPcMpj4e9NRxx6SGiVoFCHzYRYGmb34WHpbYHy6E6id").unwrap()
        else {
            panic!()
        };
        assert_eq!(c.gap, 3840);
    }

    #[test]
    fn decodes_current_cs2_code_from_the_game() {
        let code = "CStFO3mPvidjzeSbYQXXXtFv8Shx6pd4Oi6saXsfxtqpzA";
        let decoded = decode(code).unwrap();
        let Crosshair::Cs2V1(c) = &decoded else {
            panic!("expected cs2-v1, got {decoded:?}")
        };
        assert_eq!(
            (c.style, c.center_dot, c.t_style, c.outline_mode),
            (4, false, false, 0)
        );
        assert_eq!([c.red, c.green, c.blue, c.alpha], [0, 255, 0, 255]);
        assert_eq!(
            (c.gap, c.length, c.thickness, c.screen_height),
            (1, 2, 1, 960)
        );
        assert_eq!(decoded.encode(), code);
    }

    #[test]
    fn round_trips_out_of_ui_range_gap() {
        let c = Crosshair::Cs2V1(Cs2V1 {
            gap: -3000,
            ..cs2_base()
        });
        assert_eq!(decode(&c.encode()).unwrap(), c);
    }

    #[test]
    fn legacy_v1_geometry_uses_yres_scaling() {
        let g = decode("CSGO-WsnnD-eHaMw-QNDf9-oxuDh-ydOUD")
            .unwrap()
            .geometry(1080.0);
        assert_eq!(g.shape, Shape::Cross);
        assert_eq!((g.length, g.thickness, g.gap), (23.0, 1.0, 4.0));
        assert_eq!(g.rgba, [50, 250, 50, 200]);
        assert_eq!(g.outline.unwrap().width, 1.0);
    }

    #[test]
    fn pixel_geometry_scales_by_screen_height() {
        let g = decode("CSGO-G8oAC-RyvWc-Hi3CZ-voSwn-QJbfE")
            .unwrap()
            .geometry(1536.0);
        assert_eq!(g.shape, Shape::Square);
        assert_eq!((g.length, g.thickness, g.gap), (14.0, 40.0, 50.0));
        let g = decode("CSvbPubOq37zTGqtsPTP5QTrp5CB4xFXiKRLfzJsm49ZRe")
            .unwrap()
            .geometry(768.0);
        assert_eq!(
            (g.length, g.thickness, g.gap, g.dot, g.outline),
            (5.0, 1.0, 0.0, true, None)
        );
    }
}
