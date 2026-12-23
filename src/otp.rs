//! One-time passwords: Base32 secrets, `otpauth://` URIs, HOTP, and TOTP.
//!
//! This module is an independent implementation of the public standards:
//!
//! * RFC 4226 — HOTP, the counter-based HMAC one-time password
//! * RFC 6238 — TOTP, HOTP keyed by Unix time instead of a counter
//! * RFC 4648 — Base32, the alphabet used by authenticator secrets
//! * Google Authenticator Key Uri Format — `otpauth://totp/...` and
//!   `otpauth://hotp/...`
//!
//! A password-store entry keeps the token as one `otpauth://` line. The line
//! may stand alone or sit next to a password. Some clients prefix it with
//! `otp:` or `otpauth:`; those prefixes are preserved when a HOTP counter is
//! rewritten.
//!
//! Secrets never appear on a command line. Callers decrypt a store entry,
//! parse the URI here, and encrypt the updated text again.

use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Sha256, Sha512};

use crate::error::{PassError, Result};
use crate::secret::{SecretBytes, SecretString};

/// Hash used by the HMAC in HOTP/TOTP. SHA1 is the Key Uri Format default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    Sha1,
    Sha256,
    Sha512,
}

impl Algorithm {
    fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_uppercase().as_str() {
            "SHA1" | "SHA-1" => Ok(Self::Sha1),
            "SHA256" | "SHA-256" => Ok(Self::Sha256),
            "SHA512" | "SHA-512" => Ok(Self::Sha512),
            other => Err(PassError::msg(format!(
                "Error: unsupported OTP algorithm '{other}'."
            ))),
        }
    }
}

/// Counter-based or time-based token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtpType {
    Totp,
    Hotp,
}

/// Parsed `otpauth://` URI. The secret bytes are wiped on drop.
#[derive(Clone)]
pub struct OtpUri {
    pub otp_type: OtpType,
    pub label: String,
    pub issuer: Option<String>,
    pub account: Option<String>,
    pub secret: SecretBytes,
    pub algorithm: Algorithm,
    pub digits: u32,
    pub period: u64,
    pub counter: u64,
    /// Original URI text, used when printing `pass otp uri`.
    pub raw: String,
}

/// A located OTP line inside a decrypted password file.
pub struct OtpLine {
    /// Text before the URI, such as `otp: `. Empty when the line is only a URI.
    pub prefix: String,
    pub uri: OtpUri,
    pub line_index: usize,
}

/// Decode an RFC 4648 Base32 secret. Padding and spaces are optional.
pub fn decode_base32(secret: &str) -> Result<SecretBytes> {
    let cleaned: String = secret
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if cleaned.is_empty() {
        return Err(PassError::msg("Error: OTP secret is empty."));
    }

    let mut bits: u32 = 0;
    let mut bit_count: u32 = 0;
    let mut out = Vec::new();
    for ch in cleaned.chars() {
        let value = match ch {
            'A'..='Z' => ch as u32 - 'A' as u32,
            '2'..='7' => ch as u32 - '2' as u32 + 26,
            _ => {
                return Err(PassError::msg("Error: OTP secret is not valid Base32."));
            }
        };
        bits = (bits << 5) | value;
        bit_count += 5;
        if bit_count >= 8 {
            bit_count -= 8;
            out.push((bits >> bit_count) as u8);
            bits &= (1 << bit_count) - 1;
        }
    }
    Ok(SecretBytes::new(out))
}

/// Parse and validate an `otpauth://` URI according to the Key Uri Format.
pub fn parse_uri(uri: &str) -> Result<OtpUri> {
    let uri = uri.trim();
    let rest = uri
        .strip_prefix("otpauth://")
        .or_else(|| uri.strip_prefix("OTPAUTH://"))
        .ok_or_else(|| PassError::msg("Error: OTP URI must start with otpauth://."))?;

    let (typ_and_label, query) = rest
        .split_once('?')
        .ok_or_else(|| PassError::msg("Error: OTP URI is missing the secret parameter."))?;
    let (typ, label_enc) = typ_and_label.split_once('/').unwrap_or((typ_and_label, ""));
    let otp_type = match typ.to_ascii_lowercase().as_str() {
        "totp" => OtpType::Totp,
        "hotp" => OtpType::Hotp,
        _ => {
            return Err(PassError::msg("Error: OTP URI type must be totp or hotp."));
        }
    };

    let label = percent_decode(label_enc);
    let (issuer_from_label, account) = split_label(&label);

    let mut secret_b32: Option<String> = None;
    let mut issuer = issuer_from_label;
    let mut algorithm = Algorithm::Sha1;
    let mut digits = 6u32;
    let mut period = 30u64;
    let mut counter = 0u64;
    let mut saw_counter = false;

    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = key.to_ascii_lowercase();
        let value = percent_decode(&value.replace('+', " "));
        match key.as_str() {
            "secret" => secret_b32 = Some(value),
            "issuer" => issuer = Some(value),
            "algorithm" => algorithm = Algorithm::parse(&value)?,
            "digits" => {
                digits = value
                    .parse()
                    .map_err(|_| PassError::msg("Error: OTP digits must be a positive integer."))?;
                if digits == 0 {
                    return Err(PassError::msg(
                        "Error: OTP digits must be a positive integer.",
                    ));
                }
            }
            "period" => {
                period = value
                    .parse()
                    .map_err(|_| PassError::msg("Error: OTP period must be a positive integer."))?;
                if period == 0 {
                    return Err(PassError::msg(
                        "Error: OTP period must be a positive integer.",
                    ));
                }
            }
            "counter" => {
                counter = value.parse().map_err(|_| {
                    PassError::msg("Error: HOTP counter must be a non-negative integer.")
                })?;
                saw_counter = true;
            }
            _ => {}
        }
    }

    let secret_b32 = secret_b32
        .ok_or_else(|| PassError::msg("Error: OTP URI is missing the secret parameter."))?;
    let secret = decode_base32(&secret_b32)?;
    if secret.as_slice().is_empty() {
        return Err(PassError::msg("Error: OTP secret decoded to zero bytes."));
    }
    if label.trim().is_empty() {
        return Err(PassError::msg("Error: OTP URI is missing a label."));
    }
    if otp_type == OtpType::Hotp && !saw_counter {
        return Err(PassError::msg(
            "Error: HOTP URI is missing the counter parameter.",
        ));
    }

    Ok(OtpUri {
        otp_type,
        label,
        issuer,
        account,
        secret,
        algorithm,
        digits,
        period,
        counter,
        raw: uri.to_string(),
    })
}

/// Build a TOTP URI from a raw Base32 secret, as `pass otp insert --secret` does.
pub fn uri_from_secret(
    secret: &str,
    issuer: Option<&str>,
    account: Option<&str>,
) -> Result<String> {
    if issuer.unwrap_or("").is_empty() && account.unwrap_or("").is_empty() {
        return Err(PassError::msg(
            "Error: --secret requires --issuer and/or --account.",
        ));
    }
    let secret = normalize_base32_secret(secret)?;
    let issuer_enc = issuer.filter(|s| !s.is_empty()).map(percent_encode);
    let account_enc = account.filter(|s| !s.is_empty()).map(percent_encode);
    let label = match (&issuer_enc, &account_enc) {
        (Some(issuer), Some(account)) => format!("{issuer}:{account}"),
        (Some(issuer), None) => issuer.clone(),
        (None, Some(account)) => account.clone(),
        (None, None) => unreachable!(),
    };
    let mut uri = format!("otpauth://totp/{label}?secret={secret}");
    if let Some(issuer) = issuer_enc {
        uri.push_str("&issuer=");
        uri.push_str(&issuer);
    }
    parse_uri(&uri)?;
    Ok(uri)
}

/// Convert a URI label into a pass name: `issuer/account`, or just the label.
pub fn pass_name_from_uri(uri: &OtpUri) -> String {
    match (&uri.issuer, &uri.account) {
        (Some(issuer), Some(account)) if !issuer.is_empty() && !account.is_empty() => {
            format!("{issuer}/{account}")
        }
        (_, Some(account)) if !account.is_empty() => account.clone(),
        (Some(issuer), _) if !issuer.is_empty() => issuer.clone(),
        _ => uri.label.replace(':', "/"),
    }
}

/// Find the first OTP URI in a decrypted password file.
pub fn find_otp_line(text: &str) -> Result<OtpLine> {
    for (index, line) in text.lines().enumerate() {
        if let Some((prefix, uri_text)) = split_otp_line(line) {
            let uri = parse_uri(uri_text)?;
            return Ok(OtpLine {
                prefix,
                uri,
                line_index: index,
            });
        }
    }
    Err(PassError::msg(
        "Error: no otpauth:// URI found in this entry.",
    ))
}

/// Replace or append an OTP URI, keeping any `otp:` / `otpauth:` prefix.
pub fn upsert_otp_line(text: &str, uri: &str, replace_existing: bool) -> Result<SecretString> {
    let mut lines: Vec<String> = if text.is_empty() {
        Vec::new()
    } else {
        text.lines().map(|line| line.to_string()).collect()
    };

    if let Some(existing) = lines.iter().position(|line| split_otp_line(line).is_some()) {
        if !replace_existing {
            return Err(PassError::msg(
                "Error: an OTP URI already exists in this entry.",
            ));
        }
        let prefix = split_otp_line(&lines[existing])
            .map(|(prefix, _)| prefix)
            .unwrap_or_default();
        lines[existing] = format!("{prefix}{uri}");
    } else if lines.is_empty() {
        lines.push(uri.to_string());
    } else {
        lines.push(uri.to_string());
    }

    let mut out = lines.join("\n");
    out.push('\n');
    Ok(SecretString::new(out))
}

/// Rewrite the HOTP counter in a stored file after a successful code.
pub fn replace_hotp_counter(text: &str, line: &OtpLine, new_counter: u64) -> SecretString {
    let updated_uri = set_query_param(&line.uri.raw, "counter", &new_counter.to_string());
    let mut lines: Vec<String> = text.lines().map(|item| item.to_string()).collect();
    if let Some(slot) = lines.get_mut(line.line_index) {
        *slot = format!("{}{updated_uri}", line.prefix);
    }
    let mut out = lines.join("\n");
    if text.ends_with('\n') || !out.is_empty() {
        out.push('\n');
    }
    SecretString::new(out)
}

/// Generate the current TOTP or HOTP code for a parsed URI.
pub fn generate_code(uri: &OtpUri, unix_time: u64) -> Result<String> {
    let counter = match uri.otp_type {
        OtpType::Totp => unix_time / uri.period,
        OtpType::Hotp => uri.counter,
    };
    hotp(uri.secret.as_slice(), counter, uri.digits, uri.algorithm)
}

/// HOTP from RFC 4226: HMAC the 8-byte counter, then dynamic truncation.
pub fn hotp(secret: &[u8], counter: u64, digits: u32, algorithm: Algorithm) -> Result<String> {
    let message = counter.to_be_bytes();
    let hmac = hmac_digest(algorithm, secret, &message)?;
    let offset = (hmac[hmac.len() - 1] & 0x0f) as usize;
    if offset + 4 > hmac.len() {
        return Err(PassError::msg("Error: OTP HMAC output was too short."));
    }
    let bin = u32::from_be_bytes([
        hmac[offset] & 0x7f,
        hmac[offset + 1],
        hmac[offset + 2],
        hmac[offset + 3],
    ]);
    let modulo = 10u32.pow(digits);
    Ok(format!("{:0width$}", bin % modulo, width = digits as usize))
}

fn hmac_digest(algorithm: Algorithm, key: &[u8], message: &[u8]) -> Result<Vec<u8>> {
    // HMAC accepts a key of any length. The `new_from_slice` error path is
    // therefore unreachable for these algorithms, but it is still handled.
    match algorithm {
        Algorithm::Sha1 => {
            let mut mac = Hmac::<Sha1>::new_from_slice(key)
                .map_err(|_| PassError::msg("Error: could not initialize HMAC-SHA1."))?;
            mac.update(message);
            Ok(mac.finalize().into_bytes().to_vec())
        }
        Algorithm::Sha256 => {
            let mut mac = Hmac::<Sha256>::new_from_slice(key)
                .map_err(|_| PassError::msg("Error: could not initialize HMAC-SHA256."))?;
            mac.update(message);
            Ok(mac.finalize().into_bytes().to_vec())
        }
        Algorithm::Sha512 => {
            let mut mac = Hmac::<Sha512>::new_from_slice(key)
                .map_err(|_| PassError::msg("Error: could not initialize HMAC-SHA512."))?;
            mac.update(message);
            Ok(mac.finalize().into_bytes().to_vec())
        }
    }
}

fn split_label(label: &str) -> (Option<String>, Option<String>) {
    if let Some((issuer, account)) = label.split_once(':') {
        let account = account.trim_start();
        (
            if issuer.is_empty() {
                None
            } else {
                Some(issuer.to_string())
            },
            if account.is_empty() {
                None
            } else {
                Some(account.to_string())
            },
        )
    } else if label.is_empty() {
        (None, None)
    } else {
        (None, Some(label.to_string()))
    }
}

fn split_otp_line(line: &str) -> Option<(String, &str)> {
    let trimmed = line.trim();
    if trimmed.to_ascii_lowercase().starts_with("otpauth://") {
        let start = line
            .find("otpauth://")
            .or_else(|| line.find("OTPAUTH://"))?;
        return Some((line[..start].to_string(), line[start..].trim()));
    }

    // Prefixed forms used by passff and YAML-style entries:
    //   otp: otpauth://...
    //   otpauth: otpauth://...
    let lower = trimmed.to_ascii_lowercase();
    for key in ["otpauth:", "otp:"] {
        if let Some(rest) = lower.strip_prefix(key) {
            let prefix_len = trimmed.len() - rest.len();
            let after = trimmed[prefix_len..].trim_start();
            if after.to_ascii_lowercase().starts_with("otpauth://") {
                let prefix = format!("{} ", &trimmed[..prefix_len]);
                return Some((prefix, after));
            }
        }
    }
    None
}

fn normalize_base32_secret(secret: &str) -> Result<String> {
    let cleaned: String = secret
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    decode_base32(&cleaned)?;
    Ok(cleaned)
}

fn set_query_param(uri: &str, key: &str, value: &str) -> String {
    let Some((base, query)) = uri.split_once('?') else {
        return format!("{uri}?{key}={value}");
    };
    let mut parts: Vec<String> = Vec::new();
    let mut replaced = false;
    for pair in query.split('&') {
        let name = pair.split_once('=').map(|(k, _)| k).unwrap_or(pair);
        if name.eq_ignore_ascii_case(key) {
            parts.push(format!("{key}={value}"));
            replaced = true;
        } else if !pair.is_empty() {
            parts.push(pair.to_string());
        }
    }
    if !replaced {
        parts.push(format!("{key}={value}"));
    }
    format!("{base}?{}", parts.join("&"))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode(input: &str) -> String {
    let mut out = String::new();
    for byte in input.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(*byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn from_hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Current Unix time in seconds, used as the TOTP clock.
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RFC_SECRET_SHA1: &[u8] = b"12345678901234567890";
    const RFC_SECRET_SHA256: &[u8] = b"12345678901234567890123456789012";
    const RFC_SECRET_SHA512: &[u8] =
        b"1234567890123456789012345678901234567890123456789012345678901234";

    #[test]
    fn rfc4226_hotp_vectors() {
        let expected = [
            "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583",
            "399871", "520489",
        ];
        for (counter, code) in expected.iter().enumerate() {
            let got = hotp(RFC_SECRET_SHA1, counter as u64, 6, Algorithm::Sha1).unwrap();
            assert_eq!(&got, code, "counter {counter}");
        }
    }

    #[test]
    fn rfc6238_totp_vectors() {
        let cases = [
            (59, Algorithm::Sha1, RFC_SECRET_SHA1, "94287082"),
            (59, Algorithm::Sha256, RFC_SECRET_SHA256, "46119246"),
            (59, Algorithm::Sha512, RFC_SECRET_SHA512, "90693936"),
            (1111111109, Algorithm::Sha1, RFC_SECRET_SHA1, "07081804"),
            (1234567890, Algorithm::Sha1, RFC_SECRET_SHA1, "89005924"),
            (2000000000, Algorithm::Sha1, RFC_SECRET_SHA1, "69279037"),
        ];
        for (time, alg, secret, code) in cases {
            let counter = time / 30;
            let got = hotp(secret, counter, 8, alg).unwrap();
            assert_eq!(got, code, "time {time}");
        }
    }

    #[test]
    fn parse_totp_uri() {
        let uri = parse_uri(
            "otpauth://totp/Example:alice@google.com?secret=JBSWY3DPEHPK3PXP&issuer=Example",
        )
        .unwrap();
        assert_eq!(uri.otp_type, OtpType::Totp);
        assert_eq!(uri.digits, 6);
        assert_eq!(uri.period, 30);
        assert_eq!(uri.issuer.as_deref(), Some("Example"));
        assert_eq!(pass_name_from_uri(&uri), "Example/alice@google.com");
    }

    #[test]
    fn hotp_requires_counter() {
        assert!(parse_uri("otpauth://hotp/Example:alice?secret=JBSWY3DPEHPK3PXP").is_err());
    }

    #[test]
    fn finds_prefixed_otp_line() {
        let text =
            "password\notp: otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&issuer=Example\n";
        let line = find_otp_line(text).unwrap();
        assert_eq!(line.prefix, "otp: ");
        assert_eq!(line.line_index, 1);
    }

    #[test]
    fn base32_hello_vector() {
        // Key Uri Format example: JBSWY3DPEHPK3PXP decodes to Hello! + deadbeef.
        let decoded = decode_base32("JBSWY3DPEHPK3PXP").unwrap();
        assert_eq!(
            decoded.as_slice(),
            &[b'H', b'e', b'l', b'l', b'o', b'!', 0xDE, 0xAD, 0xBE, 0xEF]
        );
    }
}
