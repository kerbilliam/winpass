//! Walking the password store and resolving a pass name to a file or folder.

use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::error::{PassError, Result};
use crate::fs;
use crate::paths;

#[derive(Debug)]
pub enum Target {
    Entry(PathBuf),
    Directory(PathBuf),
    Missing,
}

pub fn resolve(cfg: &Config, pass_name: &str) -> Result<Target> {
    paths::check_sneaky_path(pass_name)?;
    if pass_name.is_empty() {
        if cfg.store_dir.is_dir() {
            return Ok(Target::Directory(cfg.store_dir.clone()));
        }
        return Ok(Target::Missing);
    }

    let entry = paths::entry_path(cfg, pass_name)?;
    let dir = paths::dir_path(cfg, pass_name)?;

    // A trailing slash forces directory semantics, matching Unix pass.
    if paths::had_trailing_slash(pass_name) {
        if dir.is_dir() {
            return Ok(Target::Directory(dir));
        }
        return Ok(Target::Missing);
    }

    if entry.is_file() {
        return Ok(Target::Entry(entry));
    }
    if dir.is_dir() {
        return Ok(Target::Directory(dir));
    }
    Ok(Target::Missing)
}

/// All `.gpg` files in the store, skipping `.git` and `.extensions`.
pub fn all_entries(cfg: &Config) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    walk_gpg(&cfg.store_dir, &mut files)?;
    files.sort();
    Ok(files)
}

fn walk_gpg(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let entries = std::fs::read_dir(dir)
        .map_err(|e| PassError::io(format!("Could not list {}", dir.display()), e))?;
    for entry in entries {
        let entry = entry.map_err(|e| PassError::io("Could not read directory entry", e))?;
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == ".git" || name_str == ".extensions" {
            continue;
        }
        if fs::is_reparse_point(&path) && path.is_dir() {
            // Follow directory links the way `find -L` does for grep, but do
            // not recurse into `.git`.
            if path.is_dir() {
                walk_gpg(&path, files)?;
            }
            continue;
        }
        if path.is_dir() {
            walk_gpg(&path, files)?;
        } else if name_str.to_ascii_lowercase().ends_with(".gpg") {
            files.push(path);
        }
    }
    Ok(())
}

/// Copy a file or directory tree.
pub fn copy_recursive(from: &Path, to: &Path) -> Result<()> {
    if from.is_file() {
        if let Some(parent) = to.parent() {
            fs::mkdir_p(parent)?;
        }
        std::fs::copy(from, to)
            .map_err(|e| PassError::io(format!("Could not copy {}", from.display()), e))?;
        return Ok(());
    }
    fs::mkdir_p(to)?;
    for entry in std::fs::read_dir(from)
        .map_err(|e| PassError::io(format!("Could not list {}", from.display()), e))?
    {
        let entry = entry.map_err(|e| PassError::io("Could not read directory entry", e))?;
        copy_recursive(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}
