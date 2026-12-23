//! `pass init`.

use crate::cli;
use crate::config::Config;
use crate::error::{PassError, Result};
use crate::fs;
use crate::git::Git;
use crate::gpg::Gpg;
use crate::paths;
use crate::process::Tools;
use crate::recipients;

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    let opts = cli::parse_init(args)?;
    paths::check_sneaky_path(&opts.path)?;

    if !opts.path.is_empty() {
        let target = paths::dir_path(cfg, &opts.path)?;
        if target.exists() && !target.is_dir() {
            return Err(PassError::msg(format!(
                "Error: {} exists but is not a directory.",
                target.display()
            )));
        }
    }

    let gpg_id = paths::gpg_id_path(cfg, &opts.path)?;
    let id_path_suffix = if opts.path.is_empty() {
        String::new()
    } else {
        format!(" ({})", paths::normalize_pass_name(&opts.path))
    };

    // `pass init ""` deinitializes the selected folder.
    if opts.ids.len() == 1 && opts.ids[0].is_empty() {
        if !gpg_id.is_file() {
            return Err(PassError::msg(format!(
                "Error: {} does not exist and so cannot be removed.",
                gpg_id.display()
            )));
        }
        std::fs::remove_file(&gpg_id)
            .map_err(|e| PassError::io(format!("Could not remove {}", gpg_id.display()), e))?;
        println!("removed '{}'", gpg_id.display());
        let sig = gpg_id.with_extension("gpg-id.sig");
        let _ = std::fs::remove_file(gpg_id.with_file_name(".gpg-id.sig"));
        let _ = sig;

        let mut git = Git::new(cfg, tools);
        git.rm_and_commit(
            &gpg_id,
            &format!("Deinitialize {}{id_path_suffix}.", gpg_id.display()),
        )?;
        if let Some(parent) = gpg_id.parent() {
            fs::remove_empty_parents(parent, &cfg.store_dir);
        }
    } else {
        let dir = paths::dir_path(cfg, &opts.path)?;
        fs::mkdir_p_verbose(&dir)?;
        let _ = fs::restrict_path_to_current_user(&cfg.store_dir);

        let mut body = String::new();
        for id in &opts.ids {
            body.push_str(id);
            body.push('\n');
        }
        fs::write_file(&gpg_id, body.as_bytes())?;

        let id_print = opts.ids.join(", ");
        println!("Password store initialized for {id_print}{id_path_suffix}");

        {
            let mut git = Git::new(cfg, tools);
            git.add_and_commit(
                &gpg_id,
                &format!("Set GPG id to {id_print}{id_path_suffix}."),
            )?;
        }

        if !cfg.signing_keys.is_empty() {
            let mut gpg = Gpg::new(cfg, tools);
            gpg.detach_sign(&gpg_id, &cfg.signing_keys)?;
            let sig = gpg_id.with_file_name(".gpg-id.sig");
            let status = gpg.verify_status(&sig, &gpg_id)?;
            if !status.contains("VALIDSIG") {
                return Err(PassError::msg("Signing of .gpg_id unsuccessful."));
            }
            drop(gpg);
            let mut git = Git::new(cfg, tools);
            git.add_and_commit(&sig, "Signing new GPG id.")?;
        }
    }

    let reencrypt_root = paths::dir_path(cfg, &opts.path)?;
    let mut gpg = Gpg::new(cfg, tools);
    recipients::reencrypt_path(cfg, &mut gpg, &reencrypt_root)?;

    let id_print = opts
        .ids
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if !id_print.is_empty() {
        let mut git = Git::new(cfg, tools);
        git.add_and_commit(
            &reencrypt_root,
            &format!("Reencrypt password store using new GPG id {id_print}{id_path_suffix}."),
        )?;
    }
    Ok(0)
}
