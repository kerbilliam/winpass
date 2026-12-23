//! Cryptographically secure random bytes from the Windows CNG API.
//!
//! Password generation and temporary file names must not use a predictable
//! PRNG. `BCryptGenRandom` with `BCRYPT_USE_SYSTEM_PREFERRED_RNG` asks the
//! operating system for entropy, which is the Windows equivalent of reading
//! `/dev/urandom`.

use windows_sys::Win32::Security::Cryptography::{
    BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
};

use crate::error::{die, PassError, Result};

pub fn fill(buf: &mut [u8]) {
    if fill_result(buf).is_err() {
        die("Error: could not read cryptographic random bytes from Windows.");
    }
}

pub fn fill_result(buf: &mut [u8]) -> Result<()> {
    if buf.is_empty() {
        return Ok(());
    }
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        return Err(PassError::msg(
            "Error: BCryptGenRandom failed; cannot generate secure random bytes.",
        ));
    }
    Ok(())
}
