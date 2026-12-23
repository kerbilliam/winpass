//! `pass generate`.

use crate::cli;
use crate::clipboard;
use crate::config::Config;
use crate::console;
use crate::encoding::ensure_trailing_newline;
use crate::error::{PassError, Result};
use crate::fs;
use crate::generate;
use crate::git::Git;
use crate::gpg::Gpg;
use crate::paths;
use crate::process::Tools;
use crate::qr;
use crate::recipients;
use crate::secret::SecretString;

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    let opts = cli::parse_generate(args)?;
    paths::check_sneaky_path(&opts.name)?;
    let name = paths::normalize_pass_name(&opts.name);
    let length = opts.length.unwrap_or(cfg.generated_length);
    if length == 0 {
        return Err(PassError::msg(
            "Error: pass-length must be greater than zero.",
        ));
    }

    let parent_name = paths::parent_pass_name(&name);
    fs::mkdir_p_verbose(&paths::dir_path(cfg, &parent_name)?)?;

    let mut gpg = Gpg::new(cfg, tools);
    let recipients = recipients::load_recipients(cfg, &mut gpg, &parent_name)?;
    let passfile = paths::entry_path(cfg, &name)?;

    if !opts.inplace && !opts.force && passfile.exists() {
        let prompt = format!("An entry already exists for {name}. Overwrite it?");
        if !console::yesno(&prompt)? {
            return Err(PassError::msg(""));
        }
    }

    let password = generate::generate(cfg, length, opts.no_symbols)?;

    if !opts.inplace {
        let stored = ensure_trailing_newline(&password);
        gpg.encrypt_to_file(&recipients, &stored, &passfile)?;
    } else {
        if !passfile.is_file() {
            return Err(PassError::msg(format!(
                "Error: {name} is not in the password store."
            )));
        }
        let existing = gpg.decrypt_file(&passfile)?;
        let mut rebuilt = password.as_str().to_string();
        rebuilt.push('\n');
        if let Some((_, rest)) = existing.as_str().split_once('\n') {
            rebuilt.push_str(rest);
        }
        let stored = SecretString::new(rebuilt);
        gpg.encrypt_to_file(&recipients, &stored, &passfile)?;
    }

    let verb = if opts.inplace { "Replace" } else { "Add" };
    let mut git = Git::new(cfg, tools);
    git.add_and_commit(&passfile, &format!("{verb} generated password for {name}."))?;

    if opts.clip {
        clipboard::clip(cfg, &password, &name)?;
    } else if opts.qrcode {
        qr::print_qr(&password, &name)?;
    } else if console::use_color() {
        println!(
            "\x1b[1mThe generated password for \x1b[4m{name}\x1b[24m is:\x1b[0m\n\x1b[1m\x1b[93m{}\x1b[0m",
            password.as_str()
        );
    } else {
        println!("The generated password for {name} is:");
        println!("{}", password.as_str());
    }
    Ok(0)
}
