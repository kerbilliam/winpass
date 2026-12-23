//! `pass git`.

use crate::config::Config;
use crate::error::Result;
use crate::git::Git;
use crate::process::Tools;

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    let mut git = Git::new(cfg, tools);
    if args.first().map(|s| s.as_str()) == Some("init") {
        git.init_store()?;
        return Ok(0);
    }
    git.passthrough(args)
}
