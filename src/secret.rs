//! In-memory secret buffers that are wiped when they go out of scope.
//!
//! A `String` or `Vec<u8>` is just bytes on the heap. When Rust drops them,
//! the allocator may reuse that memory without clearing it. [`SecretBytes`]
//! and [`SecretString`] wrap those buffers and overwrite them with zeros on
//! drop, using the `zeroize` crate.
//!
//! This is not a guarantee against every memory disclosure (the OS can still
//! page memory to disk), but it shortens the window where a password sits in
//! RAM after we are done with it.

use std::fmt;
use std::ops::{Deref, DerefMut};

use zeroize::{Zeroize, ZeroizeOnDrop};

/// Byte buffer that is zeroed on drop.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct SecretBytes {
    bytes: Vec<u8>,
}

impl SecretBytes {
    #[allow(dead_code)]
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    #[allow(dead_code)]
    pub fn empty() -> Self {
        Self { bytes: Vec::new() }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Take ownership of the inner bytes *without* wiping them.
    ///
    /// Use this only when handing the buffer to another owner that will wipe
    /// it, such as converting into a [`SecretString`].
    #[allow(dead_code)]
    pub fn into_vec(mut self) -> Vec<u8> {
        std::mem::take(&mut self.bytes)
    }
}

impl Deref for SecretBytes {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        &self.bytes
    }
}

impl DerefMut for SecretBytes {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.bytes
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never print secret contents, even in debug logs.
        write!(f, "SecretBytes({} bytes)", self.bytes.len())
    }
}

/// UTF-8 secret text that is zeroed on drop.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct SecretString {
    text: String,
}

impl SecretString {
    pub fn new(text: String) -> Self {
        Self { text }
    }

    #[allow(dead_code)]
    pub fn empty() -> Self {
        Self {
            text: String::new(),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    #[allow(dead_code)]
    pub fn into_string(mut self) -> String {
        std::mem::take(&mut self.text)
    }

    /// First line without the trailing newline, used by `--clip`.
    pub fn line(&self, one_based_index: usize) -> Option<SecretString> {
        if one_based_index == 0 {
            return None;
        }
        self.text
            .lines()
            .nth(one_based_index - 1)
            .map(|line| SecretString::new(line.to_string()))
    }
}

impl Deref for SecretString {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.text
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SecretString({} chars)", self.text.chars().count())
    }
}

impl From<SecretBytes> for SecretString {
    fn from(bytes: SecretBytes) -> Self {
        // Password plaintext is required to be UTF-8 after decoding. If a
        // caller skipped decoding, replace invalid sequences rather than
        // panicking and leaving the original buffer unwiped.
        let text = String::from_utf8_lossy(bytes.as_slice()).into_owned();
        SecretString::new(text)
    }
}
