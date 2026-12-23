//! `pass mv` / `pass cp`.

use std::path::{Path, PathBuf};

use crate::cli;
use crate::config::Config;
use crate::console;
use crate::error::{PassError, Result};
use crate::fs;
use crate::git::Git;
use crate::gpg::Gpg;
use crate::paths;
use crate::process::Tools;
use crate::recipients;
use crate::store;

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String], moving: bool) -> Result<i32> {
    let verb = if moving { "mv" } else { "cp" };
    let opts = cli::parse_mvcp(args, verb)?;
    paths::check_sneaky_paths([opts.old.as_str(), opts.new.as_str()])?;

    let old_name = paths::normalize_pass_name(&opts.old);
    let new_name = paths::normalize_pass_name(&opts.new);

    let old_file = paths::entry_path(cfg, &old_name)?;
    let old_dir = paths::dir_path(cfg, &old_name)?;

    let (old_path, old_is_dir) = if paths::had_trailing_slash(&opts.old) || !old_file.is_file() {
        (old_dir.clone(), true)
    } else {
        (old_file.clone(), false)
    };

    if !old_path.exists() {
        return Err(PassError::msg(format!(
            "Error: {} is not in the password store.",
            opts.old
        )));
    }

    let dest_wants_dir = paths::had_trailing_slash(&opts.new);
    let new_dir = paths::dir_path(cfg, &new_name)?;
    let new_file = if new_name.is_empty() {
        cfg.store_dir.clone()
    } else {
        paths::entry_path(cfg, &new_name)?
    };

    let dest = if old_is_dir || dest_wants_dir || new_dir.is_dir() {
        if dest_wants_dir || new_dir.is_dir() {
            fs::mkdir_p_verbose(&new_dir)?;
            let leaf = old_path.file_name().unwrap_or_default();
            new_dir.join(leaf)
        } else if old_is_dir {
            new_dir.clone()
        } else {
            new_file.clone()
        }
    } else {
        new_file.clone()
    };

    if let Some(parent) = dest.parent() {
        fs::mkdir_p_verbose(parent)?;
    }

    if dest.exists() && !opts.force {
        if !console::stdin_is_terminal() {
            return Err(PassError::msg(format!(
                "Error: {} already exists. Use --force to overwrite.",
                dest.display()
            )));
        }
        let prompt = format!("{} already exists. Overwrite it?", dest.display());
        if !console::yesno(&prompt)? {
            return Err(PassError::msg(""));
        }
        if dest.is_dir() {
            std::fs::remove_dir_all(&dest).ok();
        } else {
            std::fs::remove_file(&dest).ok();
        }
    }

    if moving {
        std::fs::rename(&old_path, &dest).or_else(|_| {
            // Cross-volume rename can fail; copy then delete.
            store::copy_recursive(&old_path, &dest)?;
            if old_path.is_dir() {
                std::fs::remove_dir_all(&old_path)
            } else {
                std::fs::remove_file(&old_path)
            }
            .map_err(|e| PassError::io("Could not finish move", e))
        })?;
        println!("'{}' -> '{}'", old_path.display(), dest.display());
    } else {
        store::copy_recursive(&old_path, &dest)?;
        println!("'{}' -> '{}'", old_path.display(), dest.display());
    }

    let mut gpg = Gpg::new(cfg, tools);
    recipients::reencrypt_path(cfg, &mut gpg, &dest)?;

    let mut git = Git::new(cfg, tools);
    if moving {
        git.rm_and_commit(&old_path, &format!("Remove {}.", opts.old))?;
        git.add_and_commit(&dest, &format!("Rename {} to {}.", opts.old, opts.new))?;
        if let Some(parent) = old_path.parent() {
            fs::remove_empty_parents(parent, &cfg.store_dir);
        }
    } else {
        git.add_and_commit(&dest, &format!("Copy {} to {}.", opts.old, opts.new))?;
    }
    Ok(0)
}

#[allow(dead_code)]
fn _keep(_: PathBuf, _: &Path) {}
