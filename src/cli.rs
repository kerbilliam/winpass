//! Command-line parsing that follows Unix `pass` option conventions.
//!
//! Optional arguments must be attached (`-c2`, `--clip=2`), matching GNU
//! `getopt` with `c::`. A bare `-c` means line 1.

use crate::error::{PassError, Result};

/// Expand combined short flags (`-fe` -> `-f`, `-e`) the way GNU getopt does.
pub fn expand_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for arg in args {
        if arg.starts_with('-')
            && !arg.starts_with("--")
            && arg.len() > 2
            && arg.chars().skip(1).all(|c| c.is_ascii_alphabetic())
        {
            for ch in arg.chars().skip(1) {
                out.push(format!("-{ch}"));
            }
        } else {
            out.push(arg.clone());
        }
    }
    out
}

#[derive(Debug, Default)]
pub struct ShowOpts {
    pub clip: bool,
    pub qrcode: bool,
    pub line: usize,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct InsertOpts {
    pub multiline: bool,
    pub echo: bool,
    pub force: bool,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct GenerateOpts {
    pub no_symbols: bool,
    pub clip: bool,
    pub qrcode: bool,
    pub inplace: bool,
    pub force: bool,
    pub name: String,
    pub length: Option<usize>,
}

#[derive(Debug, Default)]
pub struct InitOpts {
    pub path: String,
    pub ids: Vec<String>,
}

#[derive(Debug, Default)]
pub struct RmOpts {
    pub recursive: bool,
    pub force: bool,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct MvCpOpts {
    pub force: bool,
    pub old: String,
    pub new: String,
}

pub fn parse_show(args: &[String]) -> Result<ShowOpts> {
    let args = expand_args(args);
    let mut opts = ShowOpts {
        line: 1,
        ..ShowOpts::default()
    };
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            rest.extend(args[i + 1..].iter().cloned());
            break;
        }
        if let Some(value) = attached(arg, "-c", "--clip") {
            opts.clip = true;
            if let Some(value) = value {
                opts.line = parse_line(&value)?;
            }
        } else if let Some(value) = attached(arg, "-q", "--qrcode") {
            opts.qrcode = true;
            if let Some(value) = value {
                opts.line = parse_line(&value)?;
            }
        } else if arg.starts_with('-') {
            return Err(usage_show());
        } else {
            rest.push(arg.clone());
        }
        i += 1;
    }
    if opts.clip && opts.qrcode {
        return Err(usage_show());
    }
    if rest.len() > 1 {
        return Err(usage_show());
    }
    opts.name = rest.first().cloned().unwrap_or_default();
    Ok(opts)
}

pub fn parse_insert(args: &[String]) -> Result<InsertOpts> {
    let args = expand_args(args);
    let mut opts = InsertOpts::default();
    let mut rest = Vec::new();
    for arg in &args {
        match arg.as_str() {
            "-m" | "--multiline" => opts.multiline = true,
            "-e" | "--echo" => opts.echo = true,
            "-f" | "--force" => opts.force = true,
            other if other.starts_with('-') => return Err(usage_insert()),
            other => rest.push(other.to_string()),
        }
    }
    if (opts.multiline && opts.echo) || rest.len() != 1 {
        return Err(usage_insert());
    }
    opts.name = rest.remove(0);
    Ok(opts)
}

pub fn parse_generate(args: &[String]) -> Result<GenerateOpts> {
    let args = expand_args(args);
    let mut opts = GenerateOpts::default();
    let mut rest = Vec::new();
    for arg in &args {
        match arg.as_str() {
            "-n" | "--no-symbols" => opts.no_symbols = true,
            "-c" | "--clip" => opts.clip = true,
            "-q" | "--qrcode" => opts.qrcode = true,
            "-i" | "--in-place" => opts.inplace = true,
            "-f" | "--force" => opts.force = true,
            other if other.starts_with('-') => return Err(usage_generate()),
            other => rest.push(other.to_string()),
        }
    }
    if (opts.clip && opts.qrcode)
        || (opts.force && opts.inplace)
        || rest.is_empty()
        || rest.len() > 2
    {
        return Err(usage_generate());
    }
    opts.name = rest[0].clone();
    if rest.len() == 2 {
        opts.length = Some(crate::config::parse_positive_usize(
            &rest[1],
            "pass-length",
        )?);
    }
    Ok(opts)
}

pub fn parse_init(args: &[String]) -> Result<InitOpts> {
    let mut opts = InitOpts::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "-p" || arg == "--path" {
            i += 1;
            opts.path = args.get(i).cloned().ok_or_else(usage_init)?;
        } else if let Some(value) = arg.strip_prefix("--path=") {
            opts.path = value.to_string();
        } else if arg.starts_with('-') && arg != "-" {
            return Err(usage_init());
        } else {
            opts.ids.push(arg.clone());
        }
        i += 1;
    }
    if opts.ids.is_empty() {
        return Err(usage_init());
    }
    Ok(opts)
}

pub fn parse_rm(args: &[String]) -> Result<RmOpts> {
    let args = expand_args(args);
    let mut opts = RmOpts::default();
    let mut rest = Vec::new();
    for arg in &args {
        match arg.as_str() {
            "-r" | "--recursive" => opts.recursive = true,
            "-f" | "--force" => opts.force = true,
            other if other.starts_with('-') => {
                return Err(PassError::msg(
                    "Usage: pass rm [--recursive,-r] [--force,-f] pass-name",
                ));
            }
            other => rest.push(other.to_string()),
        }
    }
    if rest.len() != 1 {
        return Err(PassError::msg(
            "Usage: pass rm [--recursive,-r] [--force,-f] pass-name",
        ));
    }
    opts.name = rest.remove(0);
    Ok(opts)
}

pub fn parse_mvcp(args: &[String], verb: &str) -> Result<MvCpOpts> {
    let args = expand_args(args);
    let mut opts = MvCpOpts::default();
    let mut rest = Vec::new();
    for arg in &args {
        match arg.as_str() {
            "-f" | "--force" => opts.force = true,
            other if other.starts_with('-') => {
                return Err(PassError::msg(format!(
                    "Usage: pass {verb} [--force,-f] old-path new-path"
                )));
            }
            other => rest.push(other.to_string()),
        }
    }
    if rest.len() != 2 {
        return Err(PassError::msg(format!(
            "Usage: pass {verb} [--force,-f] old-path new-path"
        )));
    }
    opts.old = rest[0].clone();
    opts.new = rest[1].clone();
    Ok(opts)
}

fn attached(arg: &str, short: &str, long: &str) -> Option<Option<String>> {
    if arg == short || arg == long {
        return Some(None);
    }
    if let Some(value) = arg.strip_prefix(&format!("{short}")) {
        if arg.starts_with(short) && arg.len() > short.len() && !arg.starts_with("--") {
            return Some(Some(value.to_string()));
        }
    }
    if let Some(value) = arg.strip_prefix(&format!("{long}=")) {
        return Some(Some(value.to_string()));
    }
    None
}

fn parse_line(value: &str) -> Result<usize> {
    value
        .parse()
        .map_err(|_| PassError::msg(format!("Clip location '{value}' is not a number.")))
}

fn usage_show() -> PassError {
    PassError::msg(
        "Usage: pass show [--clip[=line-number],-c[line-number]] [--qrcode[=line-number],-q[line-number]] [pass-name]",
    )
}

fn usage_insert() -> PassError {
    PassError::msg("Usage: pass insert [--echo,-e | --multiline,-m] [--force,-f] pass-name")
}

fn usage_generate() -> PassError {
    PassError::msg(
        "Usage: pass generate [--no-symbols,-n] [--clip,-c] [--qrcode,-q] [--in-place,-i | --force,-f] pass-name [pass-length]",
    )
}

fn usage_init() -> PassError {
    PassError::msg("Usage: pass init [--path=subfolder,-p subfolder] gpg-id...")
}
