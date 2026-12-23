//! `pass find` / `pass search`.

use crate::config::Config;
use crate::error::{PassError, Result};
use crate::tree;

pub fn run(cfg: &Config, args: &[String]) -> Result<i32> {
    if args.is_empty() {
        return Err(PassError::msg("Usage: pass find pass-names..."));
    }
    if !cfg.store_dir.is_dir() {
        return Err(PassError::msg(
            "Error: password store is empty. Try \"pass init\".",
        ));
    }
    tree::print_find(&cfg.store_dir, args)?;
    Ok(0)
}
