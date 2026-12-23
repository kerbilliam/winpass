//! Secure temporary directories for decrypted password files.
//!
//! Unix `pass` writes edit buffers to `/dev/shm`, a RAM filesystem, so the
//! plaintext never lands on a disk platter. Windows has no built-in tmpfs.
//! The closest safe substitute is:
//!
//! * A directory under `%LOCALAPPDATA%\pass\tmp` (not the world-readable
//!   `%TEMP%` folder).
//! * A DACL that grants access only to the current user.
//! * `FILE_ATTRIBUTE_TEMPORARY | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED` so the
//!   indexer and some backup tools skip the files.
//! * Overwrite-then-delete cleanup on success, error, Ctrl+C, and panic.
//!
//! A [`SecureTempDir`] registers itself in a process-wide list. If the user
//! hits Ctrl+C while `edit.exe` is open, the handler wipes every registered
//! directory before the process exits.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::{PassError, Result};
use crate::fs;

static REGISTERED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// RAII guard for a private temporary directory.
///
/// When this value is dropped, the directory is wiped. Keep it alive for as
/// long as the decrypted file is needed.
pub struct SecureTempDir {
    path: PathBuf,
}

impl SecureTempDir {
    /// Create a new private directory. `warn` prints the Windows tmpfs note.
    pub fn create(warn: bool) -> Result<Self> {
        Self::create_inner(warn, true)
    }

    /// Same as [`create`], but the directory is not wiped by the process-wide
    /// exit handler. The clipboard restore worker owns this directory after
    /// the parent process exits.
    #[allow(dead_code)]
    pub fn create_for_worker() -> Result<Self> {
        Self::create_inner(false, false)
    }

    fn create_inner(warn: bool, register_for_exit: bool) -> Result<Self> {
        if warn {
            eprintln!(
                "Warning: Windows has no RAM-backed temporary filesystem like /dev/shm.\n\
                 The decrypted password will be written to a private temporary file\n\
                 and securely wiped when editing finishes."
            );
        }

        let root = temp_root()?;
        fs::mkdir_p(&root)?;
        let _ = fs::restrict_path_to_current_user(&root);

        let dir = fs::unique_file(&root, "pass-", "");
        fs::create_private_dir(&dir)?;
        if register_for_exit {
            register(&dir);
        }
        Ok(Self { path: dir })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Allocate a unique file path inside this directory. The file is not
    /// created yet.
    pub fn file_path(&self, prefix: &str, suffix: &str) -> PathBuf {
        fs::unique_file(&self.path, prefix, suffix)
    }
}

impl Drop for SecureTempDir {
    fn drop(&mut self) {
        fs::secure_delete_tree(&self.path);
        unregister(&self.path);
    }
}

fn temp_root() -> Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("TEMP"))
        .ok_or_else(|| PassError::msg("Error: LOCALAPPDATA is not set."))?;
    Ok(PathBuf::from(base).join("pass").join("tmp"))
}

fn register(path: &Path) {
    if let Ok(mut list) = REGISTERED.lock() {
        list.push(path.to_path_buf());
    }
}

fn unregister(path: &Path) {
    if let Ok(mut list) = REGISTERED.lock() {
        list.retain(|item| item != path);
    }
}

/// Wipe every temp directory still registered. Called from Ctrl+C and `die`.
pub fn wipe_all_registered() {
    let paths = REGISTERED
        .lock()
        .map(|list| list.clone())
        .unwrap_or_default();
    for path in paths {
        fs::secure_delete_tree(&path);
    }
}

/// Install a Ctrl+C handler that wipes temp files before exiting.
pub fn install_ctrlc_handler() {
    let _ = ctrlc::set_handler(|| {
        wipe_all_registered();
        std::process::exit(130);
    });
}
