//! `pass show`, `pass ls`, and the default "no command" listing.

use std::io::{self, Write};

use crate::cli;
use crate::clipboard;
use crate::config::Config;
use crate::error::{PassError, Result};
use crate::gpg::Gpg;
use crate::process::Tools;
use crate::qr;
use crate::store::{self, Target};
use crate::tree;

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    let opts = cli::parse_show(args)?;
    crate::paths::check_sneaky_path(&opts.name)?;

    match store::resolve(cfg, &opts.name)? {
        Target::Entry(path) => {
            let mut gpg = Gpg::new(cfg, tools);
            let plaintext = gpg.decrypt_file(&path)?;
            if !opts.clip && !opts.qrcode {
                // Write raw UTF-8 bytes so a redirect keeps LF endings even
                // when the console would otherwise translate them.
                let mut stdout = io::stdout().lock();
                stdout
                    .write_all(plaintext.as_bytes())
                    .map_err(|e| PassError::io("Could not write password", e))?;
                stdout
                    .flush()
                    .map_err(|e| PassError::io("Could not flush stdout", e))?;
                return Ok(0);
            }

            let line = plaintext.line(opts.line).ok_or_else(|| {
                PassError::msg(format!(
                    "There is no password to put on the clipboard at line {}.",
                    opts.line
                ))
            })?;
            if line.is_empty() {
                return Err(PassError::msg(format!(
                    "There is no password to put on the clipboard at line {}.",
                    opts.line
                )));
            }
            if opts.clip {
                clipboard::clip(cfg, &line, &opts.name)?;
            } else {
                qr::print_qr(&line, &opts.name)?;
            }
            Ok(0)
        }
        Target::Directory(path) => {
            if opts.clip || opts.qrcode {
                return Err(PassError::msg(
                    "Error: --clip and --qrcode require a password file, not a folder.",
                ));
            }
            let title = if opts.name.is_empty() {
                "Password Store".to_string()
            } else {
                crate::paths::normalize_pass_name(&opts.name)
            };
            tree::print_store(&path, &title)?;
            Ok(0)
        }
        Target::Missing => {
            if opts.name.is_empty() {
                Err(PassError::msg(
                    "Error: password store is empty. Try \"pass init\".",
                ))
            } else {
                Err(PassError::msg(format!(
                    "Error: {} is not in the password store.",
                    opts.name
                )))
            }
        }
    }
}
