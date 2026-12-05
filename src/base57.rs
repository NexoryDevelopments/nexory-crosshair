// SPDX-License-Identifier: GPL-3.0-or-later

// Valve's CS share-code alphabet (omits I, O, g, l, 0, 1); encoded least-significant digit first.
const DICTIONARY: &[u8; 57] = b"ABCDEFGHJKLMNOPQRSTUVWXYZabcdefhijkmnopqrstuvwxyz23456789";

const DIGIT_OF: [u8; 256] = {
    let mut table = [255u8; 256];
    let mut i = 0;
    while i < DICTIONARY.len() {
        table[DICTIONARY[i] as usize] = i as u8;
        i += 1;
    }
    table
};

pub const fn is_digit(c: u8) -> bool {
    DIGIT_OF[c as usize] != 255
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidCharacter,
    Overflow,
}

pub fn decode_fixed<const N: usize>(text: &[u8]) -> Result<[u8; N], Error> {
    let mut out = [0u8; N];
    for &c in text.iter().rev() {
        let mut carry = digit(c)?;
        for byte in out.iter_mut().rev() {
            let v = u32::from(*byte) * 57 + carry;
            *byte = v as u8;
            carry = v >> 8;
        }
        if carry != 0 {
            return Err(Error::Overflow);
        }
    }
    Ok(out)
}

pub fn encode_fixed(bytes: &[u8], count: usize) -> String {
    let mut n = bytes.to_vec();
    (0..count)
        .map(|_| DICTIONARY[div_rem_57(&mut n) as usize] as char)
        .collect()
}

#[cfg(any(feature = "settings-ui", test))]
pub fn decode(text: &[u8]) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    for &c in text.iter().rev() {
        let mut carry = digit(c)?;
        for byte in out.iter_mut().rev() {
            let v = u32::from(*byte) * 57 + carry;
            *byte = v as u8;
            carry = v >> 8;
        }
        while carry != 0 {
            out.insert(0, carry as u8);
            carry >>= 8;
        }
    }
    Ok(out)
}

#[cfg(any(feature = "settings-ui", test))]
pub fn encode(bytes: &[u8]) -> String {
    let mut n = bytes.to_vec();
    let mut text = String::new();
    while n.iter().any(|&b| b != 0) {
        text.push(DICTIONARY[div_rem_57(&mut n) as usize] as char);
    }
    text
}

fn digit(c: u8) -> Result<u32, Error> {
    match DIGIT_OF[c as usize] {
        255 => Err(Error::InvalidCharacter),
        d => Ok(u32::from(d)),
    }
}

fn div_rem_57(n: &mut [u8]) -> u32 {
    let mut rem = 0u32;
    for byte in n.iter_mut() {
        let v = (rem << 8) | u32::from(*byte);
        *byte = (v / 57) as u8;
        rem = v % 57;
    }
    rem
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_length_round_trips() {
        for bytes in [
            vec![1],
            vec![1, 0, 0, 0],
            vec![255; 40],
            (1..=100).collect::<Vec<u8>>(),
        ] {
            assert_eq!(decode(encode(&bytes).as_bytes()).unwrap(), bytes);
        }
        assert_eq!(encode(&[]), "");
        assert_eq!(decode(b"").unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn fixed_length_round_trips_and_detects_overflow() {
        let bytes = [0, 7, 255, 3];
        let text = encode_fixed(&bytes, 6);
        assert_eq!(decode_fixed::<4>(text.as_bytes()).unwrap(), bytes);
        assert_eq!(decode_fixed::<1>(b"zzzz"), Err(Error::Overflow));
        assert_eq!(decode(b"AB0"), Err(Error::InvalidCharacter));
    }
}
