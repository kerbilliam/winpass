//! Windows console setup, prompts, and secret input.
//!
//! The Windows console is not UTF-8 by default. This module:
//!
//! * Switches stdin/stdout/stderr to the UTF-8 code page.
//! * Enables virtual-terminal sequences so `pass ls` can draw a tree.
//! * Reads interactive passwords with echo disabled, using UTF-16 console
//!   APIs and then converting to UTF-8.
//! * Treats a pipe as encoded bytes and runs them through the same decoder
//!   used for password files, so `echo secret | pass insert -e name` works
//!   even when the shell's pipe encoding is not UTF-8.

use std::io::{self, IsTerminal, Read, Write};

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Globalization::CP_UTF8;
use windows_sys::Win32::System::Console::{
    GetConsoleMode, GetStdHandle, ReadConsoleW, SetConsoleCP, SetConsoleMode, SetConsoleOutputCP,
    ENABLE_ECHO_INPUT, ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT, ENABLE_PROCESSED_OUTPUT,
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};

use crate::encoding::decode_password_bytes;
use crate::error::{PassError, Result};
use crate::secret::SecretString;

/// Prepare the process console. Safe to call when stdio is redirected.
pub fn init() {
    unsafe {
        SetConsoleOutputCP(CP_UTF8);
        SetConsoleCP(CP_UTF8);
    }
    enable_vt(STD_OUTPUT_HANDLE);
    enable_vt(STD_ERROR_HANDLE);
}

fn enable_vt(std_handle: windows_sys::Win32::System::Console::STD_HANDLE) {
    unsafe {
        let handle = GetStdHandle(std_handle);
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return;
        }
        let mut mode = 0;
        if GetConsoleMode(handle, &mut mode) == 0 {
            return;
        }
        let _ = SetConsoleMode(
            handle,
            mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        );
    }
}

pub fn stdin_is_terminal() -> bool {
    io::stdin().is_terminal()
}

pub fn stdout_is_terminal() -> bool {
    io::stdout().is_terminal()
}

/// Ask a yes/no question. Matches Unix pass: only `y` or `Y` continues.
///
/// If stdin is not a terminal, the original `yesno` helper returns success
/// without prompting. Scripts and the test suite rely on that.
pub fn yesno(prompt: &str) -> Result<bool> {
    if !stdin_is_terminal() {
        return Ok(true);
    }
    eprint!("{prompt} [y/N] ");
    let _ = io::stderr().flush();
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|e| PassError::io("Could not read confirmation", e))?;
    Ok(matches!(line.trim(), "y" | "Y"))
}

/// Read one line of secret text. `echo` controls whether keystrokes are shown.
pub fn read_password_line(prompt: &str, echo: bool) -> Result<SecretString> {
    if stdin_is_terminal() {
        eprint!("{prompt}");
        let _ = io::stderr().flush();
        let text = read_console_line(echo)?;
        if !echo {
            eprintln!();
        }
        Ok(crate::encoding::normalize_password_text(&text))
    } else {
        let bytes = read_stdin_line_bytes()?;
        decode_password_bytes(&bytes)
    }
}

/// Read until EOF. Used by `pass insert --multiline`.
pub fn read_password_multiline(prompt: &str) -> Result<SecretString> {
    eprintln!("{prompt}");
    eprintln!();
    let mut buf = Vec::new();
    io::stdin()
        .read_to_end(&mut buf)
        .map_err(|e| PassError::io("Could not read password from stdin", e))?;
    decode_password_bytes(&buf)
}

fn read_stdin_line_bytes() -> Result<Vec<u8>> {
    let mut stdin = io::stdin().lock();
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match stdin.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => {
                buf.push(byte[0]);
                if byte[0] == b'\n' {
                    break;
                }
            }
            Err(e) => return Err(PassError::io("Could not read password from stdin", e)),
        }
    }
    // Drop a trailing CR/LF; the caller adds a canonical LF later if needed.
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    Ok(buf)
}

fn read_console_line(echo: bool) -> Result<String> {
    unsafe {
        let handle = GetStdHandle(STD_INPUT_HANDLE);
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return Err(PassError::msg(
                "Error: no console available for password input.",
            ));
        }

        let mut original_mode = 0;
        if GetConsoleMode(handle, &mut original_mode) == 0 {
            return Err(PassError::msg("Error: stdin is not a console."));
        }

        let mut mode = original_mode | ENABLE_LINE_INPUT | ENABLE_PROCESSED_INPUT;
        if echo {
            mode |= ENABLE_ECHO_INPUT;
        } else {
            mode &= !ENABLE_ECHO_INPUT;
        }
        SetConsoleMode(handle, mode);

        let mut wide = vec![0u16; 4096];
        let mut read = 0u32;
        let ok = ReadConsoleW(
            handle,
            wide.as_mut_ptr().cast(),
            (wide.len() - 1) as u32,
            &mut read,
            std::ptr::null(),
        );
        SetConsoleMode(handle, original_mode);

        if ok == 0 {
            return Err(PassError::msg(
                "Error: could not read password from the console.",
            ));
        }

        wide.truncate(read as usize);
        while matches!(wide.last(), Some(0x000A | 0x000D)) {
            wide.pop();
        }
        String::from_utf16(&wide)
            .map_err(|_| PassError::msg("Error: console input was not valid Unicode."))
    }
}

/// True when stdout is a console, used to decide whether to emit ANSI color.
pub fn use_color() -> bool {
    stdout_is_terminal()
}
