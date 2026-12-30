//! Bytes written as text: hex the way tools print it, and Base64.

use base64::Engine as _;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

const LENIENT: GeneralPurposeConfig =
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
const STANDARD: GeneralPurpose = GeneralPurpose::new(&alphabet::STANDARD, LENIENT);
const URL_SAFE: GeneralPurpose = GeneralPurpose::new(&alphabet::URL_SAFE, LENIENT);

/// What the text can mean, the most likely first.
pub(super) fn bytes_of(text: &str) -> Vec<Vec<u8>> {
    let compact: String = text.split_whitespace().collect();
    let base64 = STANDARD
        .decode(&compact)
        .or_else(|_| URL_SAFE.decode(&compact))
        .ok();
    [hex(text), base64]
        .into_iter()
        .flatten()
        .filter(|bytes| !bytes.is_empty())
        .collect()
}

/// `0a1b`, `0a 1b`, `0A-1B`, `0a:1b`, `0x0a, 0x1b` and `\x0a\x1b`.
fn hex(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let words = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | '-' | '\\'))
        .filter(|word| !word.is_empty());
    for word in words {
        let digits = word
            .strip_prefix("0x")
            .or_else(|| word.strip_prefix("0X"))
            .or_else(|| word.strip_prefix('x'))
            .unwrap_or(word);
        if !digits.len().is_multiple_of(2) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        for at in (0..digits.len()).step_by(2) {
            bytes.push(u8::from_str_radix(&digits[at..at + 2], 16).ok()?);
        }
    }
    Some(bytes)
}
