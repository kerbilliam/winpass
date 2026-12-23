//! `pass rm` / `pass remove` / `pass delete`.

use crate::cli;
use crate::config::Config;
use crate::console;
use crate::error::{PassError, Result};
use crate::fs;
use crate::git::Git;
use crate::paths;
use crate::process::Tools;

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    let opts = cli::parse_rm(args)?;
    paths::check_sneaky_path(&opts.name)?;

    let name = paths::normalize_pass_name(&opts.name);
    let dir = paths::dir_path(cfg, &name)?;
    let file = paths::entry_path(cfg, &name)?;

    let target = if paths::had_trailing_slash(&opts.name) || !file.is_file() {
        dir.clone()
    } else {
        file.clone()
    };

    if !target.exists() {
        return Err(PassError::msg(format!(
            "Error: {} is not in the password store.",
            opts.name
        )));
    }

    if target.is_dir() && !opts.recursive {
        return Err(PassError::msg(format!(
            "Error: {} is a directory. Use `pass rm -r {}`.",
            opts.name, opts.name
        )));
    }

    if !opts.force {
        let prompt = format!("Are you sure you would like to delete {}?", opts.name);
        if !console::yesno(&prompt)? {
            return Err(PassError::msg(""));
        }
    }

    if target.is_dir() {
        std::fs::remove_dir_all(&target)
            .map_err(|e| PassError::io(format!("Could not remove {}", target.display()), e))?;
        println!("removed '{}'", target.display());
    } else {
        std::fs::remove_file(&target)
            .map_err(|e| PassError::io(format!("Could not remove {}", target.display()), e))?;
        println!("removed '{}'", target.display());
    }

    let mut git = Git::new(cfg, tools);
    git.rm_and_commit(&target, &format!("Remove {} from store.", opts.name))?;

    if let Some(parent) = target.parent() {
        fs::remove_empty_parents(parent, &cfg.store_dir);
    }
    Ok(0)
}
