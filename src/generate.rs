//! Password generation using the Windows CSPRNG and `tr`-style character sets.
//!
//! Unix pass pipes `/dev/urandom` through `tr -dc "$CHARACTER_SET"`. This
//! module expands the same POSIX classes and ranges, then samples uniformly
//! with rejection sampling so every character is equally likely.

use crate::config::Config;
use crate::error::{PassError, Result};
use crate::rng;
use crate::secret::SecretString;

pub fn generate(cfg: &Config, length: usize, no_symbols: bool) -> Result<SecretString> {
    let spec = if no_symbols {
        &cfg.character_set_no_symbols
    } else {
        &cfg.character_set
    };
    let alphabet = expand_character_set(spec)?;
    if alphabet.is_empty() {
        return Err(PassError::msg("Error: password character set is empty."));
    }

    let mut password = String::with_capacity(length);
    // Rejection sampling: discard random bytes that would bias the modulo.
    let limit = 256 - (256 % alphabet.len());
    let mut buf = [0u8; 64];
    while password.len() < length {
        rng::fill_result(&mut buf)?;
        for byte in buf {
            if password.len() == length {
                break;
            }
            let value = byte as usize;
            if value < limit {
                password.push(alphabet[value % alphabet.len()]);
            }
        }
    }
    Ok(SecretString::new(password))
}

/// Expand a `tr`-style set such as `[:punct:][:alnum:]` or `A-Za-z0-9`.
pub fn expand_character_set(spec: &str) -> Result<Vec<char>> {
    let mut chars = Vec::new();
    let bytes = spec.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if spec[i..].starts_with("[:") {
            if let Some(end) = spec[i + 2..].find(":]") {
                let class = &spec[i + 2..i + 2 + end];
                chars.extend(posix_class(class)?);
                i += 2 + end + 2;
                continue;
            }
        }
        // Range like a-z, but only when the dash is between two characters
        // and is not the last character of the spec.
        if i + 2 < bytes.len() && bytes[i + 1] == b'-' && bytes[i + 2] != b']' {
            let start = spec[i..].chars().next().unwrap();
            let end = spec[i + 2..].chars().next().unwrap();
            if start <= end && start.is_ascii() && end.is_ascii() {
                for code in (start as u8)..=(end as u8) {
                    chars.push(code as char);
                }
                i += 1 + 1 + end.len_utf8();
                continue;
            }
        }
        let ch = spec[i..].chars().next().unwrap();
        chars.push(ch);
        i += ch.len_utf8();
    }
    chars.sort();
    chars.dedup();
    Ok(chars)
}

fn posix_class(name: &str) -> Result<Vec<char>> {
    let chars: Vec<char> = match name {
        "alnum" => ('0'..='9').chain('A'..='Z').chain('a'..='z').collect(),
        "alpha" => ('A'..='Z').chain('a'..='z').collect(),
        "digit" => ('0'..='9').collect(),
        "lower" => ('a'..='z').collect(),
        "upper" => ('A'..='Z').collect(),
        "xdigit" => ('0'..='9').chain('A'..='F').chain('a'..='f').collect(),
        "punct" => r##"!"#$%&'()*+,-./:;<=>?@[\]^_`{|}~"##.chars().collect(),
        "space" => vec![' ', '\t', '\n', '\r', '\x0b', '\x0c'],
        "blank" => vec![' ', '\t'],
        "graph" => (0x21u8..=0x7e).map(|b| b as char).collect(),
        "print" => (0x20u8..=0x7e).map(|b| b as char).collect(),
        "cntrl" => (0x00u8..=0x1f)
            .chain(std::iter::once(0x7f))
            .map(|b| b as char)
            .collect(),
        other => {
            return Err(PassError::msg(format!(
                "Error: unknown character class [:{other}:]."
            )));
        }
    };
    Ok(chars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alnum_has_62_chars() {
        let set = expand_character_set("[:alnum:]").unwrap();
        assert_eq!(set.len(), 62);
    }

    #[test]
    fn default_set_includes_punct_and_alnum() {
        let set = expand_character_set("[:punct:][:alnum:]").unwrap();
        assert!(set.contains(&'A'));
        assert!(set.contains(&'!'));
        assert!(!set.contains(&' '));
    }

    #[test]
    fn ranges_expand() {
        let set = expand_character_set("a-c").unwrap();
        assert_eq!(set, vec!['a', 'b', 'c']);
    }
}
