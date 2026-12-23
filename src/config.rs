//! Runtime configuration loaded from the environment.
//!
//! Unix `pass` is configured almost entirely through `PASSWORD_STORE_*`
//! variables. This Windows port keeps the same names so a store and a set of
//! scripts can move between machines with as little surprise as possible.
//!
//! Defaults that differ from Unix:
//!
//! * The store lives in `%USERPROFILE%\.password-store`.
//! * The default editor is Microsoft `edit.exe`, not `vi`.
//! * `PASSWORD_STORE_UMASK` is ignored; Windows uses ACLs instead of umask.

use std::env;
use std::path::PathBuf;

use crate::error::{die, PassError, Result};

pub const UPSTREAM_VERSION: &str = "1.7.4";
pub const WINPASS_VERSION: &str = "1.7.4";
pub const DEFAULT_CLIP_TIME: u64 = 45;
pub const DEFAULT_GENERATED_LENGTH: usize = 25;
pub const DEFAULT_CHARACTER_SET: &str = "[:punct:][:alnum:]";
pub const DEFAULT_CHARACTER_SET_NO_SYMBOLS: &str = "[:alnum:]";

/// All settings resolved once at startup.
#[derive(Debug, Clone)]
pub struct Config {
    /// Basename of this executable, usually `pass`.
    pub program: String,
    /// Absolute path of the password store directory.
    pub store_dir: PathBuf,
    /// Directory that holds optional extension programs.
    pub extensions_dir: PathBuf,
    /// Extra flags forwarded to every `gpg.exe` invocation.
    pub gpg_opts: Vec<String>,
    /// Overrides `.gpg-id` when set (`PASSWORD_STORE_KEY`).
    pub password_store_key: Vec<String>,
    /// 40-character fingerprints that must sign `.gpg-id` files.
    pub signing_keys: Vec<String>,
    pub character_set: String,
    pub character_set_no_symbols: String,
    /// Editor command line. Defaults to `edit.exe`.
    pub editor: String,
    pub clip_time: u64,
    pub generated_length: usize,
    pub enable_extensions: bool,
}

impl Config {
    pub fn load() -> Self {
        let program = program_name();
        let store_dir = store_dir();
        let extensions_dir = env::var_os("PASSWORD_STORE_EXTENSIONS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| store_dir.join(".extensions"));

        let gpg_opts = env::var("PASSWORD_STORE_GPG_OPTS")
            .ok()
            .map(|value| split_words(&value))
            .unwrap_or_default();

        let password_store_key = env::var("PASSWORD_STORE_KEY")
            .ok()
            .map(|value| split_words(&value))
            .unwrap_or_default();

        let signing_keys = env::var("PASSWORD_STORE_SIGNING_KEY")
            .ok()
            .map(|value| split_words(&value))
            .unwrap_or_default();

        let clip_time = parse_u64_env("PASSWORD_STORE_CLIP_TIME", DEFAULT_CLIP_TIME);
        let generated_length =
            parse_usize_env("PASSWORD_STORE_GENERATED_LENGTH", DEFAULT_GENERATED_LENGTH);
        if generated_length == 0 {
            die("Error: PASSWORD_STORE_GENERATED_LENGTH must be a positive integer.");
        }

        // EDITOR is the Unix pass convention. VISUAL is accepted as a fallback
        // because many Windows users set that instead. If neither is set, use
        // Microsoft Edit, which ships as edit.exe on current Windows 11.
        let editor = env::var("EDITOR")
            .or_else(|_| env::var("VISUAL"))
            .unwrap_or_else(|_| "edit.exe".to_string());

        Self {
            program,
            store_dir,
            extensions_dir,
            gpg_opts,
            password_store_key,
            signing_keys,
            character_set: env::var("PASSWORD_STORE_CHARACTER_SET")
                .unwrap_or_else(|_| DEFAULT_CHARACTER_SET.to_string()),
            character_set_no_symbols: env::var("PASSWORD_STORE_CHARACTER_SET_NO_SYMBOLS")
                .unwrap_or_else(|_| DEFAULT_CHARACTER_SET_NO_SYMBOLS.to_string()),
            editor,
            clip_time,
            generated_length,
            enable_extensions: env_true("PASSWORD_STORE_ENABLE_EXTENSIONS"),
        }
    }
}

fn program_name() -> String {
    env::args()
        .next()
        .map(|argv0| {
            let path = PathBuf::from(argv0);
            let mut name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("pass")
                .to_string();
            if name.is_empty() {
                name = "pass".to_string();
            }
            name
        })
        .unwrap_or_else(|| "pass".to_string())
}

fn store_dir() -> PathBuf {
    if let Some(override_dir) = env::var_os("PASSWORD_STORE_DIR") {
        if !override_dir.is_empty() {
            return PathBuf::from(override_dir);
        }
    }

    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .unwrap_or_else(|| {
            die("Error: USERPROFILE is not set; cannot locate the password store.");
        });
    PathBuf::from(home).join(".password-store")
}

fn env_true(name: &str) -> bool {
    matches!(
        env::var(name).ok().as_deref(),
        Some("true") | Some("TRUE") | Some("1") | Some("yes")
    )
}

fn parse_u64_env(name: &str, default: u64) -> u64 {
    match env::var(name) {
        Ok(value) if !value.is_empty() => value.parse().unwrap_or_else(|_| {
            die(format!("Error: {name} must be a non-negative integer."));
        }),
        _ => default,
    }
}

fn parse_usize_env(name: &str, default: usize) -> usize {
    match env::var(name) {
        Ok(value) if !value.is_empty() => value.parse().unwrap_or_else(|_| {
            die(format!("Error: {name} must be a positive integer."));
        }),
        _ => default,
    }
}

/// Split a space-separated environment value. Quoted segments are kept intact
/// so a GPG option or key id may contain spaces.
pub fn split_words(value: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut chars = value.chars().peekable();
    let mut quote: Option<char> = None;

    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => current.push(c),
            (None, '"') | (None, '\'') => quote = Some(ch),
            (None, c) if c.is_whitespace() => {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
            }
            (None, c) => current.push(c),
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// Parse a positive integer argument such as a password length.
pub fn parse_positive_usize(value: &str, what: &str) -> Result<usize> {
    let parsed: usize = value
        .parse()
        .map_err(|_| PassError::msg(format!("Error: {what} \"{value}\" must be a number.")))?;
    if parsed == 0 {
        return Err(PassError::msg(format!(
            "Error: {what} must be greater than zero."
        )));
    }
    Ok(parsed)
}
