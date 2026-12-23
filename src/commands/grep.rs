//! `pass grep`.
//!
//! Unix pass pipes each decrypted file through `grep(1)`. This port implements
//! the common grep flags itself so the command works without Git's Unix tools:
//! `-i`, `-v`, `-n`, `-F`, `-E`, `-w`, `-x`. The search is always performed
//! on canonical UTF-8 + LF plaintext.

use regex::RegexBuilder;

use crate::config::Config;
use crate::console;
use crate::error::{PassError, Result};
use crate::gpg::Gpg;
use crate::paths;
use crate::process::Tools;
use crate::store;

pub fn run(cfg: &Config, tools: &mut Tools, args: &[String]) -> Result<i32> {
    if args.is_empty() {
        return Err(PassError::msg(
            "Usage: pass grep [GREPOPTIONS] search-string",
        ));
    }

    let mut ignore_case = false;
    let mut invert = false;
    let mut line_numbers = false;
    let mut fixed = false;
    let mut word = false;
    let mut whole_line = false;
    let mut pattern: Option<String> = None;

    for arg in args {
        match arg.as_str() {
            "-i" | "--ignore-case" => ignore_case = true,
            "-v" | "--invert-match" => invert = true,
            "-n" | "--line-number" => line_numbers = true,
            "-F" | "--fixed-strings" => fixed = true,
            "-E" | "--extended-regexp" => {}
            "-w" | "--word-regexp" => word = true,
            "-x" | "--line-regexp" => whole_line = true,
            other if other.starts_with('-') && other.len() > 1 && !other.starts_with("--") => {
                for ch in other.chars().skip(1) {
                    match ch {
                        'i' => ignore_case = true,
                        'v' => invert = true,
                        'n' => line_numbers = true,
                        'F' => fixed = true,
                        'E' => {}
                        'w' => word = true,
                        'x' => whole_line = true,
                        _ => {
                            return Err(PassError::msg(format!(
                                "Error: unsupported grep option -{ch}."
                            )));
                        }
                    }
                }
            }
            other => pattern = Some(other.to_string()),
        }
    }

    let pattern =
        pattern.ok_or_else(|| PassError::msg("Usage: pass grep [GREPOPTIONS] search-string"))?;
    let regex = build_regex(&pattern, ignore_case, fixed, word, whole_line)?;

    let mut gpg = Gpg::new(cfg, tools);
    let color = console::use_color();
    let mut matched_any = false;

    for passfile in store::all_entries(cfg)? {
        let plaintext = match gpg.decrypt_file(&passfile) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let mut hits = Vec::new();
        for (index, line) in plaintext.lines().enumerate() {
            let is_match = regex.is_match(line);
            if is_match ^ invert {
                let rendered = if line_numbers {
                    format!("{}:{line}", index + 1)
                } else {
                    line.to_string()
                };
                hits.push(rendered);
            }
        }
        if hits.is_empty() {
            continue;
        }
        matched_any = true;
        let name = paths::pass_name_from_path(&cfg.store_dir, &passfile);
        let (dir, file) = match name.rsplit_once('/') {
            Some((dir, file)) => (format!("{dir}/"), file.to_string()),
            None => (String::new(), name),
        };
        if color {
            println!("\x1b[94m{dir}\x1b[1m{file}\x1b[0m:");
        } else {
            println!("{dir}{file}:");
        }
        for hit in hits {
            println!("{hit}");
        }
    }

    Ok(if matched_any { 0 } else { 1 })
}

fn build_regex(
    pattern: &str,
    ignore_case: bool,
    fixed: bool,
    word: bool,
    whole_line: bool,
) -> Result<regex::Regex> {
    let mut body = if fixed {
        regex::escape(pattern)
    } else {
        pattern.to_string()
    };
    if word {
        body = format!(r"\b(?:{body})\b");
    }
    if whole_line {
        body = format!("^(?:{body})$");
    }
    RegexBuilder::new(&body)
        .case_insensitive(ignore_case)
        .build()
        .map_err(|e| PassError::msg(format!("Error: invalid grep pattern: {e}")))
}
