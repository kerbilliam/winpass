//! Windows clipboard copy with timed restore.
//!
//! Unix pass uses `xclip` and a background shell. On Windows we:
//!
//! 1. Read the current clipboard.
//! 2. Place the password on the clipboard as UTF-16 (`CF_UNICODETEXT`).
//! 3. Mark the clipboard data so history and cloud sync skip it.
//! 4. Spawn a detached helper (`pass --clip-restore-worker`) that waits
//!    `PASSWORD_STORE_CLIP_TIME` seconds and restores the previous contents
//!    if the clipboard still holds the password.
//!
//! The helper reads its state from a private temp file. The password is never
//! placed on the helper's command line.

use std::path::Path;
use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE};

/// Standard clipboard format for UTF-16 text. Defined here so we do not need
/// the Win32 Ole feature just for one constant.
const CF_UNICODETEXT: u32 = 13;

use crate::config::Config;
use crate::encoding::decode_password_bytes;
use crate::error::{PassError, Result};
use crate::fs;
use crate::process;
use crate::secret::SecretString;
use crate::temp::SecureTempDir;

pub fn clip(cfg: &Config, secret: &SecretString, label: &str) -> Result<()> {
    let previous = read_clipboard().unwrap_or_default();
    write_clipboard(secret.as_str())?;

    let tmp = SecureTempDir::create_for_worker()?;
    let state_path = tmp.file_path("clip-", ".state");
    write_state(&state_path, cfg.clip_time, secret.as_str(), &previous)?;

    let exe =
        std::env::current_exe().map_err(|e| PassError::io("Could not resolve pass.exe path", e))?;
    process::spawn_detached(
        &exe,
        &[
            "--clip-restore-worker".into(),
            state_path.as_os_str().to_os_string(),
        ],
    )?;

    // The worker owns the state file. Forget the temp dir so Drop does not
    // wipe the file before the worker reads it. The worker deletes it.
    std::mem::forget(tmp);

    println!(
        "Copied {label} to clipboard. Will clear in {} seconds.",
        cfg.clip_time
    );
    Ok(())
}

/// Background worker entry point. Not part of the public CLI.
pub fn restore_worker(state_path: &Path) -> Result<()> {
    let bytes = fs::read_file(state_path)?;
    let _ = fs::secure_delete_file(state_path);
    if let Some(parent) = state_path.parent() {
        fs::secure_delete_tree(parent);
    }

    let text = decode_password_bytes(&bytes)?;
    let mut lines = text.lines();
    let timeout: u64 = lines.next().and_then(|s| s.parse().ok()).unwrap_or(45);
    let secret_len: usize = lines.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let rest = text.as_str().splitn(3, '\n').nth(2).unwrap_or("");
    let secret = rest.get(..secret_len).unwrap_or("");
    let previous = rest.get(secret_len..).unwrap_or("");
    let previous = previous.strip_prefix('\n').unwrap_or(previous);

    std::thread::sleep(Duration::from_secs(timeout));

    if let Ok(current) = read_clipboard() {
        if current == secret {
            let _ = write_clipboard(previous);
        }
    }
    Ok(())
}

fn write_state(path: &Path, timeout: u64, secret: &str, previous: &str) -> Result<()> {
    let body = format!("{timeout}\n{}\n{secret}\n{previous}", secret.len());
    fs::write_file(path, body.as_bytes())?;
    fs::restrict_path_to_current_user(path)?;
    fs::hide_and_unindex(path);
    Ok(())
}

fn clipboard_hwnd() -> Result<HWND> {
    // Clipboard APIs need a window. A message-only window is enough and is
    // never shown.
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        return Err(PassError::msg(
            "Error: could not create a clipboard window.",
        ));
    }
    Ok(hwnd)
}

fn read_clipboard() -> Result<String> {
    let hwnd = clipboard_hwnd()?;
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            DestroyWindow(hwnd);
            return Err(PassError::msg("Error: could not open the clipboard."));
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let text = if handle.is_null() {
            String::new()
        } else {
            let ptr = GlobalLock(handle) as *const u16;
            if ptr.is_null() {
                String::new()
            } else {
                let mut len = 0;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let text = String::from_utf16_lossy(slice);
                GlobalUnlock(handle);
                text
            }
        };
        CloseClipboard();
        DestroyWindow(hwnd);
        Ok(text)
    }
}

fn write_clipboard(text: &str) -> Result<()> {
    let hwnd = clipboard_hwnd()?;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;

    unsafe {
        if OpenClipboard(hwnd) == 0 {
            DestroyWindow(hwnd);
            return Err(PassError::msg("Error: could not open the clipboard."));
        }
        EmptyClipboard();

        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if handle.is_null() {
            CloseClipboard();
            DestroyWindow(hwnd);
            return Err(PassError::msg(
                "Error: could not allocate clipboard memory.",
            ));
        }
        let ptr = GlobalLock(handle) as *mut u16;
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(handle);
        if SetClipboardData(CF_UNICODETEXT, handle).is_null() {
            CloseClipboard();
            DestroyWindow(hwnd);
            return Err(PassError::msg(
                "Error: Could not copy data to the clipboard",
            ));
        }

        exclude_from_history();
        CloseClipboard();
        DestroyWindow(hwnd);
    }
    Ok(())
}

fn exclude_from_history() {
    unsafe {
        // These formats tell Windows Clipboard History and cloud clipboard
        // not to keep a copy of the password.
        set_dword_format("ExcludeClipboardContentFromMonitorProcessing", 1);
        set_dword_format("CanIncludeInClipboardHistory", 0);
        set_dword_format("CanUploadToCloudClipboard", 0);
    }
}

unsafe fn set_dword_format(name: &str, value: u32) {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let format = RegisterClipboardFormatW(wide.as_ptr());
    if format == 0 {
        return;
    }
    let handle = GlobalAlloc(GMEM_MOVEABLE, 4);
    if handle.is_null() {
        return;
    }
    let ptr = GlobalLock(handle) as *mut u32;
    *ptr = value;
    GlobalUnlock(handle);
    SetClipboardData(format, handle);
}
