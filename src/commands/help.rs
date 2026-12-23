//! `pass help` and `pass version`.

use crate::config::{Config, UPSTREAM_VERSION, WINPASS_VERSION};
use crate::error::Result;

pub fn version() -> Result<i32> {
    println!("============================================");
    println!("= pass: the standard unix password manager =");
    println!("=                                          =");
    println!("=     winpass {WINPASS_VERSION}  (compat {UPSTREAM_VERSION})     =");
    println!("=                                          =");
    println!("=     Windows Rust port of password-store  =");
    println!("============================================");
    Ok(0)
}

pub fn usage(cfg: &Config) -> Result<i32> {
    version()?;
    println!();
    println!("Usage:");
    println!(
        "    {} init [--path=subfolder,-p subfolder] gpg-id...",
        cfg.program
    );
    println!("        Initialize new password storage and use gpg-id for encryption.");
    println!("        Selectively reencrypt existing passwords using new gpg-id.");
    println!("    {} [ls] [subfolder]", cfg.program);
    println!("        List passwords.");
    println!("    {} find pass-names...", cfg.program);
    println!("        List passwords that match pass-names.");
    println!(
        "    {} [show] [--clip[=line-number],-c[line-number]] pass-name",
        cfg.program
    );
    println!("        Show existing password and optionally put it on the clipboard.");
    println!(
        "        If put on the clipboard, it will be cleared in {} seconds.",
        cfg.clip_time
    );
    println!("    {} grep [GREPOPTIONS] search-string", cfg.program);
    println!("        Search for password files containing search-string when decrypted.");
    println!(
        "    {} insert [--echo,-e | --multiline,-m] [--force,-f] pass-name",
        cfg.program
    );
    println!("        Insert new password. Optionally, echo the password back to the console");
    println!("        during entry. Or, optionally, the entry may be multiline. Prompt before");
    println!("        overwriting existing password unless forced.");
    println!("    {} edit pass-name", cfg.program);
    println!(
        "        Insert a new password or edit an existing password using {}.",
        cfg.editor
    );
    println!(
        "    {} generate [--no-symbols,-n] [--clip,-c] [--in-place,-i | --force,-f] pass-name [pass-length]",
        cfg.program
    );
    println!(
        "        Generate a new password of pass-length (or {} if unspecified) with optionally no symbols.",
        cfg.generated_length
    );
    println!(
        "        Optionally put it on the clipboard and clear board after {} seconds.",
        cfg.clip_time
    );
    println!("        Prompt before overwriting existing password unless forced.");
    println!(
        "        Optionally replace only the first line of an existing file with a new password."
    );
    println!(
        "    {} rm [--recursive,-r] [--force,-f] pass-name",
        cfg.program
    );
    println!("        Remove existing password or directory, optionally forcefully.");
    println!("    {} mv [--force,-f] old-path new-path", cfg.program);
    println!("        Renames or moves old-path to new-path, optionally forcefully, selectively reencrypting.");
    println!("    {} cp [--force,-f] old-path new-path", cfg.program);
    println!(
        "        Copies old-path to new-path, optionally forcefully, selectively reencrypting."
    );
    println!("    {} git git-command-args...", cfg.program);
    println!("        If the password store is a git repository, execute a git command");
    println!("        specified by git-command-args.");
    println!("    {} otp [code] [--clip,-c] pass-name", cfg.program);
    println!("        Generate a TOTP or HOTP code from an otpauth:// URI in the store.");
    println!("    {} otp insert|append|uri|validate ...", cfg.program);
    println!("        Add, append, display, or validate an OTP key URI.");
    println!("    {} help", cfg.program);
    println!("        Show this text.");
    println!("    {} version", cfg.program);
    println!("        Show version information.");
    println!();
    println!("More information may be found in the pass(1) man page.");
    Ok(0)
}
