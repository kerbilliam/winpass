//! GPG recipient lookup, `.gpg-id` files, and signature checks.
//!
//! Recipients are resolved in this order:
//!
//! 1. `PASSWORD_STORE_KEY`, if set.
//! 2. The nearest `.gpg-id` walking from the entry's directory up to the
//!    store root.
//!
//! Each non-empty line of `.gpg-id` is a key id. Text after `#` is a comment.
//! Windows editors may have saved that file as UTF-16 or with CRLF endings;
//! the encoding layer normalizes it before parsing.

use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::encoding::decode_metadata_bytes;
use crate::error::{PassError, Result};
use crate::fs;
use crate::gpg::Gpg;
use crate::paths;

pub fn load_recipients(cfg: &Config, gpg: &mut Gpg<'_>, pass_dir: &str) -> Result<Vec<String>> {
    if !cfg.password_store_key.is_empty() {
        return Ok(cfg.password_store_key.clone());
    }

    let gpg_id = find_gpg_id(cfg, pass_dir)?;
    verify_file(cfg, gpg, &gpg_id)?;
    parse_gpg_id(&gpg_id)
}

pub fn find_gpg_id(cfg: &Config, pass_dir: &str) -> Result<PathBuf> {
    let mut current = paths::dir_path(cfg, pass_dir)?;
    loop {
        let candidate = current.join(".gpg-id");
        if candidate.is_file() {
            return Ok(candidate);
        }
        if current == cfg.store_dir {
            break;
        }
        match current.parent() {
            Some(parent) if parent.starts_with(&cfg.store_dir) || parent == cfg.store_dir => {
                current = parent.to_path_buf();
            }
            _ => break,
        }
    }

    Err(PassError::msg(format!(
        "Error: You must run:\n    {} init your-gpg-id\nbefore you may use the password store.\n",
        cfg.program
    )))
}

pub fn parse_gpg_id(path: &Path) -> Result<Vec<String>> {
    let bytes = fs::read_file(path)?;
    let text = decode_metadata_bytes(&bytes)?;
    let mut ids = Vec::new();
    for line in text.lines() {
        let without_comment = line.split('#').next().unwrap_or("").trim();
        if !without_comment.is_empty() {
            ids.push(without_comment.to_string());
        }
    }
    if ids.is_empty() {
        return Err(PassError::msg(format!(
            "Error: {} does not contain a GPG id.",
            path.display()
        )));
    }
    Ok(ids)
}

/// If `PASSWORD_STORE_SIGNING_KEY` is set, require a valid detached signature.
pub fn verify_file(cfg: &Config, gpg: &mut Gpg<'_>, path: &Path) -> Result<()> {
    if cfg.signing_keys.is_empty() {
        return Ok(());
    }
    let sig = PathBuf::from(format!("{}.sig", path.display()));
    if !sig.is_file() {
        return Err(PassError::msg(format!(
            "Signature for {} does not exist.",
            path.display()
        )));
    }
    let status = gpg.verify_status(&sig, path)?;
    let mut fingerprints = Vec::new();
    for line in status.lines() {
        // [GNUPG:] VALIDSIG <fingerprint> ... <primary fingerprint>
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[0] == "[GNUPG:]" && parts[1] == "VALIDSIG" {
            fingerprints.push(parts[2].to_ascii_uppercase());
            if let Some(primary) = parts.last() {
                fingerprints.push(primary.to_ascii_uppercase());
            }
        }
    }

    let wanted: Vec<String> = cfg
        .signing_keys
        .iter()
        .filter(|key| key.len() == 40 && key.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|key| key.to_ascii_uppercase())
        .collect();

    if wanted
        .iter()
        .any(|key| fingerprints.iter().any(|fp| fp == key))
    {
        Ok(())
    } else {
        Err(PassError::msg(format!(
            "Signature for {} is invalid.",
            path.display()
        )))
    }
}

/// Re-encrypt every `.gpg` file under `root` whose recipients no longer match.
pub fn reencrypt_path(cfg: &Config, gpg: &mut Gpg<'_>, root: &Path) -> Result<()> {
    if !root.exists() {
        return Ok(());
    }

    let files = collect_gpg_files(root)?;
    let mut prev_recipients: Option<Vec<String>> = None;
    let mut desired_ids: Vec<String> = Vec::new();

    for passfile in files {
        if fs::is_reparse_point(&passfile) {
            continue;
        }
        let parent = passfile.parent().unwrap_or(root);
        let pass_dir = if parent == cfg.store_dir {
            String::new()
        } else {
            parent
                .strip_prefix(&cfg.store_dir)
                .unwrap_or(parent)
                .to_string_lossy()
                .replace('\\', "/")
        };

        let recipients = load_recipients(cfg, gpg, &pass_dir)?;
        if prev_recipients.as_ref() != Some(&recipients) {
            let expanded = gpg.expand_groups(&recipients)?;
            desired_ids = gpg.recipient_key_ids(&expanded)?;
            prev_recipients = Some(recipients.clone());
        }

        let current_ids = gpg.file_key_ids(&passfile).unwrap_or_default();
        if current_ids != desired_ids {
            let display = paths::pass_name_from_path(&cfg.store_dir, &passfile);
            println!("{display}: reencrypting to {}", desired_ids.join(" "));
            let plaintext = gpg.decrypt_file(&passfile)?;
            gpg.encrypt_to_file(&recipients, &plaintext, &passfile)?;
        }
    }
    Ok(())
}

fn collect_gpg_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    collect_gpg_files_inner(root, &mut files)?;
    files.sort();
    Ok(files)
}

fn collect_gpg_files_inner(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    if dir.is_file() {
        if dir
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("gpg"))
            .unwrap_or(false)
        {
            files.push(dir.to_path_buf());
        }
        return Ok(());
    }
    if !dir.is_dir() {
        return Ok(());
    }

    let entries = std::fs::read_dir(dir)
        .map_err(|e| PassError::io(format!("Could not list {}", dir.display()), e))?;
    for entry in entries {
        let entry = entry.map_err(|e| PassError::io("Could not read directory entry", e))?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == ".git" || name == ".extensions" {
            continue;
        }
        if path.is_dir() {
            collect_gpg_files_inner(&path, files)?;
        } else if name.to_ascii_lowercase().ends_with(".gpg") {
            files.push(path);
        }
    }
    Ok(())
}
