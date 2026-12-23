//! Password-store path handling.
//!
//! A *pass name* is the user-facing identifier, always written with `/`
//! separators: `Email/alice@example.com`. The *filesystem path* uses the
//! native Windows separator and appends `.gpg` for encrypted entries.
//!
//! Security rules:
//!
//! * Reject `..` path segments ("sneaky paths" in the original source).
//! * Reject absolute names and drive prefixes.
//! * After joining, confirm the result still lives under the store root.

use std::path::{Component, Path, PathBuf};

use crate::config::Config;
use crate::error::{PassError, Result};

/// Normalize a user-supplied pass name to `/` separators and no trailing slash
/// (except when the caller needs to remember that a trailing slash was present).
pub fn normalize_pass_name(name: &str) -> String {
    let replaced = name.replace('\\', "/");
    replaced.trim_end_matches('/').to_string()
}

pub fn had_trailing_slash(name: &str) -> bool {
    name.ends_with('/') || name.ends_with('\\')
}

/// Reject `..`, absolute paths, and other names that could escape the store.
pub fn check_sneaky_path(name: &str) -> Result<()> {
    if name.is_empty() {
        return Ok(());
    }

    let normalized = name.replace('\\', "/");
    if normalized.starts_with('/') || normalized.starts_with("//") {
        return Err(sneaky());
    }
    // `C:foo` or `C:\foo` would ignore the store directory on Windows.
    if normalized.len() >= 2 && normalized.as_bytes()[1] == b':' {
        return Err(sneaky());
    }

    for segment in normalized.split('/') {
        if segment == ".." {
            return Err(sneaky());
        }
    }
    Ok(())
}

pub fn check_sneaky_paths<'a, I>(names: I) -> Result<()>
where
    I: IntoIterator<Item = &'a str>,
{
    for name in names {
        check_sneaky_path(name)?;
    }
    Ok(())
}

fn sneaky() -> PassError {
    PassError::msg("Error: You've attempted to pass a sneaky path to pass. Go home.")
}

/// Directory inside the store for a pass name. Empty name means the store root.
pub fn dir_path(cfg: &Config, pass_name: &str) -> Result<PathBuf> {
    check_sneaky_path(pass_name)?;
    let name = normalize_pass_name(pass_name);
    let path = if name.is_empty() {
        cfg.store_dir.clone()
    } else {
        join_store(&cfg.store_dir, &name)
    };
    ensure_inside_store(&cfg.store_dir, &path)?;
    Ok(path)
}

/// Encrypted file path for a pass name: `<store>/<name>.gpg`.
pub fn entry_path(cfg: &Config, pass_name: &str) -> Result<PathBuf> {
    check_sneaky_path(pass_name)?;
    let name = normalize_pass_name(pass_name);
    if name.is_empty() {
        return Err(PassError::msg("Error: missing pass-name."));
    }
    let mut path = join_store(&cfg.store_dir, &name);
    let mut file_name = path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    file_name.push(".gpg");
    path.set_file_name(file_name);
    ensure_inside_store(&cfg.store_dir, &path)?;
    Ok(path)
}

/// `.gpg-id` path for a store subdirectory. Empty `id_path` is the store root.
pub fn gpg_id_path(cfg: &Config, id_path: &str) -> Result<PathBuf> {
    let dir = dir_path(cfg, id_path)?;
    Ok(dir.join(".gpg-id"))
}

fn join_store(store: &Path, pass_name: &str) -> PathBuf {
    let mut path = store.to_path_buf();
    for segment in pass_name.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        path.push(segment);
    }
    path
}

/// Confirm `path` is the store root or a descendant of it.
///
/// We compare lexically after resolving `.` segments. The store may not exist
/// yet (`pass init`), so this cannot always call `canonicalize`.
pub fn ensure_inside_store(store: &Path, path: &Path) -> Result<()> {
    let store_norm = lexical_normalize(store);
    let path_norm = lexical_normalize(path);
    if path_norm == store_norm || path_norm.starts_with(&store_norm) {
        Ok(())
    } else {
        Err(sneaky())
    }
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Convert a filesystem path under the store back into a pass name.
pub fn pass_name_from_path(store: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(store).unwrap_or(path);
    let mut name = relative.to_string_lossy().replace('\\', "/");
    if let Some(stripped) = name.strip_suffix(".gpg") {
        name = stripped.to_string();
    }
    name
}

/// Parent directory of a pass name, or empty for a top-level entry.
pub fn parent_pass_name(pass_name: &str) -> String {
    let name = normalize_pass_name(pass_name);
    match name.rsplit_once('/') {
        Some((parent, _)) => parent.to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_dotdot() {
        assert!(check_sneaky_path("../secret").is_err());
        assert!(check_sneaky_path("foo/../../etc").is_err());
        assert!(check_sneaky_path("foo/..").is_err());
        assert!(check_sneaky_path("foo..bar").is_ok());
    }

    #[test]
    fn rejects_absolute_and_drive() {
        assert!(check_sneaky_path("/etc/passwd").is_err());
        assert!(check_sneaky_path("C:/Windows").is_err());
        assert!(check_sneaky_path("C:\\Windows").is_err());
    }

    #[test]
    fn normalizes_backslashes() {
        assert_eq!(normalize_pass_name(r"Email\alice"), "Email/alice");
    }
}
