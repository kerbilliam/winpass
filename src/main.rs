//! Windows port of password-store (`pass`).
//!
//! This crate is a command-line password manager. Each secret lives in its
//! own GnuPG-encrypted file under `%USERPROFILE%\.password-store`. Git can
//! track the store so the same files sync with a Linux `pass` install.
//!
//! # How to read this codebase
//!
//! Start here, then follow a command:
//!
//! 1. [`config::Config::load`] reads `PASSWORD_STORE_*` environment variables.
//! 2. [`commands::dispatch`] picks a subcommand.
//! 3. Commands call [`gpg::Gpg`] and [`git::Git`], which shell out to
//!    `gpg.exe` and `git.exe` with an argument array (never a shell string).
//! 4. [`encoding`] is the boundary that keeps plaintext UTF-8 with LF endings.
//!
//! Rust notes for readers coming from C:
//!
//! * `Result<T, E>` replaces integer error codes. `?` returns early on `Err`.
//! * Ownership means a value has one owner. [`secret::SecretString`] wipes
//!   itself when that owner goes out of scope (`Drop`).
//! * Modules are files. `mod encoding;` in this file loads `encoding.rs`.

mod cli;
mod clipboard;
mod commands;
mod config;
mod console;
mod editor;
mod encoding;
mod error;
mod fs;
mod generate;
mod git;
mod gpg;
mod otp;
mod paths;
mod process;
mod qr;
mod recipients;
mod rng;
mod secret;
mod store;
mod temp;
mod tree;

use crate::config::Config;
use crate::error::die;

fn main() {
    // Do this before any child process starts. Redirected PowerShell pipes
    // must not leak into gpg-agent or the clipboard restore worker.
    process::prevent_stdio_inheritance();
    console::init();
    temp::install_ctrlc_handler();

    let args: Vec<String> = std::env::args().skip(1).collect();

    // Hidden helper used by `pass show --clip`. It is not listed in help.
    if args.first().map(|s| s.as_str()) == Some("--clip-restore-worker") {
        if let (Some(generation), Some(timeout)) = (args.get(1), args.get(2)) {
            let timeout_secs = timeout.parse().unwrap_or(45);
            if let Err(err) = clipboard::restore_worker(generation, timeout_secs) {
                die(err);
            }
        }
        return;
    }

    let cfg = Config::load();
    let code = commands::finish(commands::dispatch(&cfg, &args));
    temp::wipe_all_registered();
    std::process::exit(code);
}
