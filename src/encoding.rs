//! Character encoding and newline normalization.
//!
//! Password-store files are a Unix convention: the *plaintext* inside each
//! `.gpg` file is UTF-8 text with LF (`\n`) line endings. Windows tools often
//! disagree:
//!
//! * Notepad may save UTF-16 LE with a BOM and CRLF (`\r\n`) line endings.
//! * Microsoft Edit defaults to UTF-8, but a one-line file is saved with CRLF
//!   on Windows, and the user can convert the buffer to UTF-16 or add a BOM.
//! * The Windows console can deliver UTF-16, the OEM code page, or UTF-8
//!   depending on how the process was started and whether stdin is a pipe.
//!
//! Every path that *reads* a password (decrypt, insert, edit, grep) runs the
//! bytes through [`decode_password_bytes`]. Every path that *writes* a
//! password (encrypt) first calls [`normalize_password_text`]. After that,
//! the rest of the program only ever sees UTF-8 with LF endings.
//!
//! File *names* are a separate problem: Windows APIs use UTF-16, Rust's
//! `OsString` already stores those names without loss, and pass names shown
//! to the user are UTF-8 with `/` separators.

use encoding_rs::{UTF_16BE, UTF_16LE, UTF_8, WINDOWS_1252};

use crate::error::{PassError, Result};
use crate::secret::{SecretBytes, SecretString};

/// Decode arbitrary password bytes into canonical UTF-8 + LF text.
pub fn decode_password_bytes(bytes: &[u8]) -> Result<SecretString> {
    let text = decode_to_utf8(bytes)?;
    Ok(SecretString::new(normalize_newlines(&text)))
}

/// Canonicalize already-decoded text: strip a leftover BOM and force LF.
pub fn normalize_password_text(text: &str) -> SecretString {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    SecretString::new(normalize_newlines(stripped))
}

/// Encode canonical password text as the bytes that will be given to GPG.
///
/// The result is UTF-8 with LF endings and no BOM. A trailing newline is
/// preserved if the caller included one; `insert` and `generate` add one so
/// the store matches Unix `pass`.
pub fn encode_password_bytes(text: &SecretString) -> SecretBytes {
    let normalized = normalize_password_text(text.as_str());
    SecretBytes::new(normalized.as_str().as_bytes().to_vec())
}

/// Decode `.gpg-id` or other store metadata. Metadata is not secret, but it
/// still has to survive Windows editors.
pub fn decode_metadata_bytes(bytes: &[u8]) -> Result<String> {
    let text = decode_to_utf8(bytes)?;
    Ok(normalize_newlines(&text))
}

fn decode_to_utf8(bytes: &[u8]) -> Result<String> {
    if bytes.is_empty() {
        return Ok(String::new());
    }

    // BOMs are unambiguous, so they win over every heuristic.
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return decode_with(UTF_8, &bytes[3..]);
    }
    if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) {
        return Err(PassError::msg(
            "Error: UTF-32 password files are not supported. Re-save the entry as UTF-8.",
        ));
    }
    if bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
        return Err(PassError::msg(
            "Error: UTF-32 password files are not supported. Re-save the entry as UTF-8.",
        ));
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_with(UTF_16LE, &bytes[2..]);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_with(UTF_16BE, &bytes[2..]);
    }

    // UTF-16 LE without a BOM is common when a Windows tool writes "Unicode"
    // text. ASCII characters become `A 00` pairs, so a high proportion of
    // NUL bytes in odd positions is a strong signal.
    if looks_like_utf16le(bytes) {
        return decode_with(UTF_16LE, bytes);
    }
    if looks_like_utf16be(bytes) {
        return decode_with(UTF_16BE, bytes);
    }

    // Strict UTF-8: if the bytes are valid UTF-8, they *are* UTF-8. Password
    // stores created on Linux take this path.
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(text.to_string());
    }

    // Last resort: Windows-1252, the usual ANSI code page for Western
    // Windows installs. This recovers files that were saved as "ANSI".
    decode_with(WINDOWS_1252, bytes)
}

fn decode_with(encoding: &'static encoding_rs::Encoding, bytes: &[u8]) -> Result<String> {
    let (cow, _, had_errors) = encoding.decode(bytes);
    if had_errors {
        return Err(PassError::msg(format!(
            "Error: password data is not valid {} text.",
            encoding.name()
        )));
    }
    Ok(cow.into_owned())
}

fn looks_like_utf16le(bytes: &[u8]) -> bool {
    if bytes.len() < 4 || bytes.len() % 2 != 0 {
        return false;
    }
    let pairs = bytes.len() / 2;
    let nul_high = bytes.chunks_exact(2).filter(|pair| pair[1] == 0).count();
    // ASCII UTF-16 LE has a NUL in every high byte. Require a clear majority
    // so random binary data is not mis-detected.
    nul_high * 2 >= pairs && bytes.iter().any(|&b| b != 0)
}

fn looks_like_utf16be(bytes: &[u8]) -> bool {
    if bytes.len() < 4 || bytes.len() % 2 != 0 {
        return false;
    }
    let pairs = bytes.len() / 2;
    let nul_low = bytes.chunks_exact(2).filter(|pair| pair[0] == 0).count();
    nul_low * 2 >= pairs && bytes.iter().any(|&b| b != 0)
}

/// Convert CRLF and lone CR into LF. Password files never keep `\r`.
pub fn normalize_newlines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(ch);
        }
    }
    out
}

/// Ensure the stored form ends with a newline, matching `echo` in Unix pass.
pub fn ensure_trailing_newline(text: &SecretString) -> SecretString {
    if text.as_str().ends_with('\n') {
        text.clone()
    } else {
        let mut owned = text.as_str().to_string();
        owned.push('\n');
        SecretString::new(owned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_lf_is_unchanged() {
        let decoded = decode_password_bytes(b"secret\nuser: a\n").unwrap();
        assert_eq!(decoded.as_str(), "secret\nuser: a\n");
    }

    #[test]
    fn crlf_becomes_lf() {
        let decoded = decode_password_bytes(b"secret\r\nuser: a\r\n").unwrap();
        assert_eq!(decoded.as_str(), "secret\nuser: a\n");
    }

    #[test]
    fn utf8_bom_is_stripped() {
        let decoded = decode_password_bytes(b"\xEF\xBB\xBFsecret\n").unwrap();
        assert_eq!(decoded.as_str(), "secret\n");
    }

    #[test]
    fn utf16_le_bom_is_decoded() {
        // "Hi\n" as UTF-16 LE with BOM.
        let bytes = b"\xFF\xFEH\x00i\x00\n\x00";
        let decoded = decode_password_bytes(bytes).unwrap();
        assert_eq!(decoded.as_str(), "Hi\n");
    }

    #[test]
    fn utf16_le_crlf_is_decoded() {
        let bytes = b"\xFF\xFEH\x00i\x00\r\x00\n\x00";
        let decoded = decode_password_bytes(bytes).unwrap();
        assert_eq!(decoded.as_str(), "Hi\n");
    }

    #[test]
    fn windows_1252_is_decoded() {
        // 0xE9 is é in Windows-1252 and is not valid UTF-8 by itself.
        let decoded = decode_password_bytes(&[0xE9, b'\n']).unwrap();
        assert_eq!(decoded.as_str(), "é\n");
    }

    #[test]
    fn encode_is_utf8_lf_without_bom() {
        let text = SecretString::new("a\r\nb\r\n".to_string());
        let encoded = encode_password_bytes(&text);
        assert_eq!(encoded.as_slice(), b"a\nb\n");
    }
}
