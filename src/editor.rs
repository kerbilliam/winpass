//! Password editing with Microsoft Edit or a user-selected editor.
//!
//! ## Why `edit.exe` is the default
//!
//! Microsoft Edit (`edit.exe`, version 1.2 on this machine) is a local TUI
//! editor. It does not create `.bak` files, does not currently persist a
//! recent-files list, and writes only the file it was asked to open. That is
//! a better default than Notepad, which is single-instance and may return
//! before the user has finished, or than a GUI editor that autosaves copies
//! into `%APPDATA%`.
//!
//! ## What `edit.exe` cannot guarantee
//!
//! Any external editor must be given a plaintext file. Windows has no
//! `/dev/shm`, so that file lives on disk. Edit can also change encoding and
//! line endings: a one-line password is saved with CRLF on Windows, and the
//! user can convert the buffer to UTF-16. After the editor exits, this module
//! therefore:
//!
//! 1. Reads the temp file as raw bytes.
//! 2. Decodes UTF-8 / UTF-16 / Windows-1252.
//! 3. Normalizes newlines to LF.
//! 4. Hands only that canonical UTF-8 text to GPG.
//!
//! The temp file is created in a user-only directory and wiped afterwards.
//! `EDITOR` (or `VISUAL`) may name another editor; the same hygiene applies.
//! Prefer editors that wait until the window is closed (`code --wait`).

use std::ffi::OsString;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::encoding::decode_password_bytes;
use crate::error::{PassError, Result};
use crate::fs;
use crate::process::{self, split_command_line};
use crate::secret::SecretString;
use crate::temp::SecureTempDir;

pub struct EditSession {
    /// Held so `Drop` wipes the directory after the caller finishes.
    pub _tmp: SecureTempDir,
    pub file: std::path::PathBuf,
}

pub fn prepare_edit_file(pass_name: &str, plaintext: Option<&SecretString>) -> Result<EditSession> {
    let tmp = SecureTempDir::create(true)?;
    let safe_name: String = pass_name
        .chars()
        .map(|c| if c == '/' || c == '\\' { '-' } else { c })
        .collect();
    let file = tmp.file_path(&format!("{safe_name}-"), ".txt");

    // Always write canonical UTF-8 + LF so Edit sees Unix line endings and,
    // for multi-line files, keeps them. A trailing newline is required for
    // that heuristic; a brand-new empty entry is written as a single LF.
    let body = match plaintext {
        Some(text) => crate::encoding::ensure_trailing_newline(text),
        None => SecretString::new("\n".to_string()),
    };
    let bytes = crate::encoding::encode_password_bytes(&body);
    fs::write_file(&file, bytes.as_slice())?;
    fs::restrict_path_to_current_user(&file)?;
    fs::hide_and_unindex(&file);

    Ok(EditSession { _tmp: tmp, file })
}

pub fn launch_editor(cfg: &Config, file: &Path) -> Result<()> {
    let mut parts = split_command_line(&cfg.editor);
    if parts.is_empty() {
        parts.push("edit.exe".to_string());
    }

    let program = resolve_editor(&parts[0])?;
    let mut args: Vec<OsString> = parts[1..].iter().map(OsString::from).collect();
    args.push(file.as_os_str().to_os_string());

    let status = spawn_editor(&program, &args)?;
    if !status.success() {
        return Err(PassError::msg(format!(
            "Error: editor {} exited with status {}.",
            program.display(),
            status.code().unwrap_or(1)
        )));
    }

    wait_until_readable(file)?;
    Ok(())
}

pub fn read_edited_file(file: &Path) -> Result<SecretString> {
    if !file.is_file() {
        return Err(PassError::msg("New password not saved."));
    }
    let bytes = fs::read_file(file)?;
    decode_password_bytes(&bytes)
}

fn spawn_editor(program: &Path, args: &[OsString]) -> Result<std::process::ExitStatus> {
    let ext = program
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // CreateProcess cannot run .cmd/.bat files directly. Invoke them through
    // cmd.exe with argument array entries, not a concatenated shell string.
    let mut cmd = if ext == "cmd" || ext == "bat" {
        let mut cmd = std::process::Command::new("cmd.exe");
        // `cmd /c` has special quoting rules. `call` makes a quoted script
        // path plus quoted arguments behave like a normal program launch.
        cmd.arg("/d").arg("/c").arg("call").arg(program);
        cmd
    } else {
        std::process::Command::new(program)
    };
    crate::process::prevent_stdio_inheritance();
    cmd.args(args)
        .status()
        .map_err(|e| PassError::io(format!("Could not start editor {}", program.display()), e))
}

fn resolve_editor(name: &str) -> Result<std::path::PathBuf> {
    let path = Path::new(name);
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    if name.eq_ignore_ascii_case("edit.exe") || name.eq_ignore_ascii_case("edit") {
        return process::find_edit().ok_or_else(|| {
            PassError::msg(
                "Error: edit.exe was not found. Windows 11 includes Microsoft Edit; \
                 otherwise install it with `winget install Microsoft.Edit`, or set EDITOR.",
            )
        });
    }
    if let Some(found) = find_on_path(name) {
        return Ok(found);
    }
    Err(PassError::msg(format!(
        "Error: editor '{name}' was not found. Set EDITOR to a full path."
    )))
}

fn find_on_path(name: &str) -> Option<std::path::PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let candidates = if name.to_ascii_lowercase().ends_with(".exe")
        || name.to_ascii_lowercase().ends_with(".cmd")
        || name.to_ascii_lowercase().ends_with(".bat")
    {
        vec![name.to_string()]
    } else {
        vec![
            name.to_string(),
            format!("{name}.exe"),
            format!("{name}.cmd"),
            format!("{name}.bat"),
        ]
    };
    for dir in std::env::split_paths(&path_var) {
        for candidate in &candidates {
            let path = dir.join(candidate);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

/// Some editors (notably Notepad) can return before the file is closed.
fn wait_until_readable(path: &Path) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
        {
            Ok(_) => return Ok(()),
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            Err(_) => return Ok(()),
        }
    }
}
