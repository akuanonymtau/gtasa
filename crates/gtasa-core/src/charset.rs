//! Lossless GTA San Andreas 8-bit character encoding codec.
//!
//! GTA SA stores strings in an 8-bit custom codepage where `0x80..=0xAF` map to
//! Western European accented letters and punctuation. Bytes without an explicit
//! mapping are preserved losslessly via Unicode Private Use Area `U+E000..U+E0FF`.

use thiserror::Error;

/// Error returned when encoding UTF-8 text into GTA SA's 8-bit byte stream.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CharsetError {
    #[error("unsupported character '{ch}' (U+{code:04X}) at char index {index}")]
    UnsupportedChar {
        ch: char,
        code: u32,
        index: usize,
    },
}

const PUA_BASE: u32 = 0xE000;

/// Explicit mapping for GTA SA extended bytes `0x80..=0xAF`.
const EXTENDED_TABLE: [char; 48] = [
    'À', 'Á', 'Â', 'Ä', 'Æ', 'Ç', 'È', 'É', // 0x80..0x87
    'Ê', 'Ë', 'Ì', 'Í', 'Î', 'Ï', 'Ò', 'Ó', // 0x88..0x8F
    'Ô', 'Ö', 'Ù', 'Ú', 'Û', 'Ü', 'ß', 'à', // 0x90..0x97
    'á', 'â', 'ä', 'æ', 'ç', 'è', 'é', 'ê', // 0x98..0x9F
    'ë', 'ì', 'í', 'î', 'ï', 'ò', 'ó', 'ô', // 0xA0..0xA7
    'ö', 'ù', 'ú', 'û', 'ü', 'Ñ', 'ñ', '¿', // 0xA8..0xAF
];

/// Decode a single GTA SA 8-bit byte to a Unicode character.
#[inline]
pub fn decode_byte(b: u8) -> char {
    match b {
        0x20..=0x7E => b as char,
        0x80..=0xAF => EXTENDED_TABLE[(b - 0x80) as usize],
        _ => char::from_u32(PUA_BASE + b as u32).unwrap_or('\u{FFFD}'),
    }
}

/// Encode a single Unicode character to a GTA SA 8-bit byte, if supported.
#[inline]
pub fn encode_char(ch: char) -> Option<u8> {
    let code = ch as u32;
    if (0x20..=0x7E).contains(&code) {
        return Some(code as u8);
    }
    if (PUA_BASE..=PUA_BASE + 0xFF).contains(&code) {
        return Some((code - PUA_BASE) as u8);
    }
    EXTENDED_TABLE
        .iter()
        .position(|&mapped| mapped == ch)
        .map(|idx| 0x80 + idx as u8)
}

/// Decode a raw GTA SA 8-bit byte slice (without NUL terminator) into UTF-8 `String`.
pub fn decode_gtasa(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        out.push(decode_byte(b));
    }
    out
}

/// Encode a UTF-8 string into GTA SA 8-bit bytes (without NUL terminator).
pub fn encode_gtasa(text: &str) -> Result<Vec<u8>, CharsetError> {
    let mut out = Vec::with_capacity(text.len());
    for (index, ch) in text.chars().enumerate() {
        match encode_char(ch) {
            Some(b) => out.push(b),
            None => {
                return Err(CharsetError::UnsupportedChar {
                    ch,
                    code: ch as u32,
                    index,
                })
            }
        }
    }
    Ok(out)
}

/// Normalize common typographic Unicode punctuation into ASCII equivalents
/// safe for GTA San Andreas's 8-bit font table.
pub fn normalize_for_gtasa(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '“' | '”' | '„' => out.push('"'),
            '‘' | '’' | '‚' => out.push('\''),
            '–' | '—' | '−' => out.push('-'),
            '…' => out.push_str("..."),
            '\u{00A0}' => out.push(' '),
            '\r' => {}
            '\n' => out.push_str("~n~"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_all_256_bytes_except_nul() {
        for b in 1u8..=255u8 {
            let decoded = decode_gtasa(&[b]);
            let encoded = encode_gtasa(&decoded).expect("roundtrip byte");
            assert_eq!(encoded, vec![b], "mismatch for byte 0x{b:02x}");
        }
    }

    #[test]
    fn decodes_observed_european_samples() {
        assert_eq!(decode_gtasa(b"Fran\x9cois"), "François");
        assert_eq!(decode_gtasa(b"Tintor\x9e"), "Tintoré");
        assert_eq!(decode_gtasa(b"na\xa4ve"), "naïve");
        assert_eq!(decode_gtasa(b"g\xacero"), "güero");
        assert_eq!(decode_gtasa(b"SE\xadAL"), "SEÑAL");
    }

    #[test]
    fn rejects_emoji_and_normalizes_smart_quotes() {
        assert!(encode_gtasa("Hello 😀").is_err());
        assert_eq!(normalize_for_gtasa("“Hello”—world…"), "\"Hello\"-world...");
    }
}
