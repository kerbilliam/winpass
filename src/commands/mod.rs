//! Subcommand implementations.
//!
//! Each `pass` verb lives in its own module. `dispatch` is the only place
//! that knows the command table, including the Unix rule that an unknown
//! first argument is treated as a pass name for `show`.

pub mod edit;
pub mod find;
pub mod generate;
pub mod git;
pub mod grep;
pub mod help;
pub mod init;
pub mod insert;
pub mod mvcp;
pub mod otp;
pub mod rm;
pub mod show;

use crate::config::Config;
use crate::error::{die, Result};
use crate::paths;
use crate::process::Tools;

pub fn dispatch(cfg: &Config, args: &[String]) -> Result<i32> {
    let mut tools = Tools::new();

    if args.is_empty() {
        return show::run(cfg, &mut tools, &[]);
    }

    let command = args[0].as_str();
    let rest = &args[1..];

    match command {
        "help" | "--help" | "-h" => help::usage(cfg),
        "version" | "--version" => help::version(),
        "init" => init::run(cfg, &mut tools, rest),
        "show" | "ls" | "list" => show::run(cfg, &mut tools, rest),
        "find" | "search" => find::run(cfg, rest),
        "grep" => grep::run(cfg, &mut tools, rest),
        "insert" | "add" => insert::run(cfg, &mut tools, rest),
        "edit" => edit::run(cfg, &mut tools, rest),
        "generate" => generate::run(cfg, &mut tools, rest),
        "delete" | "rm" | "remove" => rm::run(cfg, &mut tools, rest),
        "rename" | "mv" => mvcp::run(cfg, &mut tools, rest, true),
        "copy" | "cp" => mvcp::run(cfg, &mut tools, rest, false),
        "git" => git::run(cfg, &mut tools, rest),
        "otp" => otp::run(cfg, &mut tools, rest),
        other => {
            if try_extension(cfg, other, rest)? {
                return Ok(0);
            }
            // Unknown first argument: treat the whole argv as a pass name.
            show::run(cfg, &mut tools, args)
        }
    }
}

fn try_extension(cfg: &Config, command: &str, args: &[String]) -> Result<bool> {
    paths::check_sneaky_path(command)?;
    if command.contains('/') || command.contains('\\') {
        return Ok(false);
    }

    let user = cfg.extensions_dir.join(format!("{command}.ps1"));
    let user_exe = cfg.extensions_dir.join(format!("{command}.exe"));
    let user_cmd = cfg.extensions_dir.join(format!("{command}.cmd"));
    let user_bash = cfg.extensions_dir.join(format!("{command}.bash"));

    if cfg.enable_extensions {
        for candidate in [&user_exe, &user_cmd, &user, &user_bash] {
            if candidate.is_file() {
                run_extension(candidate, args)?;
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn run_extension(path: &std::path::Path, args: &[String]) -> Result<()> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    crate::process::prevent_stdio_inheritance();
    let status = match ext.as_str() {
        "ps1" => std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-File"])
            .arg(path)
            .args(args)
            .status(),
        "bash" => {
            let bash = std::path::PathBuf::from(r"C:\Program Files\Git\bin\bash.exe");
            if !bash.is_file() {
                return Err(crate::error::PassError::msg(
                    "Error: bash extensions require Git for Windows bash.exe.",
                ));
            }
            std::process::Command::new(bash)
                .arg(path)
                .args(args)
                .status()
        }
        _ => std::process::Command::new(path).args(args).status(),
    }
    .map_err(|e| crate::error::PassError::io("Could not run extension", e))?;

    if status.success() {
        Ok(())
    } else {
        Err(crate::error::PassError::msg(format!(
            "Error: extension exited with status {}.",
            status.code().unwrap_or(1)
        )))
    }
}

/// Convert a command `Result` into a process exit code, printing errors.
pub fn finish(result: Result<i32>) -> i32 {
    match result {
        Ok(code) => code,
        Err(err) => die(err),
    }
}
