//! `pass insert` / `pass add`.

use crate::cli;
use crate::config::Config;
use crate::console;
use crate::encoding::ensure_trailing_newline;
use crate::error::{PassError, Result};
use crate::fs;
use crate::git::Git;
use crate::gpg::Gpg;
use crate::paths;
use crate::process::Tools;
use crate::recipients;
use crate::secret::SecretString;

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    let opts = cli::parse_insert(args)?;
    paths::check_sneaky_path(&opts.name)?;
    let name = paths::normalize_pass_name(&opts.name);
    let passfile = paths::entry_path(cfg, &name)?;

    if !opts.force && passfile.exists() {
        let prompt = format!("An entry already exists for {name}. Overwrite it?");
        if !console::yesno(&prompt)? {
            return Err(PassError::msg(""));
        }
    }

    let parent_name = paths::parent_pass_name(&name);
    let parent_dir = paths::dir_path(cfg, &parent_name)?;
    fs::mkdir_p_verbose(&parent_dir)?;

    let mut gpg = Gpg::new(cfg, tools);
    let recipients = recipients::load_recipients(cfg, &mut gpg, &parent_name)?;

    let plaintext = if opts.multiline {
        let prompt = format!("Enter contents of {name} and press Ctrl+Z then Enter when finished:");
        console::read_password_multiline(&prompt)?
    } else if !opts.echo {
        loop {
            let password =
                console::read_password_line(&format!("Enter password for {name}: "), false)?;
            let again =
                console::read_password_line(&format!("Retype password for {name}: "), false)?;
            if password.as_str() == again.as_str() {
                break ensure_trailing_newline(&password);
            }
            return Err(PassError::msg("Error: the entered passwords do not match."));
        }
    } else {
        let password = console::read_password_line(&format!("Enter password for {name}: "), true)?;
        ensure_trailing_newline(&password)
    };

    // Multiline content is stored as typed, after encoding normalization.
    let to_store = if opts.multiline {
        crate::encoding::normalize_password_text(plaintext.as_str())
    } else {
        plaintext
    };

    gpg.encrypt_to_file(&recipients, &to_store, &passfile)?;

    let mut git = Git::new(cfg, tools);
    git.add_and_commit(
        &passfile,
        &format!("Add given password for {name} to store."),
    )?;
    Ok(0)
}

#[allow(dead_code)]
fn _keep(_: SecretString) {}
