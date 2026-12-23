//! Windows clipboard copy with timed restore.
//!
//! Unix pass uses `xclip` and a background shell. On Windows we:
//!
//! 1. Read the current clipboard.
//! 2. Place the password on the clipboard as UTF-16 (`CF_UNICODETEXT`).
//! 3. Mark the clipboard data so history and cloud sync skip it.
//! 4. Spawn a detached helper (`pass --clip-restore-worker`) that waits
//!    `PASSWORD_STORE_CLIP_TIME` seconds and restores the clipboard.
//!
//! A single session file remembers the clipboard contents from *before* the
//! first `pass` secret was copied. If the user copies a password and then an
//! OTP code, the second copy must not treat the password as "previous".
//! Otherwise the OTP timeout would put the password back and leave it there.
//! Only the newest worker restores, and it restores that original clipboard.

use std::path::PathBuf;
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

/// In-flight clipboard restore owned by the latest `pass ... --clip` command.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ClipSession {
    generation: String,
    secret: String,
    original: String,
}

pub fn clip(cfg: &Config, secret: &SecretString, label: &str) -> Result<()> {
    let current = read_clipboard().unwrap_or_default();
    let original = original_clipboard_for_copy(&current, read_session().as_ref());
    write_clipboard(secret.as_str())?;

    let session = ClipSession {
        generation: new_generation(),
        secret: secret.as_str().to_string(),
        original,
    };
    write_session(&session)?;

    let exe =
        std::env::current_exe().map_err(|e| PassError::io("Could not resolve pass.exe path", e))?;
    process::spawn_detached(
        &exe,
        &[
            "--clip-restore-worker".into(),
            session.generation.clone().into(),
            cfg.clip_time.to_string().into(),
        ],
    )?;

    println!(
        "Copied {label} to clipboard. Will clear in {} seconds.",
        cfg.clip_time
    );
    Ok(())
}

/// Background worker entry point. Not part of the public CLI.
pub fn restore_worker(generation: &str, timeout_secs: u64) -> Result<()> {
    std::thread::sleep(Duration::from_secs(timeout_secs));

    let Some(session) = read_session() else {
        return Ok(());
    };
    // A later `pass --clip` replaced this session. That newer worker owns restore.
    if session.generation != generation {
        return Ok(());
    }

    if let Ok(current) = read_clipboard() {
        if current == session.secret {
            let _ = write_clipboard(&session.original);
        }
    }
    clear_session();
    Ok(())
}

/// If the clipboard still holds a secret from an earlier `pass --clip`, keep
/// the original pre-pass clipboard. Otherwise the user copied something else,
/// so that new value becomes the restore target.
fn original_clipboard_for_copy(current: &str, session: Option<&ClipSession>) -> String {
    match session {
        Some(session) if current == session.secret => session.original.clone(),
        _ => current.to_string(),
    }
}

fn session_path() -> Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| PassError::msg("Error: LOCALAPPDATA is not set."))?;
    let dir = PathBuf::from(base).join("pass");
    fs::mkdir_p(&dir)?;
    let _ = fs::restrict_path_to_current_user(&dir);
    Ok(dir.join("clip-session"))
}

fn write_session(session: &ClipSession) -> Result<()> {
    let path = session_path()?;
    let body = format!(
        "{}\n{}\n{}\n{}",
        session.generation,
        session.secret.len(),
        session.secret,
        session.original
    );
    fs::write_file(&path, body.as_bytes())?;
    fs::restrict_path_to_current_user(&path)?;
    fs::hide_and_unindex(&path);
    Ok(())
}

fn read_session() -> Option<ClipSession> {
    let path = session_path().ok()?;
    let bytes = fs::read_file(&path).ok()?;
    parse_session(&bytes)
}

fn parse_session(bytes: &[u8]) -> Option<ClipSession> {
    let text = decode_password_bytes(bytes).ok()?;
    let mut lines = text.lines();
    let generation = lines.next()?.to_string();
    let secret_len: usize = lines.next()?.parse().ok()?;
    let rest = text.as_str().splitn(3, '\n').nth(2).unwrap_or("");
    let secret = rest.get(..secret_len)?.to_string();
    let original = rest
        .get(secret_len..)
        .unwrap_or("")
        .strip_prefix('\n')
        .unwrap_or("")
        .to_string();
    Some(ClipSession {
        generation,
        secret,
        original,
    })
}

fn clear_session() {
    if let Ok(path) = session_path() {
        fs::secure_delete_file(&path);
    }
}

fn new_generation() -> String {
    let mut bytes = [0u8; 16];
    crate::rng::fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_secret_keeps_original_clipboard() {
        let session = ClipSession {
            generation: "abc".into(),
            secret: "password".into(),
            original: "notes".into(),
        };
        assert_eq!(
            original_clipboard_for_copy("password", Some(&session)),
            "notes"
        );
    }

    #[test]
    fn unrelated_clipboard_becomes_new_original() {
        let session = ClipSession {
            generation: "abc".into(),
            secret: "password".into(),
            original: "notes".into(),
        };
        assert_eq!(
            original_clipboard_for_copy("user copied this", Some(&session)),
            "user copied this"
        );
    }
}
