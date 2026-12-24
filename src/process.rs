//! Locate and run `gpg.exe` and `git.exe` without invoking a shell.
//!
//! Passing a command through `cmd.exe` would re-parse quotes and could turn a
//! pass name into extra commands. `std::process::Command` takes an argument
//! array, so each argument stays a single value.
//!
//! Both tools are resolved only when a command actually needs them. `pass ls`
//! does not require GnuPG; `pass show Email/foo` does.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{PassError, Result};

/// Cached locations of the external tools.
#[derive(Debug, Clone)]
pub struct Tools {
    gpg: Option<PathBuf>,
    git: Option<PathBuf>,
}

impl Tools {
    pub fn new() -> Self {
        Self {
            gpg: None,
            git: None,
        }
    }

    pub fn gpg(&mut self) -> Result<&Path> {
        if self.gpg.is_none() {
            self.gpg = Some(find_gpg()?);
        }
        Ok(self.gpg.as_ref().unwrap())
    }

    pub fn git(&mut self) -> Result<&Path> {
        if self.git.is_none() {
            self.git = Some(find_git()?);
        }
        Ok(self.git.as_ref().unwrap())
    }
}

pub fn find_gpg() -> Result<PathBuf> {
    if let Ok(explicit) = env::var("PASSWORD_STORE_GPG") {
        let path = PathBuf::from(&explicit);
        if path.is_file() {
            return Ok(path);
        }
        if let Some(found) = find_on_path(&explicit) {
            return Ok(found);
        }
        return Err(PassError::msg(format!(
            "Error: PASSWORD_STORE_GPG is set to '{explicit}', but that program was not found."
        )));
    }

    const CANDIDATES: &[&str] = &[
        r"C:\Program Files\GnuPG\bin\gpg.exe",
        r"C:\Program Files (x86)\GnuPG\bin\gpg.exe",
        r"C:\Program Files\Gpg4win\bin\gpg.exe",
        r"C:\Program Files (x86)\Gpg4win\bin\gpg.exe",
    ];
    find_tool("gpg.exe", CANDIDATES).ok_or_else(|| {
        PassError::msg(
            "Error: gpg.exe was not found. Install GnuPG from https://gnupg.org/download/ \
             or Gpg4win, then make sure gpg.exe is on PATH.",
        )
    })
}

pub fn find_git() -> Result<PathBuf> {
    if let Ok(explicit) = env::var("PASSWORD_STORE_GIT") {
        let path = PathBuf::from(&explicit);
        if path.is_file() {
            return Ok(path);
        }
        if let Some(found) = find_on_path(&explicit) {
            return Ok(found);
        }
        return Err(PassError::msg(format!(
            "Error: PASSWORD_STORE_GIT is set to '{explicit}', but that program was not found."
        )));
    }

    const CANDIDATES: &[&str] = &[
        r"C:\Program Files\Git\cmd\git.exe",
        r"C:\Program Files (x86)\Git\cmd\git.exe",
        r"C:\Program Files\Git\bin\git.exe",
    ];
    find_tool("git.exe", CANDIDATES).ok_or_else(|| {
        PassError::msg(
            "Error: git.exe was not found. Install Git for Windows from https://git-scm.com/ \
             and make sure git.exe is on PATH.",
        )
    })
}

pub fn find_edit() -> Option<PathBuf> {
    if let Ok(system_root) = env::var("SystemRoot") {
        let candidate = PathBuf::from(system_root).join("System32").join("edit.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    find_on_path("edit.exe")
}

fn find_tool(exe_name: &str, well_known: &[&str]) -> Option<PathBuf> {
    if let Some(found) = find_on_path(exe_name) {
        return Some(found);
    }
    well_known
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

fn find_on_path(exe_name: &str) -> Option<PathBuf> {
    let name = if exe_name.to_ascii_lowercase().ends_with(".exe") {
        exe_name.to_string()
    } else {
        format!("{exe_name}.exe")
    };

    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(&name);
        if candidate.is_file() {
            return Some(candidate);
        }
        // PATHEXT includes .EXE, but callers may already pass a bare name.
        let bare = dir.join(exe_name);
        if bare.is_file() {
            return Some(bare);
        }
    }
    None
}

/// How a child process should be wired to this process's stdio.
pub enum StdioMode {
    /// Child inherits the console. Used for pinentry, git, and the editor.
    Inherit,
    /// Capture stdout; inherit stderr. Used when decrypting into memory.
    CaptureStdout,
}

pub struct RunOutput {
    pub status: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Keep child processes from inheriting this process's stdio handles.
///
/// When PowerShell redirects `pass.exe` output (`*> $null`), it gives us
/// inheritable pipe handles. `CreateProcess` copies every inheritable handle
/// into the child. `gpg-agent` and the clipboard restore worker can then keep
/// those pipes open after `pass.exe` exits, and PowerShell waits forever for
/// EOF. Clearing the inherit flag on our stdio handles stops that leak. Rust
/// still gives a child the console or a pipe by duplicating the handle as an
/// inheritable copy for that one spawn.
pub fn prevent_stdio_inheritance() {
    use windows_sys::Win32::Foundation::{
        SetHandleInformation, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };

    unsafe {
        for std_handle in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let handle = GetStdHandle(std_handle);
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                continue;
            }
            let _ = SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
        }
    }
}

/// Run `program` with `args`. Never goes through a shell.
pub fn run(
    program: &Path,
    args: &[OsString],
    stdin_bytes: Option<&[u8]>,
    mode: StdioMode,
    extra_env: &[(&str, OsString)],
    cwd: Option<&Path>,
) -> Result<RunOutput> {
    run_with_env_remove(program, args, stdin_bytes, mode, extra_env, &[], cwd)
}

pub fn run_with_env_remove(
    program: &Path,
    args: &[OsString],
    stdin_bytes: Option<&[u8]>,
    mode: StdioMode,
    extra_env: &[(&str, OsString)],
    remove_env: &[&str],
    cwd: Option<&Path>,
) -> Result<RunOutput> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    for key in remove_env {
        cmd.env_remove(key);
    }
    for (key, value) in extra_env {
        cmd.env(key, value);
    }

    match mode {
        StdioMode::Inherit => {
            cmd.stdin(if stdin_bytes.is_some() {
                Stdio::piped()
            } else {
                Stdio::inherit()
            });
            cmd.stdout(Stdio::inherit());
            cmd.stderr(Stdio::inherit());
        }
        StdioMode::CaptureStdout => {
            cmd.stdin(if stdin_bytes.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());
        }
    }

    prevent_stdio_inheritance();
    let mut child = cmd
        .spawn()
        .map_err(|e| PassError::io(format!("Could not start {}", program.display()), e))?;

    if let Some(bytes) = stdin_bytes {
        use std::io::Write;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(bytes).map_err(|e| {
                PassError::io(format!("Could not write to {}", program.display()), e)
            })?;
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| PassError::io(format!("Could not wait for {}", program.display()), e))?;

    Ok(RunOutput {
        status: output.status.code().unwrap_or(1),
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

/// Spawn a detached process that outlives this one. Used by clipboard restore.
pub fn spawn_detached(program: &Path, args: &[OsString]) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    prevent_stdio_inheritance();
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map_err(|e| PassError::io("Could not start clipboard restore helper", e))?;
    Ok(())
}

/// Split an editor command line into program + arguments without using a shell.
///
/// `EDITOR=code --wait` becomes `["code", "--wait"]`. Quoted paths are kept
/// together so `EDITOR="C:\Program Files\Editor\editor.exe"` works.
pub fn split_command_line(command: &str) -> Vec<String> {
    crate::config::split_words(command)
}
