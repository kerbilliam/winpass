//! Filesystem helpers: directory creation, ACLs, and secure deletion.
//!
//! Windows does not have Unix permission bits. A file created in `%TEMP%` is
//! often readable by other accounts on the same machine. For decrypted
//! password files we:
//!
//! 1. Create a private directory whose DACL grants access only to the current
//!    user (and SYSTEM, which the kernel needs).
//! 2. Mark files as temporary and not content-indexed (not hidden: some
//!    editors cannot overwrite hidden files).
//! 3. Overwrite file contents before unlinking them.

use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
    TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_NOT_CONTENT_INDEXED,
    FILE_ATTRIBUTE_TEMPORARY, INVALID_FILE_ATTRIBUTES,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::error::{PassError, Result};

pub fn mkdir_p(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|e| PassError::io(format!("mkdir {}", path.display()), e))
}

pub fn mkdir_p_verbose(path: &Path) -> Result<()> {
    if path.exists() {
        return Ok(());
    }
    mkdir_p(path)?;
    println!("mkdir: created directory '{}'", path.display());
    Ok(())
}

/// Create `path` as a directory that only the current user can open.
pub fn create_private_dir(path: &Path) -> Result<()> {
    let sd = current_user_security_descriptor()?;
    let wide = wide_path(path);
    let mut attrs = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.ptr,
        bInheritHandle: 0,
    };
    let ok = unsafe { CreateDirectoryW(wide.as_ptr(), &mut attrs) };
    if ok == 0 {
        let err = std::io::Error::last_os_error();
        if err.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(PassError::io(
                format!("Could not create private directory {}", path.display()),
                err,
            ));
        }
    }
    restrict_path_to_current_user(path)?;
    hide_and_unindex(path);
    Ok(())
}

/// Apply a current-user-only DACL to an existing file or directory.
pub fn restrict_path_to_current_user(path: &Path) -> Result<()> {
    use windows_sys::Win32::Security::Authorization::{SetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        ACL, DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
    };

    let sd = current_user_security_descriptor()?;
    let mut dacl_present = 0;
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut defaulted = 0;
    let ok = unsafe {
        windows_sys::Win32::Security::GetSecurityDescriptorDacl(
            sd.ptr,
            &mut dacl_present,
            &mut dacl,
            &mut defaulted,
        )
    };
    if ok == 0 || dacl_present == 0 {
        return Err(PassError::msg(
            "Error: could not build a private security descriptor.",
        ));
    }

    let wide = wide_path(path);
    let status = unsafe {
        SetNamedSecurityInfoW(
            wide.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            dacl,
            std::ptr::null_mut(),
        )
    };
    if status != 0 {
        return Err(PassError::msg(format!(
            "Error: could not restrict access to {} (Win32 {status}).",
            path.display()
        )));
    }
    Ok(())
}

pub fn hide_and_unindex(path: &Path) {
    let wide = wide_path(path);
    unsafe {
        let current = GetFileAttributesW(wide.as_ptr());
        if current == INVALID_FILE_ATTRIBUTES {
            return;
        }
        // Do not set HIDDEN: cmd.exe and some editors refuse to overwrite
        // hidden files ("Access is denied"). ACL restriction is the real
        // access control; these flags only discourage indexing and caching.
        let _ = SetFileAttributesW(
            wide.as_ptr(),
            current | FILE_ATTRIBUTE_TEMPORARY | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED,
        );
    }
}

/// Overwrite a file with zeros, then delete it. Best-effort: SSDs and the
/// Windows cache may still retain copies, which is why the temp directory is
/// also ACL-restricted and why we prefer not to write plaintext at all.
pub fn secure_delete_file(path: &Path) {
    if !path.is_file() {
        let _ = fs::remove_file(path);
        return;
    }
    if let Ok(mut file) = OpenOptions::new().write(true).open(path) {
        if let Ok(len) = file.seek(SeekFrom::End(0)) {
            let _ = file.seek(SeekFrom::Start(0));
            let zeros = vec![0u8; 8192];
            let mut remaining = len;
            while remaining > 0 {
                let chunk = remaining.min(zeros.len() as u64) as usize;
                if file.write_all(&zeros[..chunk]).is_err() {
                    break;
                }
                remaining -= chunk as u64;
            }
            let _ = file.flush();
            let _ = file.sync_all();
        }
    }
    let _ = fs::remove_file(path);
}

/// Recursively wipe and delete a directory tree.
pub fn secure_delete_tree(path: &Path) {
    if path.is_file() || path.is_symlink() {
        secure_delete_file(path);
        return;
    }
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            secure_delete_tree(&entry.path());
        }
    }
    let _ = fs::remove_dir(path);
}

pub fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        mkdir_p(parent)?;
    }
    fs::write(path, bytes)
        .map_err(|e| PassError::io(format!("Could not write {}", path.display()), e))
}

pub fn read_file(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| PassError::io(format!("Could not read {}", path.display()), e))
}

pub fn remove_empty_parents(start: &Path, stop_at: &Path) {
    let mut current = start.to_path_buf();
    while current.starts_with(stop_at) && current != stop_at {
        match fs::remove_dir(&current) {
            Ok(()) => {
                if let Some(parent) = current.parent() {
                    current = parent.to_path_buf();
                } else {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

pub fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    fs::symlink_metadata(path)
        .map(|meta| meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
        .unwrap_or(false)
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

struct SecurityDescriptor {
    ptr: PSECURITY_DESCRIPTOR,
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                LocalFree(self.ptr as _);
            }
        }
    }
}

fn current_user_security_descriptor() -> Result<SecurityDescriptor> {
    let sid = current_user_sid_string()?;
    // D:P = protected DACL (do not inherit). GA = generic all.
    // SY = Local System, BA = Builtin Administrators are omitted on purpose
    // for temp files; the owner still has full control.
    let sddl = format!("D:P(A;OICI;GA;;;{sid})");
    let wide: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
    let mut ptr: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide.as_ptr(),
            SDDL_REVISION_1,
            &mut ptr,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(PassError::msg(
            "Error: could not create a user-only security descriptor.",
        ));
    }
    Ok(SecurityDescriptor { ptr })
}

fn current_user_sid_string() -> Result<String> {
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;

    unsafe {
        let mut token: HANDLE = INVALID_HANDLE_VALUE;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(PassError::msg("Error: could not open the process token."));
        }

        let mut needed = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut needed);
        let mut buffer = vec![0u8; needed as usize];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        );
        CloseHandle(token);
        if ok == 0 {
            return Err(PassError::msg(
                "Error: could not read the current user SID.",
            ));
        }

        let token_user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut sid_str = std::ptr::null_mut();
        if ConvertSidToStringSidW(token_user.User.Sid, &mut sid_str) == 0 {
            return Err(PassError::msg("Error: could not stringify the user SID."));
        }
        let mut len = 0;
        while *sid_str.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(sid_str, len);
        let text = String::from_utf16_lossy(slice);
        LocalFree(sid_str as _);
        Ok(text)
    }
}

/// Create a unique file name inside `dir`.
pub fn unique_file(dir: &Path, prefix: &str, suffix: &str) -> PathBuf {
    let mut bytes = [0u8; 8];
    crate::rng::fill(&mut bytes);
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    dir.join(format!("{prefix}{hex}{suffix}"))
}
