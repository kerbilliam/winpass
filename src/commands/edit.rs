//! `pass edit`.

use crate::config::Config;
use crate::editor;
use crate::error::{PassError, Result};
use crate::fs;
use crate::git::Git;
use crate::gpg::Gpg;
use crate::paths;
use crate::process::Tools;
use crate::recipients;

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    if args.len() != 1 {
        return Err(PassError::msg("Usage: pass edit pass-name"));
    }
    let name = paths::normalize_pass_name(&args[0]);
    paths::check_sneaky_path(&name)?;

    let parent_name = paths::parent_pass_name(&name);
    let parent_dir = paths::dir_path(cfg, &parent_name)?;
    fs::mkdir_p_verbose(&parent_dir)?;

    let mut gpg = Gpg::new(cfg, tools);
    let recipients = recipients::load_recipients(cfg, &mut gpg, &parent_name)?;
    let passfile = paths::entry_path(cfg, &name)?;

    let existed = passfile.is_file();
    let original = if existed {
        Some(gpg.decrypt_file(&passfile)?)
    } else {
        None
    };

    let session = editor::prepare_edit_file(&name, original.as_ref())?;
    editor::launch_editor(cfg, &session.file)?;
    let edited = editor::read_edited_file(&session.file)?;
    let edited = crate::encoding::normalize_password_text(edited.as_str());

    if let Some(original) = &original {
        if original.as_str() == edited.as_str() {
            return Err(PassError::msg("Password unchanged."));
        }
    }

    loop {
        match gpg.encrypt_to_file(&recipients, &edited, &passfile) {
            Ok(()) => break,
            Err(_) => {
                if !crate::console::yesno("GPG encryption failed. Would you like to try again?")? {
                    return Err(PassError::msg("Password encryption aborted."));
                }
            }
        }
    }

    let action = if existed { "Edit" } else { "Add" };
    let mut git = Git::new(cfg, tools);
    git.add_and_commit(
        &passfile,
        &format!("{action} password for {name} using {}.", cfg.editor),
    )?;
    Ok(0)
}
